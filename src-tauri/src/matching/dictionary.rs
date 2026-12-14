//! Dicionário inicial de competências técnicas com aliases (versionado).
//! Aliases são equivalentes; relação entre tecnologias diferentes não é
//! tratada como domínio (MATCHING.md).

use super::text::{find_term, fold};

/// Muda sempre que entradas ou aliases mudam: invalida o cache de matches.
pub const DICTIONARY_VERSION: u32 = 1;

pub struct Entry {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
}

/// Aliases em minúsculas, sem acento. O primeiro alias é a forma canônica.
pub const ENTRIES: &[Entry] = &[
    Entry {
        name: "JavaScript",
        aliases: &["javascript", "js", "ecmascript", "es6"],
    },
    Entry {
        name: "TypeScript",
        aliases: &["typescript", "ts"],
    },
    Entry {
        name: "React",
        aliases: &["react", "react.js", "reactjs"],
    },
    Entry {
        name: "React Native",
        aliases: &["react native", "react-native"],
    },
    Entry {
        name: "Next.js",
        aliases: &["next.js", "nextjs", "next js"],
    },
    Entry {
        name: "Vue.js",
        aliases: &["vue", "vue.js", "vuejs"],
    },
    Entry {
        name: "Nuxt",
        aliases: &["nuxt", "nuxt.js", "nuxtjs"],
    },
    Entry {
        name: "Angular",
        aliases: &["angular", "angularjs"],
    },
    Entry {
        name: "Svelte",
        aliases: &["svelte", "sveltekit"],
    },
    Entry {
        name: "HTML",
        aliases: &["html", "html5"],
    },
    Entry {
        name: "CSS",
        aliases: &["css", "css3"],
    },
    Entry {
        name: "Sass",
        aliases: &["sass", "scss"],
    },
    Entry {
        name: "Tailwind CSS",
        aliases: &["tailwind", "tailwindcss", "tailwind css"],
    },
    Entry {
        name: "Redux",
        aliases: &["redux"],
    },
    Entry {
        name: "Node.js",
        aliases: &["node.js", "nodejs", "node js", "node"],
    },
    Entry {
        name: "Express",
        aliases: &["express", "express.js", "expressjs"],
    },
    Entry {
        name: "NestJS",
        aliases: &["nestjs", "nest.js", "nest js"],
    },
    Entry {
        name: "Deno",
        aliases: &["deno"],
    },
    Entry {
        name: "Python",
        aliases: &["python"],
    },
    Entry {
        name: "Django",
        aliases: &["django"],
    },
    Entry {
        name: "Flask",
        aliases: &["flask"],
    },
    Entry {
        name: "FastAPI",
        aliases: &["fastapi"],
    },
    Entry {
        name: "Java",
        aliases: &["java"],
    },
    Entry {
        name: "Spring",
        aliases: &["spring", "spring boot", "springboot"],
    },
    Entry {
        name: "Kotlin",
        aliases: &["kotlin"],
    },
    Entry {
        name: "Scala",
        aliases: &["scala"],
    },
    Entry {
        name: "C#",
        aliases: &["c#", "csharp"],
    },
    Entry {
        name: ".NET",
        aliases: &[".net", "dotnet", "asp.net", ".net core"],
    },
    Entry {
        name: "C++",
        aliases: &["c++", "cpp"],
    },
    Entry {
        name: "Go",
        aliases: &["golang"],
    },
    Entry {
        name: "Rust",
        aliases: &["rust"],
    },
    Entry {
        name: "PHP",
        aliases: &["php"],
    },
    Entry {
        name: "Laravel",
        aliases: &["laravel"],
    },
    Entry {
        name: "Ruby",
        aliases: &["ruby"],
    },
    Entry {
        name: "Ruby on Rails",
        aliases: &["rails", "ruby on rails"],
    },
    Entry {
        name: "Elixir",
        aliases: &["elixir"],
    },
    Entry {
        name: "Swift",
        aliases: &["swift"],
    },
    Entry {
        name: "Flutter",
        aliases: &["flutter"],
    },
    Entry {
        name: "Dart",
        aliases: &["dart"],
    },
    Entry {
        name: "SQL",
        aliases: &["sql"],
    },
    Entry {
        name: "PostgreSQL",
        aliases: &["postgresql", "postgres"],
    },
    Entry {
        name: "MySQL",
        aliases: &["mysql"],
    },
    Entry {
        name: "SQL Server",
        aliases: &["sql server", "mssql"],
    },
    Entry {
        name: "Oracle",
        aliases: &["oracle"],
    },
    Entry {
        name: "SQLite",
        aliases: &["sqlite"],
    },
    Entry {
        name: "MongoDB",
        aliases: &["mongodb", "mongo"],
    },
    Entry {
        name: "Redis",
        aliases: &["redis"],
    },
    Entry {
        name: "Elasticsearch",
        aliases: &["elasticsearch", "elastic search"],
    },
    Entry {
        name: "Kafka",
        aliases: &["kafka"],
    },
    Entry {
        name: "RabbitMQ",
        aliases: &["rabbitmq"],
    },
    Entry {
        name: "GraphQL",
        aliases: &["graphql"],
    },
    Entry {
        name: "REST",
        aliases: &[
            "restful",
            "api rest",
            "apis rest",
            "rest api",
            "rest apis",
            "apis restful",
        ],
    },
    Entry {
        name: "gRPC",
        aliases: &["grpc"],
    },
    Entry {
        name: "Docker",
        aliases: &["docker"],
    },
    Entry {
        name: "Kubernetes",
        aliases: &["kubernetes", "k8s"],
    },
    Entry {
        name: "Terraform",
        aliases: &["terraform"],
    },
    Entry {
        name: "AWS",
        aliases: &["aws", "amazon web services"],
    },
    Entry {
        name: "Azure",
        aliases: &["azure"],
    },
    Entry {
        name: "Google Cloud",
        aliases: &["gcp", "google cloud"],
    },
    Entry {
        name: "Linux",
        aliases: &["linux"],
    },
    Entry {
        name: "Git",
        aliases: &["git"],
    },
    Entry {
        name: "CI/CD",
        aliases: &["ci/cd", "ci cd", "github actions", "gitlab ci", "jenkins"],
    },
    Entry {
        name: "Jest",
        aliases: &["jest"],
    },
    Entry {
        name: "Cypress",
        aliases: &["cypress"],
    },
    Entry {
        name: "Playwright",
        aliases: &["playwright"],
    },
    Entry {
        name: "Testes automatizados",
        aliases: &[
            "testes automatizados",
            "automated tests",
            "automated testing",
            "tdd",
            "testes unitarios",
            "unit tests",
            "unit testing",
        ],
    },
    Entry {
        name: "Microsserviços",
        aliases: &["microsservicos", "microservicos", "microservices"],
    },
    Entry {
        name: "Figma",
        aliases: &["figma"],
    },
    Entry {
        name: "Power BI",
        aliases: &["power bi", "powerbi"],
    },
    Entry {
        name: "Pandas",
        aliases: &["pandas"],
    },
    Entry {
        name: "Spark",
        aliases: &["spark", "pyspark"],
    },
    Entry {
        name: "Machine Learning",
        aliases: &["machine learning", "aprendizado de maquina"],
    },
    Entry {
        name: "Scrum",
        aliases: &["scrum"],
    },
    Entry {
        name: "Kanban",
        aliases: &["kanban"],
    },
    Entry {
        name: "Tauri",
        aliases: &["tauri"],
    },
    Entry {
        name: "Electron",
        aliases: &["electron"],
    },
];

