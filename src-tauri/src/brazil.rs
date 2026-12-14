//! "Somente Brasil (estrito)": classifica cada vaga como do Brasil, de fora
//! ou de local indeterminado. Conservador: só é "br" o que cita o Brasil,
//! uma cidade ou estado brasileiro, ou cujo país estruturado da fonte é BR.
//! Remoto "worldwide", "LatAm" ou "Americas" sem citar o Brasil não conta.

use sqlx::SqlitePool;

use crate::collectors::{explicitly_restricted_outside_brazil, normalize_text};

pub const BRAZIL_ONLY_KEY: &str = "jobs.brazil_only";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Brazil,
    Outside,
    Unknown,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brazil => "br",
            Self::Outside => "outside",
            Self::Unknown => "unknown",
        }
    }
}

const BRAZIL_WORDS: &[&str] = &["brasil", "brazil", "brazilian", "brasileiro", "brasileira"];

/// Estados por extenso e cidades que aparecem nas vagas (sem acento).
const BRAZIL_PLACES: &[&str] = &[
    "sao paulo",
    "rio de janeiro",
    "minas gerais",
    "belo horizonte",
    "curitiba",
    "parana",
    "santa catarina",
    "florianopolis",
    "porto alegre",
    "rio grande do sul",
    "recife",
    "pernambuco",
    "bahia",
    "fortaleza",
    "ceara",
    "brasilia",
    "distrito federal",
    "goiania",
    "goias",
    "campinas",
    "manaus",
    "belem",
    "vitoria",
    "espirito santo",
    "joinville",
    "blumenau",
    "sao jose dos campos",
    "ribeirao preto",
    "uberlandia",
    "londrina",
    "maringa",
    "natal",
    "joao pessoa",
    "maceio",
    "aracaju",
    "teresina",
    "cuiaba",
    "campo grande",
    "sorocaba",
    "santos",
    "niteroi",
    "osasco",
    "barueri",
    "alphaville",
    "sao bernardo do campo",
    "santo andre",
    "guarulhos",
    "juiz de fora",
    "itajai",
    "chapeco",
    "caxias do sul",
    "pelotas",
    "sao carlos",
    "sao leopoldo",
    "novo hamburgo",
    "contagem",
    "betim",
    "jundiai",
    "piracicaba",
    "bauru",
    "uberaba",
    "montes claros",
    "feira de santana",
    "vila velha",
    "serra gaucha",
    "porto digital",
    "mato grosso",
    "rio grande do norte",
    "paraiba",
    "alagoas",
    "sergipe",
    "piaui",
    "maranhao",
    "tocantins",
    "rondonia",
    "roraima",
    "amazonas",
    "amapa",
    "acre",
];

/// Siglas de estado sem conflito com siglas dos EUA (PA, MA, AL, SC, MT, MS
/// e PR ficam de fora: "Pittsburgh, PA" não é Pará).
const BRAZIL_UF: &[&str] = &[
    "ac", "ap", "am", "ba", "ce", "df", "es", "go", "mg", "pb", "pe", "pi", "rj", "rn", "rs", "ro",
    "rr", "sp", "se", "to",
];

/// Países, regiões e cidades de fora que aparecem nas fontes.
const FOREIGN_PLACES: &[&str] = &[
    "united states",
    "usa",
    "u.s.",
    "us",
    "estados unidos",
    "eua",
    "america/",
    "canada",
    "mexico",
    "argentina",
    "chile",
    "colombia",
    "peru",
    "uruguay",
    "uruguai",
    "paraguay",
    "paraguai",
    "bolivia",
    "ecuador",
    "venezuela",
    "costa rica",
    "panama",
    "guatemala",
    "puerto rico",
    "united kingdom",
    "uk",
    "england",
    "scotland",
    "wales",
    "ireland",
    "portugal",
    "spain",
    "espanha",
    "france",
    "germany",
    "alemanha",
    "netherlands",
    "holanda",
    "belgium",
    "switzerland",
    "austria",
    "italy",
    "italia",
    "poland",
    "polonia",
    "czech",
    "czechia",
    "slovakia",
    "hungary",
    "romania",
    "bulgaria",
    "croatia",
    "serbia",
    "bosnia",
    "slovenia",
    "greece",
    "cyprus",
    "malta",
    "ukraine",
    "estonia",
    "latvia",
    "lithuania",
    "finland",
    "sweden",
    "norway",
    "denmark",
    "iceland",
    "luxembourg",
    "turkey",
    "israel",
    "egypt",
    "morocco",
    "nigeria",
    "kenya",
    "south africa",
    "ghana",
    "jordan",
    "uae",
    "dubai",
    "saudi",
    "qatar",
    "india",
    "pakistan",
    "bangladesh",
    "sri lanka",
    "nepal",
    "philippines",
    "indonesia",
    "malaysia",
    "singapore",
    "thailand",
    "vietnam",
    "hong kong",
    "china",
    "taiwan",
    "japan",
    "korea",
    "australia",
    "new zealand",
    "europe",
    "european",
    "emea",
    "apac",
    "asia",
    "africa",
    "north america",
    "london",
    "new york",
    "san francisco",
    "seattle",
    "austin",
    "boston",
    "chicago",
    "los angeles",
    "toronto",
    "vancouver",
    "montreal",
    "berlin",
    "munich",
    "amsterdam",
    "dublin",
    "paris",
    "madrid",
    "barcelona",
    "lisbon",
    "lisboa",
    "warsaw",
    "krakow",
    "bangalore",
    "bengaluru",
    "hyderabad",
    "pune",
    "tokyo",
    "sydney",
    "melbourne",
    "tel aviv",
    "buenos aires",
    "bogota",
    "santiago",
    "mexico city",
    "ciudad de mexico",
    "est",
    "pst",
    "cet",
    "timezones",
];

