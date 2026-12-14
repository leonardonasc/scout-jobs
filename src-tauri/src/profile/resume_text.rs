//! Extração de texto de currículos PDF/DOCX com limites de tamanho e
//! descompressão. Nada é executado: macros, scripts e anexos são ignorados.

use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;

pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_PDF_PAGES: usize = 6;
pub const MAX_TEXT_CHARS: usize = 60_000;
const MAX_DECOMPRESSED_BYTES: usize = 16 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 2_000;
const MAX_DOCUMENT_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_DOCX_HEADERS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeKind {
    Pdf,
    Docx,
}

impl ResumeKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ResumeTextError {
    #[error("arquivo vazio ou maior que o limite")]
    InvalidSize,
    #[error("formato não corresponde ao tipo informado")]
    WrongFormat,
    #[error("documento protegido por senha")]
    Encrypted,
    #[error("documento malformado ou com conteúdo acima dos limites")]
    Malformed,
    #[error("nenhum texto extraível")]
    NoText,
}

pub struct ExtractedText {
    pub text: String,
    pub warnings: Vec<String>,
    /// Linha com a maior fonte da primeira página (PDF), candidata a nome.
    pub title_hint: Option<String>,
}

pub fn extract_text(kind: ResumeKind, bytes: &[u8]) -> Result<ExtractedText, ResumeTextError> {
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(ResumeTextError::InvalidSize);
    }
    let (raw, mut warnings, title_hint) = match kind {
        ResumeKind::Pdf => extract_pdf(bytes)?,
        ResumeKind::Docx => (extract_docx(bytes)?, Vec::new(), None),
    };
    let mut text = normalize_text(&raw);
    if text.chars().count() > MAX_TEXT_CHARS {
        text = text.chars().take(MAX_TEXT_CHARS).collect();
        warnings.push("Texto truncado: o documento excede o limite de leitura.".into());
    }
    if text.trim().is_empty() {
        return Err(ResumeTextError::NoText);
    }
    let title_hint = title_hint
        .map(|hint| normalize_text(&hint))
        .filter(|hint| !hint.is_empty());
    Ok(ExtractedText {
        text,
        warnings,
        title_hint,
    })
}

type PdfText = (String, Vec<String>, Option<String>);

fn extract_pdf(bytes: &[u8]) -> Result<PdfText, ResumeTextError> {
    if !bytes.starts_with(b"%PDF-") {
        return Err(ResumeTextError::WrongFormat);
    }
    let options = lopdf::LoadOptions::with_max_decompressed_size(MAX_DECOMPRESSED_BYTES);
    let document = lopdf::Document::load_mem_with_options(bytes, options)
        .map_err(|_| ResumeTextError::Malformed)?;
    if document.is_encrypted() {
        return Err(ResumeTextError::Encrypted);
    }
    let page_ids = document.get_pages();
    let pages: Vec<u32> = page_ids.keys().copied().collect();
    let mut warnings = Vec::new();
    if pages.len() > MAX_PDF_PAGES {
        warnings.push(format!(
            "Somente as {MAX_PDF_PAGES} primeiras páginas foram lidas."
        ));
    }
    let selected: Vec<u32> = pages.into_iter().take(MAX_PDF_PAGES).collect();
    let mut text = String::new();
    let mut title_hint = None;
    for (position, page) in selected.into_iter().enumerate() {
        // Leitura com posição; se falhar, usa a extração simples do lopdf.
        // Página ilegível não derruba as demais.
        let positioned = page_ids.get(&page).and_then(|page_id| {
            super::pdf_layout::page_text(&document, *page_id, MAX_DECOMPRESSED_BYTES).ok()
        });
        match positioned {
            Some(page_text) if !page_text.text.trim().is_empty() => {
                if position == 0 {
                    title_hint = page_text.largest_line.map(|(_, line)| line);
                }
                text.push_str(&page_text.text);
                text.push('\n');
            }
            _ => match document.extract_text_with_limit(&[page], MAX_DECOMPRESSED_BYTES) {
                Ok(fragment) => {
                    text.push_str(&fragment);
                    text.push('\n');
                }
                Err(_) => warnings.push(format!("Não foi possível ler a página {page}.")),
            },
        }
    }
    Ok((text, warnings, title_hint))
}

