-- Vagas importadas à mão (Fase 5, JOB-06): colar texto ou ler o JSON-LD
-- `JobPosting` de uma URL indicada pela pessoa. Não são fontes de coleta:
-- nunca são verificadas, encerradas ou recoletadas automaticamente.
CREATE TABLE manual_job_entries (
    job_id INTEGER PRIMARY KEY REFERENCES jobs(id) ON DELETE RESTRICT,
    origin TEXT NOT NULL CHECK (origin IN ('text', 'url')),
    url TEXT,
    imported_at INTEGER NOT NULL
);

CREATE UNIQUE INDEX manual_job_entries_url ON manual_job_entries(url) WHERE url IS NOT NULL;
