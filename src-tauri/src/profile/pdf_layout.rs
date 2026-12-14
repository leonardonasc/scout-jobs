//! Extração de texto de PDF com posição. O `extract_text` do lopdf ignora
//! `Td`/`Tm`/`cm`, então linhas posicionadas dentro de um mesmo bloco de texto
//! (comum em PDFs de editores online) saem coladas e colunas se misturam.
//! Aqui cada trecho recebe coordenadas, as linhas são remontadas por altura e
//! layouts em duas colunas são lidos coluna a coluna.

use std::collections::{BTreeMap, HashMap};

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Encoding, Object, ObjectId};

const MAX_RUNS_PER_PAGE: usize = 20_000;
const MAX_STATE_DEPTH: usize = 64;

type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn multiply(m: &Matrix, n: &Matrix) -> Matrix {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

fn translate(tx: f64, ty: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, tx, ty]
}

/// Larguras de glifo (em milésimos do tamanho da fonte).
struct FontMetrics {
    two_byte: bool,
    first_char: u32,
    widths: Vec<f64>,
    cid_widths: HashMap<u32, f64>,
    default_width: f64,
}

impl FontMetrics {
    fn width(&self, code: u32) -> f64 {
        if self.two_byte {
            return self
                .cid_widths
                .get(&code)
                .copied()
                .unwrap_or(self.default_width);
        }
        code.checked_sub(self.first_char)
            .and_then(|index| self.widths.get(index as usize))
            .copied()
            .filter(|width| *width > 0.0)
            .unwrap_or(self.default_width)
    }

    fn advance(&self, bytes: &[u8]) -> (f64, usize) {
        if self.two_byte {
            let total = bytes
                .chunks(2)
                .map(|pair| {
                    let code = pair
                        .iter()
                        .fold(0u32, |acc, byte| (acc << 8) | u32::from(*byte));
                    self.width(code)
                })
                .sum();
            (total, bytes.len().div_ceil(2))
        } else {
            let total = bytes.iter().map(|byte| self.width(u32::from(*byte))).sum();
            (total, bytes.len())
        }
    }
}

fn number(object: &Object) -> Option<f64> {
    object.as_float_f64().ok().filter(|value| value.is_finite())
}

fn deref<'a>(document: &'a Document, object: &'a Object) -> Option<&'a Object> {
    document.dereference(object).ok().map(|(_, object)| object)
}

fn metrics_for(document: &Document, font: &Dictionary) -> FontMetrics {
    let subtype = font
        .get(b"Subtype")
        .ok()
        .and_then(|value| value.as_name().ok());
    if subtype == Some(b"Type0".as_slice()) {
        let mut metrics = FontMetrics {
            two_byte: true,
            first_char: 0,
            widths: Vec::new(),
            cid_widths: HashMap::new(),
            default_width: 1000.0,
        };
        let descendant = font
            .get(b"DescendantFonts")
            .ok()
            .and_then(|value| deref(document, value))
            .and_then(|value| value.as_array().ok())
            .and_then(|array| array.first())
            .and_then(|value| deref(document, value))
            .and_then(|value| value.as_dict().ok());
        if let Some(descendant) = descendant {
            if let Some(default) = descendant.get(b"DW").ok().and_then(number) {
                metrics.default_width = default;
            }
            if let Some(entries) = descendant
                .get(b"W")
                .ok()
                .and_then(|value| deref(document, value))
                .and_then(|value| value.as_array().ok())
            {
                let mut index = 0;
                while index < entries.len() && metrics.cid_widths.len() < 65_536 {
                    let Some(start) = number(&entries[index]) else {
                        break;
                    };
                    let start = start as u32;
                    match entries
                        .get(index + 1)
                        .and_then(|value| deref(document, value))
                    {
                        Some(Object::Array(list)) => {
                            for (offset, width) in list.iter().enumerate() {
                                if let Some(width) = number(width) {
                                    metrics.cid_widths.insert(start + offset as u32, width);
                                }
                            }
                            index += 2;
                        }
                        Some(end) => {
                            let (Some(end), Some(width)) =
                                (number(end), entries.get(index + 2).and_then(number))
                            else {
                                break;
                            };
                            let end = (end as u32).min(start.saturating_add(65_535));
                            for code in start..=end {
                                metrics.cid_widths.insert(code, width);
                            }
                            index += 3;
                        }
                        None => break,
                    }
                }
            }
        }
        return metrics;
    }
    let first_char = font.get(b"FirstChar").ok().and_then(number).unwrap_or(0.0) as u32;
    let widths = font
        .get(b"Widths")
        .ok()
        .and_then(|value| deref(document, value))
        .and_then(|value| value.as_array().ok())
        .map(|array| {
            array
                .iter()
                .take(256)
                .map(|value| deref(document, value).and_then(number).unwrap_or(0.0))
                .collect()
        })
        .unwrap_or_default();
    FontMetrics {
        two_byte: false,
        first_char,
        widths,
        cid_widths: HashMap::new(),
        default_width: 500.0,
    }
}

