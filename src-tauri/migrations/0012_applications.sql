-- Candidaturas (Fase 7): etapas personalizáveis, candidaturas manuais (de uma
-- vaga coletada ou externas), histórico, notas, contatos, agenda e lembretes.
-- Nada é enviado a ninguém: o app só registra o que a pessoa fez. Histórico é
-- preservado (RESTRICT); candidaturas são arquivadas, nunca apagadas sozinhas.

CREATE TABLE application_stages (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL,
    -- Etapa que encerra o processo: contratado, reprovado ou desistência.
    terminal_kind TEXT CHECK (terminal_kind IN ('hired', 'rejected', 'withdrawn')),
    -- Etapa que significa "candidatura enviada" (data de envio automática).
    marks_applied INTEGER NOT NULL DEFAULT 0 CHECK (marks_applied IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at INTEGER NOT NULL
);

INSERT INTO application_stages (name, sort_order, terminal_kind, marks_applied, created_at) VALUES
    ('Interessado', 1, NULL, 0, 0),
    ('Preparando', 2, NULL, 0, 0),
    ('Candidatado', 3, NULL, 1, 0),
    ('Em análise', 4, NULL, 0, 0),
    ('Entrevista', 5, NULL, 0, 0),
    ('Teste técnico', 6, NULL, 0, 0),
    ('Proposta', 7, NULL, 0, 0),
    ('Contratado', 8, 'hired', 0, 0),
    ('Reprovado', 9, 'rejected', 0, 0),
    ('Desistência', 10, 'withdrawn', 0, 0);

CREATE TABLE applications (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    job_id INTEGER REFERENCES jobs(id) ON DELETE RESTRICT,
    stage_id INTEGER NOT NULL REFERENCES application_stages(id) ON DELETE RESTRICT,
    title_snapshot TEXT NOT NULL,
    company_snapshot TEXT,
    url_snapshot TEXT,
    source_snapshot TEXT,
    applied_at INTEGER,
    resume_version_id INTEGER REFERENCES resume_versions(id) ON DELETE RESTRICT,
    cover_letter_id INTEGER REFERENCES cover_letters(id) ON DELETE RESTRICT,
    archived_at INTEGER,
    closure_reason TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- Uma candidatura por vaga coletada; externas (sem vaga) não têm limite.
CREATE UNIQUE INDEX applications_job ON applications(job_id) WHERE job_id IS NOT NULL;
CREATE INDEX applications_stage ON applications(stage_id, archived_at);

CREATE TABLE application_events (
    id INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE RESTRICT,
    event_type TEXT NOT NULL,
    old_value TEXT,
    new_value TEXT,
    occurred_at INTEGER NOT NULL
);

CREATE INDEX application_events_app ON application_events(application_id, occurred_at);

CREATE TABLE application_notes (
    id INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE RESTRICT,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE INDEX application_notes_app ON application_notes(application_id, created_at);

CREATE TABLE application_contacts (
    id INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    role TEXT,
    email TEXT,
    phone TEXT,
    link TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX application_contacts_app ON application_contacts(application_id);

CREATE TABLE calendar_events (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    application_id INTEGER REFERENCES applications(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('interview', 'test', 'deadline', 'other')),
    title TEXT NOT NULL,
    starts_at INTEGER NOT NULL,
    ends_at INTEGER,
    location TEXT,
    description TEXT,
    -- UID estável do .ics (o mesmo evento reexportado atualiza a agenda).
    uid TEXT NOT NULL UNIQUE,
    cancelled_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (ends_at IS NULL OR ends_at >= starts_at)
);

CREATE INDEX calendar_events_start ON calendar_events(starts_at);

CREATE TABLE reminders (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    application_id INTEGER REFERENCES applications(id) ON DELETE RESTRICT,
    calendar_event_id INTEGER REFERENCES calendar_events(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    due_at INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'done', 'dismissed')),
    origin TEXT NOT NULL CHECK (origin IN ('manual', 'suggested')),
    delivered_at INTEGER,
    -- Sugestões automáticas não se repetem (ex.: follow-up de uma candidatura).
    dedup_key TEXT UNIQUE,
    created_at INTEGER NOT NULL
);

CREATE INDEX reminders_due ON reminders(state, due_at);
