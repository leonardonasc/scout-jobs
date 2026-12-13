//! DOCX do currículo (PoC da Fase 5), escrito à mão como OOXML mínimo com
//! `zip` + `quick-xml` já presentes: sem dependência nova. Uma coluna, estilos
//! de título nativos, texto real (sem caixas ou tabelas). A fonte não vai
//! embutida: o editor usa a dele, então caber em uma página depende do
//! programa que abrir o arquivo (o PDF é a versão fiel).

use std::io::{Cursor, Write};

use quick_xml::escape::escape;

use super::document::ResumeDocument;

#[derive(Debug, thiserror::Error)]
#[error("O DOCX não pôde ser gerado.")]
pub struct DocxError;

impl From<std::io::Error> for DocxError {
    fn from(_: std::io::Error) -> Self {
        DocxError
    }
}

impl From<zip::result::ZipError> for DocxError {
    fn from(_: zip::result::ZipError) -> Self {
        DocxError
    }
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>
</Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#;

/// Estilos: Normal, Título (nome) e Título 1 (seções), que leitores ATS
/// reconhecem como cabeçalhos.
fn styles(half_points: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="{half_points}"/><w:szCs w:val="{half_points}"/><w:lang w:val="pt-BR"/></w:rPr></w:rPrDefault>
<w:pPrDefault><w:pPr><w:spacing w:after="40" w:line="252" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:jc w:val="center"/><w:spacing w:after="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="{title}"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="160" w:after="40"/><w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="71717A"/></w:pBdr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:caps/></w:rPr></w:style>
<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="1D4ED8"/></w:rPr></w:style>
</w:styles>"#,
        title = half_points * 17 / 10,
    )
}

fn core(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>"#,
        escape(name),
        escape(name)
    )
}

struct Body {
    xml: String,
    links: Vec<String>,
}

fn run(text: &str, bold: bool, italic: bool) -> String {
    let mut props = String::new();
    if bold {
        props.push_str("<w:b/>");
    }
    if italic {
        props.push_str("<w:i/>");
    }
    let props = if props.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{props}</w:rPr>")
    };
    format!(
        r#"<w:r>{props}<w:t xml:space="preserve">{}</w:t></w:r>"#,
        escape(text)
    )
}