#[derive(Debug, Clone)]
struct Run {
    x0: f64,
    x1: f64,
    y: f64,
    size: f64,
    text: String,
}

struct TextState<'a> {
    ctm: Matrix,
    stack: Vec<Matrix>,
    tm: Matrix,
    tlm: Matrix,
    leading: f64,
    font_size: f64,
    horizontal_scale: f64,
    font: Option<(&'a Encoding<'a>, &'a FontMetrics)>,
    /// Último trecho aceita continuação (sem reposicionamento desde então).
    open_run: bool,
}

/// Texto de uma página com linhas remontadas por posição, mais o trecho de
/// maior fonte (normalmente o nome no topo do currículo).
pub(super) struct PageText {
    pub text: String,
    pub largest_line: Option<(f64, String)>,
}

pub(super) fn page_text(
    document: &Document,
    page_id: ObjectId,
    limit: usize,
) -> lopdf::Result<PageText> {
    let fonts = document.get_page_fonts(page_id)?;
    let mut encodings: BTreeMap<Vec<u8>, Encoding> = BTreeMap::new();
    let mut metrics: BTreeMap<Vec<u8>, FontMetrics> = BTreeMap::new();
    for (name, font) in fonts {
        if let Ok(encoding) = font.get_font_encoding_with_limit(document, limit) {
            metrics.insert(name.clone(), metrics_for(document, font));
            encodings.insert(name, encoding);
        }
    }
    let content = Content::decode(&document.get_page_content_with_limit(page_id, limit)?)?;
    let runs = collect_runs(&content, &encodings, &metrics);
    Ok(layout(runs))
}

fn collect_runs(
    content: &Content,
    encodings: &BTreeMap<Vec<u8>, Encoding>,
    metrics: &BTreeMap<Vec<u8>, FontMetrics>,
) -> Vec<Run> {
    let mut state = TextState {
        ctm: IDENTITY,
        stack: Vec::new(),
        tm: IDENTITY,
        tlm: IDENTITY,
        leading: 0.0,
        font_size: 0.0,
        horizontal_scale: 1.0,
        font: None,
        open_run: false,
    };
    let mut runs: Vec<Run> = Vec::new();
    for operation in &content.operations {
        let operands = &operation.operands;
        let numbers = || operands.iter().filter_map(number).collect::<Vec<_>>();
        match operation.operator.as_str() {
            "q" => {
                if state.stack.len() < MAX_STATE_DEPTH {
                    state.stack.push(state.ctm);
                }
            }
            "Q" => {
                if let Some(ctm) = state.stack.pop() {
                    state.ctm = ctm;
                }
                state.open_run = false;
            }
            "cm" => {
                if let [a, b, c, d, e, f] = numbers()[..] {
                    state.ctm = multiply(&[a, b, c, d, e, f], &state.ctm);
                    state.open_run = false;
                }
            }
            "BT" => {
                state.tm = IDENTITY;
                state.tlm = IDENTITY;
                state.open_run = false;
            }
            "ET" => state.open_run = false,
            "Tf" => {
                let name = operands.first().and_then(|value| value.as_name().ok());
                state.font = name.and_then(|name| Some((encodings.get(name)?, metrics.get(name)?)));
                if let Some(size) = operands.get(1).and_then(number) {
                    state.font_size = size;
                }
            }
            "TL" => {
                if let Some(leading) = operands.first().and_then(number) {
                    state.leading = leading;
                }
            }
            "Tz" => {
                if let Some(scale) = operands.first().and_then(number) {
                    state.horizontal_scale = scale / 100.0;
                }
            }
            "Td" | "TD" => {
                if let [tx, ty] = numbers()[..] {
                    if operation.operator == "TD" {
                        state.leading = -ty;
                    }
                    state.tlm = multiply(&translate(tx, ty), &state.tlm);
                    state.tm = state.tlm;
                    state.open_run = false;
                }
            }
            "Tm" => {
                if let [a, b, c, d, e, f] = numbers()[..] {
                    state.tlm = [a, b, c, d, e, f];
                    state.tm = state.tlm;
                    state.open_run = false;
                }
            }
            "T*" => next_line(&mut state),
            "Tj" | "TJ" | "'" | "\"" => {
                if matches!(operation.operator.as_str(), "'" | "\"") {
                    next_line(&mut state);
                }
                let shown: &[Object] = if operation.operator == "\"" {
                    operands
                        .get(2)
                        .map(std::slice::from_ref)
                        .unwrap_or_default()
                } else {
                    operands
                };
                show_text(&mut state, shown, &mut runs);
                if runs.len() >= MAX_RUNS_PER_PAGE {
                    break;
                }
            }
            _ => {}
        }
    }
    runs
}

