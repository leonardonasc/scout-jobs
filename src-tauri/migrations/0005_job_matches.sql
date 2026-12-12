-- Cache do matching determinístico (Fase 4). Pode ser apagado e recalculado
-- a qualquer momento: a chave cobre perfil, vaga, pesos e versões.
CREATE TABLE job_matches (
    job_id INTEGER PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
    match_key TEXT NOT NULL,
    score INTEGER CHECK (score IS NULL OR score BETWEEN 0 AND 100),
    coverage INTEGER NOT NULL CHECK (coverage BETWEEN 0 AND 100),
    eligibility TEXT NOT NULL CHECK (eligibility IN ('eligible', 'ineligible', 'unknown')),
    incomplete INTEGER NOT NULL CHECK (incomplete IN (0, 1)),
    classification TEXT,
    result_json TEXT NOT NULL,
    computed_at INTEGER NOT NULL
);

CREATE INDEX job_matches_score ON job_matches(score);
