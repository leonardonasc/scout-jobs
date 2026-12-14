-- Currículos por vaga (Fase 5). Nada aqui é apagado automaticamente.
-- Versões são imutáveis: editar e salvar cria a próxima versão.

-- Cópia do perfil usada por uma versão; deduplicada pelo hash do conteúdo.
CREATE TABLE profile_snapshots (
    id INTEGER PRIMARY KEY,
    revision INTEGER NOT NULL,
    content_json TEXT NOT NULL,
    content_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
);

CREATE TABLE resumes (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    job_id INTEGER UNIQUE REFERENCES jobs(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE resume_versions (
    id INTEGER PRIMARY KEY,
    resume_id INTEGER NOT NULL REFERENCES resumes(id) ON DELETE RESTRICT,
    version_no INTEGER NOT NULL CHECK (version_no >= 1),
    profile_snapshot_id INTEGER NOT NULL REFERENCES profile_snapshots(id) ON DELETE RESTRICT,
    job_snapshot_json TEXT NOT NULL,
    template_key TEXT NOT NULL,
    template_version INTEGER NOT NULL,
    language TEXT NOT NULL CHECK (language IN ('pt', 'en')),
    -- 'template' ou 'ollama:<modelo>' (de onde veio o rascunho revisado).
    generator TEXT NOT NULL,
    document_json TEXT NOT NULL,
    page_count INTEGER NOT NULL CHECK (page_count >= 1),
    created_at INTEGER NOT NULL,
    UNIQUE (resume_id, version_no)
);

-- Registro dos arquivos exportados (o arquivo fica onde a pessoa escolheu).
CREATE TABLE resume_exports (
    id INTEGER PRIMARY KEY,
    version_id INTEGER NOT NULL REFERENCES resume_versions(id) ON DELETE RESTRICT,
    format TEXT NOT NULL CHECK (format IN ('pdf')),
    file_name TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX resume_exports_version ON resume_exports(version_id);