fn read_entry(
    archive: &mut zip::ZipArchive<Cursor<&[u8]>>,
    name: &str,
    budget: &mut u64,
) -> Result<Option<String>, ResumeTextError> {
    let mut entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::UnsupportedArchive(_)) => {
            return Err(ResumeTextError::Encrypted)
        }
        Err(_) => return Ok(None),
    };
    if entry.encrypted() {
        return Err(ResumeTextError::Encrypted);
    }
    if entry.size() > *budget {
        return Err(ResumeTextError::Malformed);
    }
    // O tamanho declarado pode mentir: limita a leitura real (zip bomb).
    let mut xml = Vec::new();
    entry
        .by_ref()
        .take(*budget + 1)
        .read_to_end(&mut xml)
        .map_err(|_| ResumeTextError::Malformed)?;
    if xml.len() as u64 > *budget {
        return Err(ResumeTextError::Malformed);
    }
    *budget -= xml.len() as u64;
    String::from_utf8(xml)
        .map(Some)
        .map_err(|_| ResumeTextError::Malformed)
}

fn extract_docx(bytes: &[u8]) -> Result<String, ResumeTextError> {
    if !bytes.starts_with(b"PK") {
        return Err(ResumeTextError::WrongFormat);
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ResumeTextError::WrongFormat)?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(ResumeTextError::Malformed);
    }
    let mut budget = MAX_DOCUMENT_XML_BYTES;
    let Some(document) = read_entry(&mut archive, "word/document.xml", &mut budget)? else {
        return Err(ResumeTextError::WrongFormat);
    };
    // Cabeçalhos costumam trazer nome e contatos; entram antes do corpo.
    let mut headers: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok().map(|name| name.into_owned()))
        .filter(|name| {
            name.starts_with("word/header") && name.ends_with(".xml") && !name[5..].contains('/')
        })
        .collect();
    headers.sort();
    headers.truncate(MAX_DOCX_HEADERS);
    let mut text = String::new();
    for name in headers {
        if let Some(xml) = read_entry(&mut archive, &name, &mut budget)? {
            let header = docx_xml_to_text(&xml)?;
            if !text.contains(header.trim()) {
                text.push_str(header.trim_end());
                text.push('\n');
            }
        }
    }
    text.push_str(&docx_xml_to_text(&document)?);
    Ok(text)
}

/// Converte `word/document.xml` em texto: parágrafos viram linhas, `w:tab`
/// vira tabulação, `w:br` quebra linha. DTD/entidades externas não são resolvidas.
pub fn docx_xml_to_text(xml: &str) -> Result<String, ResumeTextError> {
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut in_text = false;
    // Caixas de texto aparecem duas vezes (mc:Choice e mc:Fallback).
    let mut fallback_depth = 0usize;
    loop {
        let event = reader
            .read_event()
            .map_err(|_| ResumeTextError::Malformed)?;
        match event {
            Event::Start(element) => match element.local_name().as_ref() {
                "Fallback" => fallback_depth += 1,
                "t" if fallback_depth == 0 => in_text = true,
                _ => {}
            },
            Event::End(element) => match element.local_name().as_ref() {
                "Fallback" => fallback_depth = fallback_depth.saturating_sub(1),
                _ if fallback_depth > 0 => {}
                "t" => in_text = false,
                "p" | "tc" if !text.ends_with('\n') => text.push('\n'),
                _ => {}
            },
            Event::Empty(element) if fallback_depth == 0 => match element.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            },
            Event::Text(content) if in_text => text.push_str(&content.xml10_content()),
            Event::GeneralRef(reference) if in_text => {
                if let Ok(Some(character)) = reference.resolve_char_ref() {
                    text.push(character);
                } else {
                    match reference.into_inner().as_ref() {
                        "amp" => text.push('&'),
                        "lt" => text.push('<'),
                        "gt" => text.push('>'),
                        "quot" => text.push('"'),
                        "apos" => text.push('\''),
                        _ => {}
                    }
                }
            }
            Event::DocType(_) => return Err(ResumeTextError::Malformed),
            Event::Eof => break,
            _ => {}
        }
        if text.len() > MAX_TEXT_CHARS * 4 {
            break;
        }
    }
    Ok(text)
}

