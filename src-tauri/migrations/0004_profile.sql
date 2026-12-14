-- Fase 3: perfil local ("Meu contexto"). Perfil único (singleton), revisão
-- incremental para impedir sobrescrita silenciosa e visibilidade por item.
-- Visibilidade: 'visible' (currículo e IA local), 'no_ai' (currículo, nunca
-- contexto de IA), 'private' (somente armazenado; não sai do perfil).
-- Datas de carreira em 'YYYY-MM'; timestamps em UTC epoch ms.

CREATE TABLE profiles (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    full_name TEXT NOT NULL DEFAULT '',
    headline TEXT,
    summary TEXT,
    email TEXT,
    phone TEXT,
    city TEXT,
    region TEXT,
    country_code TEXT CHECK (country_code IS NULL OR length(country_code) = 2),
    links_json TEXT NOT NULL DEFAULT '{}',
    seniority TEXT CHECK (seniority IS NULL OR seniority IN ('internship', 'trainee', 'junior', 'mid', 'senior', 'lead')),
    free_context TEXT,
    visibility_json TEXT NOT NULL DEFAULT '{}',
    revision INTEGER NOT NULL CHECK (revision > 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE skills (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    normalized_key TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
);

CREATE TABLE career_directions (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    objective TEXT,
    priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 5),
    roles_json TEXT NOT NULL DEFAULT '[]',
    focus_skills_json TEXT NOT NULL DEFAULT '[]',
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE job_preferences (
    profile_id INTEGER PRIMARY KEY REFERENCES profiles(id) ON DELETE RESTRICT,
    workplaces_json TEXT NOT NULL DEFAULT '[]',
    seniorities_json TEXT NOT NULL DEFAULT '[]',
    regions_json TEXT NOT NULL DEFAULT '[]',
    remote_brazil INTEGER NOT NULL DEFAULT 0 CHECK (remote_brazil IN (0, 1)),
    contract_types_json TEXT NOT NULL DEFAULT '[]',
    salary_min INTEGER CHECK (salary_min IS NULL OR salary_min >= 0),
    salary_max INTEGER CHECK (salary_max IS NULL OR salary_max >= 0),
    salary_currency TEXT CHECK (salary_currency IS NULL OR length(salary_currency) = 3),
    salary_period TEXT CHECK (salary_period IS NULL OR salary_period IN ('month', 'year', 'hour')),
    exclusions_json TEXT NOT NULL DEFAULT '[]',
    updated_at INTEGER NOT NULL,
    CHECK (salary_min IS NULL OR salary_max IS NULL OR salary_min <= salary_max),
    CHECK ((salary_min IS NULL AND salary_max IS NULL) OR (salary_currency IS NOT NULL AND salary_period IS NOT NULL))
);

CREATE TABLE experiences (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    company TEXT NOT NULL,
    role TEXT NOT NULL,
    employment_type TEXT CHECK (employment_type IS NULL OR employment_type IN ('clt', 'pj', 'internship', 'freelance', 'temporary', 'other')),
    location TEXT,
    start_date TEXT NOT NULL CHECK (length(start_date) = 7),
    end_date TEXT CHECK (end_date IS NULL OR length(end_date) = 7),
    is_current INTEGER NOT NULL DEFAULT 0 CHECK (is_current IN (0, 1)),
    description TEXT,
    achievements_json TEXT NOT NULL DEFAULT '[]',
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (is_current = 0 OR end_date IS NULL),
    CHECK (end_date IS NULL OR end_date >= start_date)
);

CREATE TABLE experience_skills (
    experience_id INTEGER NOT NULL REFERENCES experiences(id) ON DELETE CASCADE,
    skill_id INTEGER NOT NULL REFERENCES skills(id) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL,
    PRIMARY KEY (experience_id, skill_id)
);

CREATE TABLE projects (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('personal', 'academic', 'open_source', 'freelance', 'other')),
    description TEXT,
    features_json TEXT NOT NULL DEFAULT '[]',
    repo_url TEXT,
    demo_url TEXT,
    start_date TEXT CHECK (start_date IS NULL OR length(start_date) = 7),
    end_date TEXT CHECK (end_date IS NULL OR length(end_date) = 7),
    imported_metadata_json TEXT,
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (start_date IS NULL OR end_date IS NULL OR end_date >= start_date)
);

CREATE TABLE project_skills (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    skill_id INTEGER NOT NULL REFERENCES skills(id) ON DELETE RESTRICT,
    sort_order INTEGER NOT NULL,
    PRIMARY KEY (project_id, skill_id)
);

CREATE TABLE educations (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK (kind IN ('degree', 'technical', 'course')),
    institution TEXT NOT NULL,
    course TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('completed', 'in_progress', 'incomplete')),
    start_date TEXT CHECK (start_date IS NULL OR length(start_date) = 7),
    end_date TEXT CHECK (end_date IS NULL OR length(end_date) = 7),
    workload_hours INTEGER CHECK (workload_hours IS NULL OR workload_hours > 0),
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (start_date IS NULL OR end_date IS NULL OR end_date >= start_date)
);