/// Competências do dicionário citadas no texto (já normalizado), sem repetir.
/// Competências citadas no texto, na ordem em que aparecem.
pub fn skills_in(folded: &str) -> Vec<&'static Entry> {
    // "React" não conta quando o texto só fala de React Native.
    let without_native = folded
        .replace("react native", "")
        .replace("react-native", "");
    let mut found: Vec<(usize, &'static Entry)> = ENTRIES
        .iter()
        .filter_map(|entry| {
            let text = if entry.name == "React" {
                without_native.as_str()
            } else {
                folded
            };
            entry
                .aliases
                .iter()
                .filter_map(|alias| find_term(text, alias))
                .min()
                .map(|position| (position, entry))
        })
        .collect();
    found.sort_by_key(|(position, _)| *position);
    found.into_iter().map(|(_, entry)| entry).collect()
}

/// Tecnologias citadas num texto livre (descrição de experiência), com o nome
/// do dicionário, na ordem em que aparecem. "Next" sozinho só vale como
/// Next.js quando o texto também cita React, TypeScript, JavaScript ou Node.
pub fn stacks_in_text(text: &str) -> Vec<String> {
    let folded = fold(text);
    let mut names: Vec<String> = skills_in(&folded)
        .iter()
        .map(|entry| entry.name.to_owned())
        .collect();
    let web = ["React", "TypeScript", "JavaScript", "Node.js"];
    if !names.iter().any(|name| name == "Next.js")
        && names.iter().any(|name| web.contains(&name.as_str()))
    {
        if let Some(next_at) = find_term(&folded, "next") {
            let before = names
                .iter()
                .filter(|name| {
                    ENTRIES
                        .iter()
                        .find(|entry| entry.name == name.as_str())
                        .and_then(|entry| {
                            entry
                                .aliases
                                .iter()
                                .filter_map(|alias| find_term(&folded, alias))
                                .min()
                        })
                        .is_some_and(|at| at < next_at)
                })
                .count();
            names.insert(before, "Next.js".to_owned());
        }
    }
    names
}

/// Forma canônica de uma competência do perfil: o nome do dicionário quando
/// algum alias bate exatamente; senão o texto normalizado.
pub fn canonical(name: &str) -> String {
    let folded = fold(name);
    ENTRIES
        .iter()
        .find(|entry| entry.aliases.contains(&folded.as_str()) || fold(entry.name) == folded)
        .map(|entry| fold(entry.name))
        .unwrap_or(folded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_from_free_text() {
        assert_eq!(
            stacks_in_text("Next, React, TypeScript"),
            vec!["Next.js", "React", "TypeScript"]
        );
        assert_eq!(
            stacks_in_text("Criei APIs em Node com PostgreSQL e Docker."),
            vec!["Node.js", "PostgreSQL", "Docker"]
        );
        // "next" em prosa, sem tecnologia web por perto, não vira Next.js.
        assert!(stacks_in_text("Planejei os next steps do time.").is_empty());
        assert!(stacks_in_text("").is_empty());
    }

    fn names(text: &str) -> Vec<&'static str> {
        skills_in(&fold(text))
            .iter()
            .map(|entry| entry.name)
            .collect()
    }

    #[test]
    fn finds_skills_with_aliases_and_symbols() {
        assert_eq!(
            names("Experiência com ReactJS, Node e PostgreSQL; C# é um plus"),
            vec!["React", "Node.js", "PostgreSQL", "C#"]
        );
        assert_eq!(names("Apps em React Native"), vec!["React Native"]);
        assert_eq!(names("JavaScript moderno"), vec!["JavaScript"]);
    }

    #[test]
    fn canonical_unifies_aliases() {
        assert_eq!(canonical("reactjs"), canonical("React"));
        assert_eq!(canonical("Postgres"), "postgresql");
        assert_eq!(canonical("Minha Skill"), "minha skill");
    }
}