fn padded_tokens(text: &str) -> String {
    let normalized = normalize_text(text);
    let mut out = String::with_capacity(normalized.len() + 2);
    out.push(' ');
    for ch in normalized.chars() {
        if ch.is_alphanumeric() || ch == '.' || ch == '/' {
            out.push(ch);
        } else {
            out.push(' ');
        }
    }
    out.push(' ');
    // Espaços repetidos viram um só, para casar frases.
    let mut collapsed = String::with_capacity(out.len());
    let mut last_space = false;
    for ch in out.chars() {
        if ch == ' ' {
            if !last_space {
                collapsed.push(' ');
            }
            last_space = true;
        } else {
            collapsed.push(ch);
            last_space = false;
        }
    }
    collapsed
}

fn has_phrase(tokens: &str, phrases: &[&str]) -> bool {
    phrases
        .iter()
        .any(|phrase| tokens.contains(&format!(" {phrase} ")))
}

fn mentions_brazil(location: &str) -> bool {
    let tokens = padded_tokens(location);
    if has_phrase(&tokens, BRAZIL_WORDS) || has_phrase(&tokens, BRAZIL_PLACES) {
        return true;
    }
    // "Cidade, SP" ou "Cidade - SP": sigla depois de vírgula ou hífen.
    let lowered = normalize_text(location);
    lowered.split([',', '-', '/', '(']).skip(1).any(|part| {
        let part = part.trim().trim_end_matches(')').trim();
        BRAZIL_UF.contains(&part)
    })
}

/// Siglas de estados dos EUA que não coincidem com siglas brasileiras.
const US_STATES: &[&str] = &[
    "ak", "az", "ar", "ca", "co", "ct", "de", "fl", "ga", "hi", "id", "il", "in", "ia", "ks", "ky",
    "la", "me", "md", "mi", "mn", "mo", "ne", "nv", "nh", "nj", "nm", "ny", "nc", "nd", "oh", "ok",
    "or", "ri", "sd", "tn", "tx", "ut", "vt", "va", "wa", "wv", "wi", "wy", "dc",
];

fn mentions_foreign(location: &str) -> bool {
    if has_phrase(&padded_tokens(location), FOREIGN_PLACES) {
        return true;
    }
    // "Austin, TX": sigla de estado americano depois da vírgula.
    normalize_text(location).split(',').skip(1).any(|part| {
        let part = part.trim();
        US_STATES.contains(&part)
    })
}

/// Texto da vaga que só faz sentido no Brasil.
fn description_points_to_brazil(description: &str) -> bool {
    let tokens = padded_tokens(description);
    has_phrase(
        &tokens,
        &[
            "brasil",
            "brazil",
            "clt",
            "vale refeicao",
            "vale alimentacao",
            "pj ou clt",
            "regime clt",
            "cnpj",
        ],
    )
}

pub fn classify(
    location: Option<&str>,
    country_code: Option<&str>,
    description: Option<&str>,
) -> Scope {
    let location = location.unwrap_or_default();
    let description = description.unwrap_or_default();
    let restricted = explicitly_restricted_outside_brazil(&normalize_text(location))
        || explicitly_restricted_outside_brazil(&normalize_text(description));
    if restricted {
        return Scope::Outside;
    }
    if mentions_brazil(location) {
        return Scope::Brazil;
    }
    match country_code.map(str::to_ascii_uppercase).as_deref() {
        Some("BR") => return Scope::Brazil,
        Some(_) => return Scope::Outside,
        None => {}
    }
    if mentions_foreign(location) {
        return Scope::Outside;
    }
    if description_points_to_brazil(description) {
        return Scope::Brazil;
    }
    Scope::Unknown
}