CREATE TABLE certifications (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    issuer TEXT,
    issued_at TEXT CHECK (issued_at IS NULL OR length(issued_at) = 7),
    expires_at TEXT CHECK (expires_at IS NULL OR length(expires_at) = 7),
    credential_url TEXT,
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (issued_at IS NULL OR expires_at IS NULL OR expires_at >= issued_at)
);

CREATE TABLE languages (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    language TEXT NOT NULL,
    normalized_key TEXT NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('basic', 'intermediate', 'advanced', 'fluent', 'native')),
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (profile_id, normalized_key)
);

CREATE TABLE profile_skills (
    id INTEGER PRIMARY KEY,
    profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE RESTRICT,
    skill_id INTEGER NOT NULL REFERENCES skills(id) ON DELETE RESTRICT,
    category TEXT CHECK (category IS NULL OR category IN ('language', 'framework', 'database', 'cloud', 'tool', 'practice', 'soft', 'other')),
    level TEXT CHECK (level IS NULL OR level IN ('beginner', 'intermediate', 'advanced', 'expert')),
    years_experience REAL CHECK (years_experience IS NULL OR (years_experience >= 0 AND years_experience <= 60)),
    context TEXT,
    visibility TEXT NOT NULL DEFAULT 'visible' CHECK (visibility IN ('visible', 'no_ai', 'private')),
    sort_order INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE (profile_id, skill_id)
);

CREATE TABLE skill_evidence (
    id INTEGER PRIMARY KEY,
    profile_skill_id INTEGER NOT NULL REFERENCES profile_skills(id) ON DELETE CASCADE,
    experience_id INTEGER REFERENCES experiences(id) ON DELETE RESTRICT,
    project_id INTEGER REFERENCES projects(id) ON DELETE RESTRICT,
    description TEXT,
    sort_order INTEGER NOT NULL,
    CHECK (experience_id IS NULL OR project_id IS NULL),
    CHECK (experience_id IS NOT NULL OR project_id IS NOT NULL OR description IS NOT NULL)
);

CREATE INDEX idx_career_directions_profile ON career_directions(profile_id, sort_order);
CREATE INDEX idx_experiences_profile ON experiences(profile_id, sort_order);
CREATE INDEX idx_experience_skills_skill ON experience_skills(skill_id);
CREATE INDEX idx_projects_profile ON projects(profile_id, sort_order);
CREATE INDEX idx_project_skills_skill ON project_skills(skill_id);
CREATE INDEX idx_educations_profile ON educations(profile_id, sort_order);
CREATE INDEX idx_certifications_profile ON certifications(profile_id, sort_order);
CREATE INDEX idx_languages_profile ON languages(profile_id, sort_order);
CREATE INDEX idx_profile_skills_profile ON profile_skills(profile_id, sort_order);
CREATE INDEX idx_skill_evidence_skill ON skill_evidence(profile_skill_id);
CREATE INDEX idx_skill_evidence_experience ON skill_evidence(experience_id);
CREATE INDEX idx_skill_evidence_project ON skill_evidence(project_id);

UPDATE app_metadata SET value = '4' WHERE key = 'schema_epoch';