/// Remove caracteres de controle, normaliza espaços e linhas vazias repetidas.
fn normalize_text(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let cleaned: String = line
            .chars()
            .map(|c| if c == '\t' || c == '\u{a0}' { ' ' } else { c })
            .filter(|c| !c.is_control())
            .collect();
        let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
        if collapsed.is_empty() && lines.last().is_some_and(String::is_empty) {
            continue;
        }
        lines.push(collapsed);
    }
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    pub(crate) fn docx_with_paragraphs(paragraphs: &[&str]) -> Vec<u8> {
        docx_with_body(&paragraphs_xml(paragraphs))
    }

    fn paragraphs_xml(paragraphs: &[&str]) -> String {
        paragraphs
            .iter()
            .map(|text| {
                let escaped = text
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                format!("<w:p><w:r><w:t xml:space=\"preserve\">{escaped}</w:t></w:r></w:p>")
            })
            .collect()
    }

    pub(crate) fn docx_with_body(body: &str) -> Vec<u8> {
        docx_with_parts(body, None)
    }

    pub(crate) fn docx_with_parts(body: &str, header: Option<&str>) -> Vec<u8> {
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{body}</w:body></w:document>"
        );
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer
                .start_file("[Content_Types].xml", options)
                .expect("entry");
            writer.write_all(b"<Types/>").expect("write");
            writer
                .start_file("word/document.xml", options)
                .expect("entry");
            writer.write_all(xml.as_bytes()).expect("write");
            if let Some(header) = header {
                writer
                    .start_file("word/header1.xml", options)
                    .expect("entry");
                writer
                    .write_all(
                        format!("<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{header}</w:hdr>").as_bytes(),
                    )
                    .expect("write");
            }
            writer.finish().expect("finish");
        }
        buffer.into_inner()
    }

    /// PDF com cada trecho posicionado por `Tm` dentro de um único bloco de
    /// texto, como fazem editores online (o caso que o lopdf junta).
    pub(crate) fn pdf_with_positions(items: &[(f64, f64, f64, &str)]) -> Vec<u8> {
        use lopdf::content::Operation;
        let mut operations = vec![Operation::new("BT", vec![])];
        for (x, y, size, text) in items {
            operations.push(Operation::new("Tf", vec!["F1".into(), (*size).into()]));
            operations.push(Operation::new(
                "Tm",
                vec![
                    1.into(),
                    0.into(),
                    0.into(),
                    1.into(),
                    (*x).into(),
                    (*y).into(),
                ],
            ));
            operations.push(Operation::new(
                "Tj",
                vec![lopdf::Object::String(
                    latin1(text),
                    lopdf::StringFormat::Literal,
                )],
            ));
        }
        operations.push(Operation::new("ET", vec![]));
        pdf_from_operations(operations)
    }

    fn latin1(text: &str) -> Vec<u8> {
        text.chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
            .collect()
    }

    pub(crate) fn pdf_with_lines(lines: &[&str]) -> Vec<u8> {
        use lopdf::content::Operation;
        use lopdf::Object;
        let mut operations = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 11.into()]),
            Operation::new("Td", vec![50.into(), 780.into()]),
            Operation::new("TL", vec![14.into()]),
        ];
        for line in lines {
            operations.push(Operation::new("Tj", vec![Object::string_literal(*line)]));
            operations.push(Operation::new("T*", vec![]));
        }
        operations.push(Operation::new("ET", vec![]));
        pdf_from_operations(operations)
    }

    fn pdf_from_operations(operations: Vec<lopdf::content::Operation>) -> Vec<u8> {
        use lopdf::content::Content;
        use lopdf::{dictionary, Document, Object, Stream};
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let resources_id = document.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content { operations };
        let content_id = document.add_object(Stream::new(
            dictionary! {},
            content.encode().expect("encode"),
        ));
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
                "Resources" => resources_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            }),
        );
        let catalog_id = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn docx_header_and_textbox_fallback_are_handled() {
        let body = "<w:p><mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice><w:r><w:t>Caixa de texto</w:t></w:r></mc:Choice><mc:Fallback><w:r><w:t>Caixa de texto</w:t></w:r></mc:Fallback></mc:AlternateContent></w:p><w:p><w:r><w:t>Corpo</w:t></w:r></w:p>";
        let bytes = docx_with_parts(body, Some("<w:p><w:r><w:t>Pessoa Teste</w:t></w:r></w:p>"));
        let extracted = extract_text(ResumeKind::Docx, &bytes).expect("docx text");
        assert_eq!(
            extracted.text,
            "Pessoa Teste
Caixa de texto
Corpo"
        );
    }

    #[test]
    fn positioned_pdf_lines_are_not_merged() {
        let bytes = pdf_with_positions(&[
            (50.0, 700.0, 11.0, "Português: Nativo"),
            (50.0, 686.0, 11.0, "Inglês: Intermediário"),
        ]);
        let extracted = extract_text(ResumeKind::Pdf, &bytes).expect("pdf text");
        assert_eq!(
            extracted.text,
            "Português: Nativo
Inglês: Intermediário"
        );
    }

    #[test]
    fn docx_paragraphs_and_entities_become_lines() {
        let bytes = docx_with_paragraphs(&["Pessoa Teste", "Rust & React", "  "]);
        let extracted = extract_text(ResumeKind::Docx, &bytes).expect("docx text");
        assert_eq!(extracted.text, "Pessoa Teste\nRust & React");
    }

    #[test]
    fn pdf_text_is_extracted() {
        let bytes = pdf_with_lines(&["Pessoa Teste", "Desenvolvedor"]);
        let extracted = extract_text(ResumeKind::Pdf, &bytes).expect("pdf text");
        assert!(
            extracted.text.contains("Pessoa Teste"),
            "{}",
            extracted.text
        );
        assert!(extracted.text.contains("Desenvolvedor"));
    }

    #[test]
    fn rejects_wrong_format_size_and_doctype() {
        assert_eq!(
            extract_text(ResumeKind::Pdf, b"PK\x03\x04").err(),
            Some(ResumeTextError::WrongFormat)
        );
        assert_eq!(
            extract_text(ResumeKind::Docx, b"%PDF-1.4").err(),
            Some(ResumeTextError::WrongFormat)
        );
        assert_eq!(
            extract_text(ResumeKind::Pdf, &[]).err(),
            Some(ResumeTextError::InvalidSize)
        );
        let oversized = vec![b'%'; MAX_FILE_BYTES + 1];
        assert_eq!(
            extract_text(ResumeKind::Pdf, &oversized).err(),
            Some(ResumeTextError::InvalidSize)
        );
        assert_eq!(
            docx_xml_to_text("<!DOCTYPE x [<!ENTITY e SYSTEM \"file:///c:/x\">]><w:t>&e;</w:t>")
                .err(),
            Some(ResumeTextError::Malformed)
        );
        assert!(extract_text(ResumeKind::Pdf, b"%PDF-1.4 garbage").is_err());
    }

    #[test]
    fn docx_without_document_xml_is_rejected() {
        let mut buffer = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buffer);
            writer
                .start_file(
                    "word/vbaProject.bin",
                    zip::write::SimpleFileOptions::default(),
                )
                .expect("entry");
            writer.write_all(b"macro").expect("write");
            writer.finish().expect("finish");
        }
        assert_eq!(
            extract_text(ResumeKind::Docx, &buffer.into_inner()).err(),
            Some(ResumeTextError::WrongFormat)
        );
    }
}
