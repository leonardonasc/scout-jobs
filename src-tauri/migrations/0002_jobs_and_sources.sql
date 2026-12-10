CREATE TABLE companies (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    canonical_domain TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (normalized_name, canonical_domain)
);

CREATE TABLE job_sources (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    adapter TEXT NOT NULL CHECK (adapter IN ('greenhouse', 'lever', 'ashby')),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    interval_seconds INTEGER NOT NULL DEFAULT 3600 CHECK (interval_seconds >= 60),
    next_run_at INTEGER,
    last_attempt_at INTEGER,
    last_success_at INTEGER,
    consecutive_failures INTEGER NOT NULL DEFAULT 0 CHECK (consecutive_failures >= 0),
    pause_reason TEXT,
    exhaustive INTEGER NOT NULL DEFAULT 0 CHECK (exhaustive IN (0, 1)),
    scope_revision INTEGER NOT NULL DEFAULT 1 CHECK (scope_revision > 0),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'ready', 'active', 'paused', 'error')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE source_configs (
    source_id INTEGER PRIMARY KEY REFERENCES job_sources(id) ON DELETE RESTRICT,
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    config_json TEXT NOT NULL DEFAULT '{}',
    policy_reviewed_at INTEGER
);

CREATE TABLE jobs (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    company_id INTEGER REFERENCES companies(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    description_plain TEXT,
    seniority TEXT,
    workplace TEXT,
    employment_type TEXT,
    location_text TEXT,
    country_code TEXT,
    published_at INTEGER,
    first_seen_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'unverified' CHECK (status IN ('active', 'unverified', 'suspected_closed', 'closed')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE job_source_entries (
    id INTEGER PRIMARY KEY,
    job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE RESTRICT,
    source_id INTEGER NOT NULL REFERENCES job_sources(id) ON DELETE RESTRICT,
    external_id TEXT,
    original_url TEXT NOT NULL,
    canonical_url TEXT,
    content_hash TEXT NOT NULL,
    first_seen_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    missing_complete_count INTEGER NOT NULL DEFAULT 0 CHECK (missing_complete_count >= 0),
    availability TEXT NOT NULL DEFAULT 'unknown' CHECK (availability IN ('unknown', 'available', 'suspected_closed', 'closed')),
    last_complete_run_id INTEGER,
    scope_revision INTEGER NOT NULL,
    UNIQUE (source_id, external_id),
    UNIQUE (source_id, original_url)
);

CREATE TABLE job_duplicates (
    id INTEGER PRIMARY KEY,
    left_job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE RESTRICT,
    right_job_id INTEGER NOT NULL REFERENCES jobs(id) ON DELETE RESTRICT,
    evidence_json TEXT NOT NULL,
    confidence REAL NOT NULL CHECK (confidence >= 0 AND confidence <= 1),
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'confirmed', 'rejected')),
    created_at INTEGER NOT NULL,
    CHECK (left_job_id < right_job_id),
    UNIQUE (left_job_id, right_job_id)
);

CREATE TABLE scan_runs (
    id INTEGER PRIMARY KEY,
    public_id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16)))),
    trigger TEXT NOT NULL CHECK (trigger IN ('manual', 'startup', 'scheduled')),
    state TEXT NOT NULL CHECK (state IN ('running', 'succeeded', 'partial', 'failed', 'cancelled')),
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    aggregate_counts_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE scan_source_runs (
    id INTEGER PRIMARY KEY,
    scan_run_id INTEGER NOT NULL REFERENCES scan_runs(id) ON DELETE RESTRICT,
    source_id INTEGER NOT NULL REFERENCES job_sources(id) ON DELETE RESTRICT,
    state TEXT NOT NULL CHECK (state IN ('running', 'succeeded', 'partial', 'failed', 'cancelled')),
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    complete INTEGER NOT NULL DEFAULT 0 CHECK (complete IN (0, 1)),
    scope_revision INTEGER NOT NULL,
    pages_scanned INTEGER NOT NULL DEFAULT 0 CHECK (pages_scanned >= 0),
    counts_json TEXT NOT NULL DEFAULT '{}',
    UNIQUE (scan_run_id, source_id)
);

CREATE TABLE scan_errors (
    id INTEGER PRIMARY KEY,
    source_run_id INTEGER NOT NULL REFERENCES scan_source_runs(id) ON DELETE RESTRICT,
    code TEXT NOT NULL,
    sanitized_message TEXT NOT NULL,
    occurred_at INTEGER NOT NULL
);

CREATE INDEX idx_jobs_seen ON jobs(first_seen_at DESC, id DESC);
CREATE UNIQUE INDEX idx_job_sources_adapter_board ON job_sources(adapter, url);
CREATE INDEX idx_jobs_company ON jobs(company_id);
CREATE INDEX idx_jobs_filter ON jobs(status, seniority, workplace, country_code);
CREATE INDEX idx_source_entries_job ON job_source_entries(job_id);
CREATE INDEX idx_source_entries_source_seen ON job_source_entries(source_id, last_seen_at);
CREATE INDEX idx_scan_source_runs_source_started ON scan_source_runs(source_id, started_at DESC);
CREATE INDEX idx_scan_errors_source_run ON scan_errors(source_run_id, occurred_at);

UPDATE app_metadata SET value = '2' WHERE key = 'schema_epoch';