/// Preferência "Somente Brasil (estrito)": ligada por padrão.
pub async fn brazil_only<'e, E>(executor: E) -> bool
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(BRAZIL_ONLY_KEY)
        .fetch_optional(executor)
        .await
        .ok()
        .flatten();
    value.as_deref() != Some("0")
}

/// Versão da regra: ao mudar, todas as vagas são reclassificadas.
const RULE_VERSION: &str = "1";
const RULE_KEY: &str = "jobs.brazil_scope_rule";

/// Classifica as vagas ainda sem classificação (depois da migration e de
/// mudanças na regra). Idempotente; nada é apagado.
pub async fn backfill(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let rule: Option<String> = sqlx::query_scalar("SELECT value FROM app_metadata WHERE key = ?")
        .bind(RULE_KEY)
        .fetch_optional(pool)
        .await?;
    if rule.as_deref() != Some(RULE_VERSION) {
        let mut transaction = pool.begin().await?;
        sqlx::query("UPDATE jobs SET brazil_scope = NULL")
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "INSERT INTO app_metadata (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(RULE_KEY)
        .bind(RULE_VERSION)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
    }
    let mut transaction = pool.begin().await?;
    let classified = classify_pending(&mut transaction).await?;
    transaction.commit().await?;
    Ok(classified)
}

type PendingRow = (i64, Option<String>, Option<String>, Option<String>);

/// Classifica as vagas com `brazil_scope` vazio (novas ou alteradas).
pub async fn classify_pending(connection: &mut sqlx::SqliteConnection) -> Result<u64, sqlx::Error> {
    let rows: Vec<PendingRow> = sqlx::query_as(
        "SELECT id, location_text, country_code, description_plain FROM jobs WHERE brazil_scope IS NULL",
    )
    .fetch_all(&mut *connection)
    .await?;
    for (id, location, country, description) in &rows {
        let scope = classify(
            location.as_deref(),
            country.as_deref(),
            description.as_deref(),
        );
        sqlx::query("UPDATE jobs SET brazil_scope = ? WHERE id = ?")
            .bind(scope.as_str())
            .bind(id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(rows.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc(location: &str) -> Scope {
        classify(Some(location), None, None)
    }

    #[test]
    fn brazilian_places_are_brazil() {
        for location in [
            "São Paulo",
            "Sao Paulo, SP",
            "Belo Horizonte, MG",
            "Remote - Brazil",
            "Brasil (Remoto)",
            "Florianópolis",
            "Campinas - SP",
            "Remote, Brazil; Remote, Mexico",
            "LATAM (Brazil)",
        ] {
            assert_eq!(loc(location), Scope::Brazil, "{location}");
        }
    }

    #[test]
    fn foreign_places_are_outside() {
        for location in [
            "Toronto",
            "Remote US",
            "Remote, Canada; Remote, United States",
            "USA, Canada, USA timezones",
            "India",
            "Remote, United Kingdom",
            "UK Only",
            "Poland",
            "Mexico",
            "Austin, TX",
            "France,  Germany,  Netherlands,  Spain,  UK",
            "Lisboa, Portugal",
        ] {
            assert_eq!(loc(location), Scope::Outside, "{location}");
        }
    }

    #[test]
    fn generic_remote_is_unknown_unless_the_text_points_to_brazil() {
        for location in [
            "Remote (worldwide)",
            "Worldwide",
            "LATAM",
            "Americas",
            "Remoto",
            "",
        ] {
            assert_eq!(loc(location), Scope::Unknown, "{location:?}");
        }
        assert_eq!(
            classify(Some("Remoto"), None, Some("Contratação CLT, vale refeição")),
            Scope::Brazil
        );
        assert_eq!(
            classify(
                Some("Worldwide"),
                None,
                Some("Applicants must reside in the US")
            ),
            Scope::Outside
        );
    }

    #[test]
    fn structured_country_counts() {
        assert_eq!(classify(Some("Remote"), Some("BR"), None), Scope::Brazil);
        assert_eq!(classify(Some("Remote"), Some("US"), None), Scope::Outside);
        // O texto do local citando o Brasil vale mais que um país estruturado divergente.
        assert_eq!(classify(Some("São Paulo"), Some("US"), None), Scope::Brazil);
    }

    #[test]
    fn short_words_do_not_match_inside_other_words() {
        // "us" e "est" só valem como palavra inteira.
        assert_eq!(loc("Remote, Austria"), Scope::Outside);
        assert_eq!(loc("Vespasiano"), Scope::Unknown);
        // Sigla que pode ser estado do Brasil ou dos EUA: indeterminado.
        assert_eq!(loc("Pittsburgh, PA"), Scope::Unknown);
    }
}
