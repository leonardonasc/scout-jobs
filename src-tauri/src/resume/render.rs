//! Renderização com Typst (biblioteca, sem processo externo). O modelo é fixo
//! e lê o currículo de um JSON: texto do perfil ou da vaga nunca vira
//! marcação. Fontes Libertinus Serif (OFL) embutidas no executável.

use std::sync::OnceLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;

use super::document::{ResumeDocument, MIN_FONT_SIZE};

const TEMPLATE: &str = include_str!("template.typ");
const FONT_FILES: [&[u8]; 4] = [
    include_bytes!("../../fonts/LibertinusSerif-Regular.otf"),
    include_bytes!("../../fonts/LibertinusSerif-Bold.otf"),
    include_bytes!("../../fonts/LibertinusSerif-Italic.otf"),
    include_bytes!("../../fonts/LibertinusSerif-BoldItalic.otf"),
];

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("O modelo do currículo não pôde ser montado.")]
    Layout,
    #[error("O PDF não pôde ser gerado.")]
    Export,
}

struct Assets {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let fonts: Vec<Font> = FONT_FILES
            .iter()
            .flat_map(|data| Font::iter(Bytes::new(*data)))
            .collect();
        Assets {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    })
}

struct ResumeWorld {
    main: Source,
    data: Bytes,
}

impl World for ResumeWorld {
    fn library(&self) -> &LazyHash<Library> {
        &assets().library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &assets().book
    }
    fn main(&self) -> FileId {
        self.main.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    // Só o JSON do currículo é legível: sem acesso a disco, rede ou pacotes.
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id.vpath().get_without_slash() == "data.json" {
            Ok(self.data.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn font(&self, index: usize) -> Option<Font> {
        assets().fonts.get(index).cloned()
    }
    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn labels(language: &str) -> serde_json::Value {
    if language == "en" {
        serde_json::json!({
            "summary": "Summary", "skills": "Skills", "experience": "Experience",
            "projects": "Projects", "education": "Education",
            "certifications": "Certifications", "languages": "Languages"
        })
    } else {
        serde_json::json!({
            "summary": "Resumo", "skills": "Competências", "experience": "Experiência",
            "projects": "Projetos", "education": "Formação",
            "certifications": "Certificações", "languages": "Idiomas"
        })
    }
}

fn compile(document: &ResumeDocument) -> Result<PagedDocument, RenderError> {
    let mut data = serde_json::to_value(document).map_err(|_| RenderError::Layout)?;
    data["labels"] = labels(&document.language);
    compile_source(TEMPLATE, &data)
}

/// Compila um modelo fixo do app com os dados em `/data.json`.
fn compile_source(template: &str, data: &serde_json::Value) -> Result<PagedDocument, RenderError> {
    let path = VirtualPath::new("main.typ").map_err(|_| RenderError::Layout)?;
    let world = ResumeWorld {
        main: Source::new(
            FileId::new(RootedPath::new(VirtualRoot::Project, path)),
            template.into(),
        ),
        data: Bytes::new(serde_json::to_vec(data).map_err(|_| RenderError::Layout)?),
    };
    typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|_| RenderError::Layout)
}

const LETTER_TEMPLATE: &str = include_str!("letter.typ");

/// PDF de carta ou resposta: nome, contato e o texto em parágrafos.
pub fn letter_pdf(
    name: &str,
    contact: &[String],
    body: &str,
    language: &str,
) -> Result<Vec<u8>, RenderError> {
    let data = serde_json::json!({
        "name": name,
        "contact": contact,
        "paragraphs": body
            .split("\n\n")
            .map(str::trim)
            .filter(|paragraph| !paragraph.is_empty())
            .collect::<Vec<_>>(),
        "language": language,
    });
    let compiled = compile_source(LETTER_TEMPLATE, &data)?;
    typst_pdf::pdf(&compiled, &typst_pdf::PdfOptions::default()).map_err(|_| RenderError::Export)
}

/// Quantas páginas o documento ocupa.
pub fn page_count(document: &ResumeDocument) -> Result<usize, RenderError> {
    Ok(compile(document)?.pages().len())
}

pub fn pdf(document: &ResumeDocument) -> Result<Vec<u8>, RenderError> {
    let compiled = compile(document)?;
    typst_pdf::pdf(&compiled, &typst_pdf::PdfOptions::default()).map_err(|_| RenderError::Export)
}

/// PDF e o texto que um leitor extrai dele (como um ATS faria).
pub fn pdf_and_text(document: &ResumeDocument) -> Result<(usize, Option<String>), RenderError> {
    let compiled = compile(document)?;
    let pages = compiled.pages().len();
    let bytes = typst_pdf::pdf(&compiled, &typst_pdf::PdfOptions::default())
        .map_err(|_| RenderError::Export)?;
    let text = lopdf::Document::load_mem(&bytes).ok().and_then(|parsed| {
        let numbers: Vec<u32> = parsed.get_pages().keys().copied().collect();
        parsed.extract_text(&numbers).ok()
    });
    Ok((pages, text))
}

/// Pré-visualização: SVG de cada página, mesmo layout do PDF.
pub fn svg_pages(document: &ResumeDocument) -> Result<Vec<String>, RenderError> {
    let compiled = compile(document)?;
    let options = typst_svg::SvgOptions::default();
    Ok(compiled
        .pages()
        .iter()
        .map(|page| typst_svg::svg(page, &options))
        .collect())
}

/// Ajuste para uma página: poda o menos relevante, nesta ordem, até caber.
/// Devolve o documento e o que foi cortado (para a pessoa revisar).
pub fn fit_one_page(
    mut document: ResumeDocument,
) -> Result<(ResumeDocument, usize, Vec<String>), RenderError> {
    let mut trimmed = Vec::new();
    loop {
        let pages = page_count(&document)?;
        if pages <= 1 {
            return Ok((document, pages, trimmed));
        }
        let longest = document
            .experiences
            .iter()
            .map(|item| item.highlights.len())
            .max()
            .unwrap_or(0);
        if longest > 2 {
            // Reduz primeiro as experiências mais antigas (fim da lista).
            if let Some(item) = document
                .experiences
                .iter_mut()
                .rev()
                .find(|item| item.highlights.len() == longest)
            {
                item.highlights.pop();
                trimmed.push(format!("um destaque de {}", item.company));
            }
        } else if let Some(project) = document.projects.pop() {
            trimmed.push(format!("projeto {}", project.name));
        } else if document.skills.len() > 10 {
            document.skills.truncate(10);
            trimmed.push("competências menos pedidas".to_string());
        } else if document.font_size - 0.5 >= MIN_FONT_SIZE {
            document.font_size -= 0.5;
            trimmed.push(format!("fonte para {} pt", document.font_size));
        } else if document.experiences.len() > 1
            && document
                .experiences
                .last()
                .is_some_and(|item| !item.highlights.is_empty())
        {
            if let Some(item) = document.experiences.last_mut() {
                item.highlights.clear();
                trimmed.push(format!("destaques de {}", item.company));
            }
        } else {
            // Não coube sem ficar ilegível: a pessoa decide o que tirar.
            return Ok((document, pages, trimmed));
        }
    }
}
