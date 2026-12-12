//! Normalização de texto e busca com fronteira de palavra que respeita
//! símbolos de tecnologia (C++, C#, Node.js, .NET).

/// Minúsculas, sem acentos, espaços colapsados.
pub fn fold(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut space = false;
    for ch in value.chars() {
        let mapped = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            other => other.to_lowercase().next().unwrap_or(other),
        };
        if mapped.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(mapped);
            space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '+' || ch == '#'
}

/// `needle` (já normalizado) ocorre em `haystack` (já normalizado) como
/// termo inteiro: sem letra, dígito, `+` ou `#` colados, e sem `.x` depois
/// (evita casar "node" dentro de "node.js" quando o termo é outro).
pub fn contains_term(haystack: &str, needle: &str) -> bool {
    find_term(haystack, needle).is_some()
}

/// Posição da primeira ocorrência de `needle` como termo inteiro.
pub fn find_term(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() {
        return None;
    }
    let mut start = 0;
    while let Some(found) = haystack[start..].find(needle) {
        let begin = start + found;
        let end = begin + needle.len();
        let mut previous = haystack[..begin].chars().rev();
        let before_ok = match previous.next() {
            None => true,
            // "js" dentro de "node.js" não é o termo "js".
            Some('.') => previous.next().is_none_or(|ch| !ch.is_alphanumeric()),
            Some(ch) => !is_word_char(ch),
        };
        let mut after = haystack[end..].chars();
        let after_ok = match after.next() {
            None => true,
            Some('.') => after.next().is_none_or(|ch| !ch.is_alphanumeric()),
            Some(ch) => !is_word_char(ch),
        };
        if before_ok && after_ok {
            return Some(begin);
        }
        start = begin + needle.chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// Palavras significativas de um cargo (sem senioridade e conectivos).
pub fn role_tokens(value: &str) -> Vec<String> {
    const IGNORED: &[&str] = &[
        "de",
        "da",
        "do",
        "das",
        "dos",
        "e",
        "em",
        "a",
        "o",
        "the",
        "and",
        "of",
        "for",
        "to",
        "jr",
        "junior",
        "pleno",
        "pl",
        "senior",
        "sr",
        "lead",
        "lider",
        "principal",
        "staff",
        "estagio",
        "estagiario",
        "estagiaria",
        "trainee",
        "intern",
        "internship",
        "mid",
        "level",
        "i",
        "ii",
        "iii",
        "iv",
        "(a)",
        "a)",
        "remoto",
        "remote",
        "hibrido",
        "hybrid",
    ];
    fold(value)
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '+' || ch == '#' || ch == '.'))
        .map(|token| token.trim_matches('.'))
        .filter(|token| token.len() > 1 && !IGNORED.contains(token))
        .map(|token| {
            // "developer"/"desenvolvedor(a)" e "engineer"/"engenheiro(a)" equivalem.
            match token {
                "desenvolvedor" | "desenvolvedora" | "dev" | "developer" => "developer".into(),
                "engenheiro" | "engenheira" | "engineer" => "engineer".into(),
                "programador" | "programadora" | "programmer" => "developer".into(),
                "analista" | "analyst" => "analyst".into(),
                "fullstack" => "full-stack".into(),
                other => other.to_string(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_accents_and_spaces() {
        assert_eq!(fold("  Inglês   Avançado "), "ingles avancado");
    }

    #[test]
    fn terms_respect_symbols() {
        assert!(contains_term("experiencia com c++ e c#", "c++"));
        assert!(contains_term("experiencia com c++ e c#", "c#"));
        assert!(!contains_term("experiencia com c++", "c"));
        assert!(contains_term("apis em node.js.", "node.js"));
        assert!(!contains_term("apis em node.js", "node"));
        assert!(contains_term("java, spring", "java"));
        assert!(!contains_term("javascript", "java"));
        assert!(contains_term("stack .net core", ".net"));
        assert!(!contains_term("asp.net", ".net"));
    }

    #[test]
    fn role_tokens_ignore_seniority_and_unify_synonyms() {
        assert_eq!(
            role_tokens("Desenvolvedor(a) Full Stack Pleno"),
            vec!["developer", "full", "stack"]
        );
        assert_eq!(
            role_tokens("Senior Software Engineer"),
            vec!["software", "engineer"]
        );
    }
}
