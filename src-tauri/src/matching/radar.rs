//! Radar de estudos: competências que mais aparecem nas vagas que você
//! coletou e que faltam no seu perfil. Conta por vaga (não por ocorrência de
//! palavra) e nunca extrapola para o mercado: o resultado diz de qual amostra
//! veio.

use std::collections::BTreeMap;

use serde::Serialize;

/// Abaixo disto o radar avisa que a amostra é pequena.
pub const SMALL_SAMPLE: usize = 20;
const MAX_GAPS: usize = 15;
const MAX_STRENGTHS: usize = 10;

/// Requisito de competência já avaliado de uma vaga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSkill {
    pub name: String,
    pub required: bool,
    pub met: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarItem {
    pub name: String,
    /// Vagas da amostra que pedem a competência.
    pub jobs: usize,
    pub required_jobs: usize,
    pub desired_jobs: usize,
    /// Percentual das vagas da amostra (arredondado).
    pub share: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyRadar {
    /// Vagas que entraram na amostra (após filtros e sem as inelegíveis).
    pub sample_size: usize,
    /// Dessas, quantas citam ao menos uma competência reconhecida.
    pub jobs_with_skills: usize,
    pub small_sample: bool,
    /// Faltam no perfil, das mais pedidas para as menos.
    pub gaps: Vec<RadarItem>,
    /// Já estão no perfil e são muito pedidas.
    pub strengths: Vec<RadarItem>,
}

#[derive(Default)]
struct Tally {
    required: usize,
    desired: usize,
    met: bool,
}

/// Agrega as competências de cada vaga (uma contagem por vaga).
pub fn aggregate(jobs: &[Vec<JobSkill>]) -> StudyRadar {
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut jobs_with_skills = 0;
    for skills in jobs {
        // Mesma competência duas vezes na vaga: vale a mais forte (obrigatória).
        let mut per_job: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
        for skill in skills {
            let entry = per_job
                .entry(skill.name.as_str())
                .or_insert((false, skill.met));
            entry.0 |= skill.required;
            entry.1 |= skill.met;
        }
        if !per_job.is_empty() {
            jobs_with_skills += 1;
        }
        for (name, (required, met)) in per_job {
            let tally = tallies.entry(name.to_string()).or_default();
            if required {
                tally.required += 1;
            } else {
                tally.desired += 1;
            }
            tally.met |= met;
        }
    }
    let sample_size = jobs.len();
    let share = |count: usize| {
        (count * 100 + sample_size / 2)
            .checked_div(sample_size)
            .map_or(0, |value| value.min(100) as u8)
    };
    let mut items: Vec<(bool, RadarItem)> = tallies
        .into_iter()
        .map(|(name, tally)| {
            let jobs = tally.required + tally.desired;
            (
                tally.met,
                RadarItem {
                    name,
                    jobs,
                    required_jobs: tally.required,
                    desired_jobs: tally.desired,
                    share: share(jobs),
                },
            )
        })
        .collect();
    // Obrigatório pesa 3x desejável (mesma regra do matching); empate por nome.
    items.sort_by(|(_, a), (_, b)| {
        let weight = |item: &RadarItem| item.required_jobs * 3 + item.desired_jobs;
        weight(b).cmp(&weight(a)).then_with(|| a.name.cmp(&b.name))
    });
    let (strengths, gaps): (Vec<_>, Vec<_>) = items.into_iter().partition(|(met, _)| *met);
    StudyRadar {
        sample_size,
        jobs_with_skills,
        small_sample: sample_size < SMALL_SAMPLE,
        gaps: gaps
            .into_iter()
            .map(|(_, item)| item)
            .take(MAX_GAPS)
            .collect(),
        strengths: strengths
            .into_iter()
            .map(|(_, item)| item)
            .take(MAX_STRENGTHS)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, required: bool, met: bool) -> JobSkill {
        JobSkill {
            name: name.into(),
            required,
            met,
        }
    }

    #[test]
    fn counts_once_per_job_and_ranks_required_first() {
        let jobs = vec![
            vec![
                skill("Kubernetes", true, false),
                skill("Kubernetes", false, false),
                skill("React", true, true),
            ],
            vec![skill("Kubernetes", false, false), skill("AWS", true, false)],
            vec![skill("AWS", true, false)],
            vec![],
        ];
        let radar = aggregate(&jobs);
        assert_eq!(radar.sample_size, 4);
        assert_eq!(radar.jobs_with_skills, 3);
        assert!(radar.small_sample);
        let names: Vec<_> = radar.gaps.iter().map(|item| item.name.as_str()).collect();
        // AWS: 2 obrigatórias (peso 6); Kubernetes: 1 obrigatória + 1 desejável (4).
        assert_eq!(names, vec!["AWS", "Kubernetes"]);
        let kubernetes = &radar.gaps[1];
        assert_eq!(
            (
                kubernetes.jobs,
                kubernetes.required_jobs,
                kubernetes.desired_jobs
            ),
            (2, 1, 1)
        );
        assert_eq!(kubernetes.share, 50);
        assert_eq!(radar.strengths.len(), 1);
        assert_eq!(radar.strengths[0].name, "React");
    }

    #[test]
    fn empty_sample_is_explicit() {
        let radar = aggregate(&[]);
        assert_eq!((radar.sample_size, radar.gaps.len()), (0, 0));
        assert!(radar.small_sample);
    }
}