fn next_line(state: &mut TextState) {
    state.tlm = multiply(&translate(0.0, -state.leading), &state.tlm);
    state.tm = state.tlm;
    state.open_run = false;
}

fn show_text(state: &mut TextState, operands: &[Object], runs: &mut Vec<Run>) {
    let Some((encoding, metrics)) = state.font else {
        return;
    };
    let start = multiply(&state.tm, &state.ctm);
    let mut text = String::new();
    let mut advance = 0.0;
    let push = |bytes: &[u8], text: &mut String, advance: &mut f64| {
        if let Ok(decoded) = encoding.bytes_to_string(bytes) {
            text.push_str(&decoded);
        }
        *advance += metrics.advance(bytes).0 / 1000.0 * state.font_size;
    };
    for operand in operands {
        match operand {
            Object::String(bytes, _) => push(bytes, &mut text, &mut advance),
            Object::Array(items) => {
                for item in items {
                    match item {
                        Object::String(bytes, _) => push(bytes, &mut text, &mut advance),
                        other => {
                            if let Some(adjust) = number(other) {
                                // Ajuste negativo grande equivale a um espaço.
                                if adjust < -200.0 && !text.ends_with(' ') {
                                    text.push(' ');
                                }
                                advance -= adjust / 1000.0 * state.font_size;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let advance = advance * state.horizontal_scale;
    state.tm = multiply(&translate(advance, 0.0), &state.tm);
    let end = multiply(&state.tm, &state.ctm);
    let size = (state.font_size * (start[2].powi(2) + start[3].powi(2)).sqrt()).abs();
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if text.trim().is_empty() {
        // Espaço solto ainda conta como separação dentro da linha.
        if let (true, Some(last)) = (state.open_run, runs.last_mut()) {
            if !last.text.ends_with(' ') {
                last.text.push(' ');
            }
            last.x1 = last.x1.max(end[4]);
        }
        return;
    }
    if state.open_run {
        if let Some(last) = runs.last_mut() {
            last.text.push_str(&text);
            last.x1 = last.x1.max(end[4]);
            return;
        }
    }
    runs.push(Run {
        x0: start[4].min(end[4]),
        x1: start[4].max(end[4]),
        y: start[5],
        size: if size > 0.0 { size } else { 10.0 },
        text,
    });
    state.open_run = true;
}

/// Procura uma faixa vertical vazia que separe duas colunas de texto.
fn find_gutter(runs: &[Run]) -> Option<f64> {
    if runs.len() < 6 {
        return None;
    }
    let min_x = runs.iter().map(|run| run.x0).fold(f64::INFINITY, f64::min);
    let max_x = runs
        .iter()
        .map(|run| run.x1)
        .fold(f64::NEG_INFINITY, f64::max);
    let width = max_x - min_x;
    if !width.is_finite() || width < 100.0 {
        return None;
    }
    const BIN: f64 = 3.0;
    let bins = ((width / BIN).ceil() as usize).min(2_000);
    let mut coverage = vec![0usize; bins + 1];
    for run in runs {
        let from = ((run.x0 - min_x) / BIN).floor().max(0.0) as usize;
        let to = (((run.x1 - min_x) / BIN).ceil() as usize).min(bins);
        for slot in &mut coverage[from..to] {
            *slot += 1;
        }
    }
    // Poucos trechos podem atravessar a faixa (ex.: nome no topo).
    let tolerance = (runs.len() / 25).max(1);
    let mut best: Option<(usize, usize)> = None;
    let mut index = (bins as f64 * 0.15) as usize;
    let last = (bins as f64 * 0.85) as usize;
    while index < last {
        if coverage[index] > tolerance {
            index += 1;
            continue;
        }
        let begin = index;
        while index < last && coverage[index] <= tolerance {
            index += 1;
        }
        if best.is_none_or(|(b, e)| index - begin > e - b) {
            best = Some((begin, index));
        }
    }
    let (begin, end) = best?;
    if (end - begin) as f64 * BIN < 10.0 {
        return None;
    }
    let gutter = min_x + (begin + end) as f64 / 2.0 * BIN;
    let left = runs.iter().filter(|run| run.x1 <= gutter).count();
    let right = runs.iter().filter(|run| run.x0 >= gutter).count();
    let minimum = (runs.len() / 6).max(3);
    (left >= minimum && right >= minimum).then_some(gutter)
}

fn assemble_lines(mut runs: Vec<Run>) -> Vec<(f64, String)> {
    runs.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x0.total_cmp(&b.x0)));
    let mut lines: Vec<Vec<Run>> = Vec::new();
    for run in runs {
        match lines.last_mut() {
            Some(line)
                if (line[0].y - run.y).abs() <= 0.45 * line[0].size.min(run.size).max(1.0) =>
            {
                line.push(run);
            }
            _ => lines.push(vec![run]),
        }
    }
    lines
        .into_iter()
        .map(|mut line| {
            line.sort_by(|a, b| a.x0.total_cmp(&b.x0));
            let size = line.iter().map(|run| run.size).fold(0.0, f64::max);
            let mut text = String::new();
            let mut previous_end: Option<f64> = None;
            for run in &line {
                if let Some(end) = previous_end {
                    let gap = run.x0 - end;
                    if gap > 0.2 * run.size && !text.ends_with(' ') && !run.text.starts_with(' ') {
                        text.push(' ');
                    }
                }
                text.push_str(&run.text);
                previous_end = Some(run.x1);
            }
            (size, text.split_whitespace().collect::<Vec<_>>().join(" "))
        })
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

fn layout(runs: Vec<Run>) -> PageText {
    let mut blocks: Vec<Vec<(f64, String)>> = Vec::new();
    match find_gutter(&runs) {
        Some(gutter) => {
            let (mut spanning, mut left, mut right) = (Vec::new(), Vec::new(), Vec::new());
            for run in runs {
                if run.x1 <= gutter {
                    left.push(run);
                } else if run.x0 >= gutter {
                    right.push(run);
                } else {
                    spanning.push(run);
                }
            }
            let top = |column: &[Run]| column.iter().map(|run| run.y).fold(f64::MIN, f64::max);
            let (first, second) = if top(&right) > top(&left) {
                (right, left)
            } else {
                (left, right)
            };
            blocks.push(assemble_lines(spanning));
            blocks.push(assemble_lines(first));
            blocks.push(assemble_lines(second));
        }
        None => blocks.push(assemble_lines(runs)),
    }
    let mut sizes: Vec<f64> = blocks.iter().flatten().map(|(size, _)| *size).collect();
    sizes.sort_by(f64::total_cmp);
    let median = sizes
        .get(sizes.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(0.0);
    // Só destaca a maior fonte quando ela se diferencia do corpo do texto.
    let largest_line = blocks
        .iter()
        .flatten()
        .filter(|(_, text)| text.chars().any(char::is_alphabetic))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(size, _)| *size >= median * 1.25)
        .cloned();
    let text = blocks
        .into_iter()
        .filter(|block| !block.is_empty())
        .map(|block| {
            block
                .into_iter()
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    PageText { text, largest_line }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(x0: f64, x1: f64, y: f64, text: &str) -> Run {
        Run {
            x0,
            x1,
            y,
            size: 10.0,
            text: text.into(),
        }
    }

    #[test]
    fn two_columns_are_read_one_after_the_other() {
        let runs = vec![
            run(40.0, 160.0, 800.0, "IDIOMAS"),
            run(260.0, 500.0, 800.0, "EXPERIÊNCIA"),
            run(40.0, 150.0, 786.0, "Português: Nativo"),
            run(260.0, 520.0, 786.0, "Empresa Alfa"),
            run(40.0, 160.0, 772.0, "Inglês: Intermediário"),
            run(260.0, 520.0, 772.0, "Desenvolvedor | 2021 - Atual"),
            run(40.0, 120.0, 758.0, "HABILIDADES"),
            run(260.0, 540.0, 758.0, "Responsável pelo produto"),
        ];
        let page = layout(runs);
        assert_eq!(
            page.text,
            "IDIOMAS\nPortuguês: Nativo\nInglês: Intermediário\nHABILIDADES\n\nEXPERIÊNCIA\nEmpresa Alfa\nDesenvolvedor | 2021 - Atual\nResponsável pelo produto"
        );
    }

    #[test]
    fn fragments_on_the_same_line_are_joined_by_position() {
        let runs = vec![
            run(120.0, 170.0, 700.0, "Nativo"),
            run(50.0, 110.0, 700.3, "Português:"),
            run(50.0, 110.0, 686.0, "Inglês:"),
        ];
        let page = layout(runs);
        assert_eq!(page.text, "Português: Nativo\nInglês:");
    }

    #[test]
    fn largest_font_line_is_reported() {
        let mut name = run(50.0, 300.0, 800.0, "Pessoa Exemplo");
        name.size = 24.0;
        let page = layout(vec![name, run(50.0, 200.0, 770.0, "Desenvolvedora")]);
        assert_eq!(
            page.largest_line.map(|(_, text)| text).as_deref(),
            Some("Pessoa Exemplo")
        );
    }
}
