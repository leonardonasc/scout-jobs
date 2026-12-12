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
}

pub fn extract_text(kind: ResumeKind, bytes: &[u8]) -> Result<ExtractedText, ResumeTextError> {
    if bytes.is_empty() || bytes.len() > MAX_FILE_BYTES {
        return Err(ResumeTextError::InvalidSize);
    }
    let (raw, mut warnings) = match kind {
        ResumeKind::Pdf => extract_pdf(bytes)?,
        ResumeKind::Docx => (extract_docx(bytes)?, Vec::new()),
    };
    let mut text = normalize_text(&raw);
    if text.chars().count() > MAX_TEXT_CHARS {
        text = text.chars().take(MAX_TEXT_CHARS).collect();
        warnings.push("Texto truncado: o documento excede o limite de leitura.".into());
    }
    if text.trim().is_empty() {
        return Err(ResumeTextError::NoText);
    }
    Ok(ExtractedText { text, warnings })
}

fn extract_pdf(bytes: &[u8]) -> Result<(String, Vec<String>), ResumeTextError> {
    if !bytes.starts_with(b"%PDF-") {
        return Err(ResumeTextError::WrongFormat);
    }
    let options = lopdf::LoadOptions::with_max_decompressed_size(MAX_DECOMPRESSED_BYTES);
    let document = lopdf::Document::load_mem_with_options(bytes, options)
        .map_err(|_| ResumeTextError::Malformed)?;
    if document.is_encrypted() {
        return Err(ResumeTextError::Encrypted);
    }
    let pages: Vec<u32> = document.get_pages().keys().copied().collect();
    let mut warnings = Vec::new();
    if pages.len() > MAX_PDF_PAGES {
        warnings.push(format!(
            "Somente as {MAX_PDF_PAGES} primeiras páginas foram lidas."
        ));
    }
    let selected: Vec<u32> = pages.into_iter().take(MAX_PDF_PAGES).collect();
    let mut text = String::new();
    for page in selected {
        // Página ilegível não derruba as demais.
        match document.extract_text_with_limit(&[page], MAX_DECOMPRESSED_BYTES) {
            Ok(fragment) => {
                text.push_str(&fragment);
                text.push('\n');
            }
            Err(_) => warnings.push(format!("Não foi possível ler a página {page}.")),
        }
    }
    Ok((text, warnings))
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
    let entry = archive.by_name("word/document.xml");
    let mut entry = match entry {
        Ok(entry) => entry,
        Err(zip::result::ZipError::UnsupportedArchive(_)) => {
            return Err(ResumeTextError::Encrypted)
        }
        Err(_) => return Err(ResumeTextError::WrongFormat),
    };
    if entry.encrypted() {
        return Err(ResumeTextError::Encrypted);
    }
    if entry.size() > MAX_DOCUMENT_XML_BYTES {
        return Err(ResumeTextError::Malformed);
    }
    // O tamanho declarado pode mentir: limita a leitura real (zip bomb).
    let mut xml = Vec::new();
    entry
        .by_ref()
        .take(MAX_DOCUMENT_XML_BYTES + 1)
        .read_to_end(&mut xml)
        .map_err(|_| ResumeTextError::Malformed)?;
    if xml.len() as u64 > MAX_DOCUMENT_XML_BYTES {
        return Err(ResumeTextError::Malformed);
    }
    let xml = String::from_utf8(xml).map_err(|_| ResumeTextError::Malformed)?;
    docx_xml_to_text(&xml)
}

/// Converte `word/document.xml` em texto: parágrafos viram linhas, `w:tab`
/// vira tabulação, `w:br` quebra linha. DTD/entidades externas não são resolvidas.
pub fn docx_xml_to_text(xml: &str) -> Result<String, ResumeTextError> {
    let mut reader = Reader::from_str(xml);
    let mut text = String::new();
    let mut in_text = false;
    loop {
        match reader
            .read_event()
            .map_err(|_| ResumeTextError::Malformed)?
        {
            Event::Start(element) => {
                if element.local_name().as_ref() == "t" {
                    in_text = true;
                }
            }
            Event::End(element) => match element.local_name().as_ref() {
                "t" => in_text = false,
                "p" => text.push('\n'),
                _ => {}
            },
            Event::Empty(element) => match element.local_name().as_ref() {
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
        let body: String = paragraphs
            .iter()
            .map(|text| {
                let escaped = text
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                format!("<w:p><w:r><w:t xml:space=\"preserve\">{escaped}</w:t></w:r></w:p>")
            })
            .collect();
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
            writer.finish().expect("finish");
        }
        buffer.into_inner()
    }

    pub(crate) fn pdf_with_lines(lines: &[&str]) -> Vec<u8> {
        use lopdf::content::{Content, Operation};
        use lopdf::{dictionary, Document, Object, Stream};
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = document.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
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
