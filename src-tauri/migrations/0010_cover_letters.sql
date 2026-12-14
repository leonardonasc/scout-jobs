-- Cartas de apresentação e respostas a perguntas de candidatura (Fase 5).
-- Cada linha é uma versão salva e imutável; nada é apagado automaticamente.
CREATE TABLE cover_letters (
    id INTEGER PRIMARY KEY,
    job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('letter', 'answer')),
    question TEXT,
    language TEXT NOT NULL CHECK (language IN ('pt', 'en')),
    generator TEXT NOT NULL,
    content TEXT NOT NULL,
    profile_snapshot_id INTEGER NOT NULL REFERENCES profile_snapshots(id) ON DELETE RESTRICT,
    created_at INTEGER NOT NULL
);

CREATE INDEX cover_letters_job ON cover_letters(job_id, created_at DESC);