impl Body {
    fn paragraph(&mut self, style: Option<&str>, extra: &str, runs: &str) {
        let style = style
            .map(|id| format!(r#"<w:pStyle w:val="{id}"/>"#))
            .unwrap_or_default();
        self.xml
            .push_str(&format!("<w:p><w:pPr>{style}{extra}</w:pPr>{runs}</w:p>"));
    }

    fn heading(&mut self, text: &str) {
        self.paragraph(Some("Heading1"), "", &run(text, false, false));
    }

    fn bullet(&mut self, text: &str) {
        // Marcador como texto: lido igual por qualquer editor ou ATS.
        self.paragraph(
            None,
            r#"<w:ind w:left="284" w:hanging="170"/><w:spacing w:after="20"/>"#,
            &run(&format!("• {text}"), false, false),
        );
    }

    fn link(&mut self, url: &str, label: &str) -> String {
        self.links.push(url.to_string());
        let id = format!("rLink{}", self.links.len());
        format!(
            r#"<w:hyperlink r:id="{id}"><w:r><w:rPr><w:rStyle w:val="Hyperlink"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:hyperlink>"#,
            escape(label)
        )
    }
}

fn labels(language: &str) -> [&'static str; 7] {
    if language == "en" {
        [
            "Summary",
            "Skills",
            "Experience",
            "Projects",
            "Education",
            "Certifications",
            "Languages",
        ]
    } else {
        [
            "Resumo",
            "Competências",
            "Experiência",
            "Projetos",
            "Formação",
            "Certificações",
            "Idiomas",
        ]
    }
}

fn body(document: &ResumeDocument) -> Body {
    let [summary, skills, experience, projects, education, certifications, languages] =
        labels(&document.language);
    let mut body = Body {
        xml: String::new(),
        links: Vec::new(),
    };
    body.paragraph(Some("Title"), "", &run(&document.name, false, false));
    if !document.title.is_empty() {
        body.paragraph(
            None,
            r#"<w:jc w:val="center"/>"#,
            &run(&document.title, false, false),
        );
    }
    let mut contact: Vec<String> = document
        .contact
        .iter()
        .map(|item| run(item, false, false))
        .collect();
    for link in &document.links {
        let anchor = body.link(&link.url, &link.label);
        contact.push(anchor);
    }
    if !contact.is_empty() {
        let separator = run("  |  ", false, false);
        body.paragraph(None, r#"<w:jc w:val="center"/>"#, &contact.join(&separator));
    }
    if !document.summary.is_empty() {
        body.heading(summary);
        body.paragraph(None, "", &run(&document.summary, false, false));
    }
    if !document.skills.is_empty() {
        body.heading(skills);
        body.paragraph(None, "", &run(&document.skills.join(" · "), false, false));
    }
    if !document.experiences.is_empty() {
        body.heading(experience);
        for item in &document.experiences {
            let mut place = format!(" — {}", item.company);
            if let Some(location) = &item.location {
                place.push_str(&format!(", {location}"));
            }
            let runs = format!(
                "{}{}{}",
                run(&item.role, true, false),
                run(&place, false, false),
                run(&format!("\t{}", item.period), false, false)
            );
            body.paragraph(
                None,
                r#"<w:tabs><w:tab w:val="right" w:pos="9520"/></w:tabs><w:spacing w:before="100" w:after="20"/>"#,
                &runs,
            );
            for highlight in &item.highlights {
                body.bullet(highlight);
            }
        }
    }
    if !document.projects.is_empty() {
        body.heading(projects);
        for item in &document.projects {
            let mut runs = run(&item.name, true, false);
            if let Some(url) = &item.url {
                runs.push_str(&run(" — ", false, false));
                runs.push_str(&body.link(url, url));
            }
            if !item.stacks.is_empty() {
                runs.push_str(&run(&format!(" ({})", item.stacks.join(", ")), false, true));
            }
            body.paragraph(None, r#"<w:spacing w:before="80" w:after="20"/>"#, &runs);
            if !item.description.is_empty() {
                body.paragraph(None, "", &run(&item.description, false, false));
            }
        }
    }
    for (title, items) in [
        (education, &document.educations),
        (certifications, &document.certifications),
    ] {
        if !items.is_empty() {
            body.heading(title);
            for item in items {
                body.bullet(item);
            }
        }
    }
    if !document.languages.is_empty() {
        body.heading(languages);
        body.paragraph(
            None,
            "",
            &run(&document.languages.join(" · "), false, false),
        );
    }
    body
}

/// Gera o .docx do documento.
pub fn docx(document: &ResumeDocument) -> Result<Vec<u8>, DocxError> {
    let body = body(document);
    // A4 com as margens do PDF (1,6 cm × 1,3 cm), em twips.
    let main = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="737" w:right="907" w:bottom="737" w:left="907" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr></w:body></w:document>"#,
        body.xml
    );
    let mut rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rStyles" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#,
    );
    for (index, url) in body.links.iter().enumerate() {
        rels.push_str(&format!(
            r#"<Relationship Id="rLink{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="{}" TargetMode="External"/>"#,
            index + 1,
            escape(url.as_str())
        ));
    }
    rels.push_str("</Relationships>");
    // Tamanho em meios-pontos, arredondado.
    let half_points = (document.font_size * 2.0).round() as u32;

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", CONTENT_TYPES.to_string()),
        ("_rels/.rels", ROOT_RELS.to_string()),
        ("docProps/core.xml", core(&document.name)),
        ("word/document.xml", main),
        ("word/styles.xml", styles(half_points)),
        ("word/_rels/document.xml.rels", rels),
    ] {
        zip.start_file(name, options)?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}
