-- Exportação DOCX (Fase 5): amplia o CHECK de formato. O SQLite não altera
-- CHECK, então a tabela é recriada com os mesmos dados.
CREATE TABLE resume_exports_new (
    id INTEGER PRIMARY KEY,
    version_id INTEGER NOT NULL REFERENCES resume_versions(id) ON DELETE RESTRICT,
    format TEXT NOT NULL CHECK (format IN ('pdf', 'docx')),
    file_name TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

INSERT INTO resume_exports_new (id, version_id, format, file_name, sha256, created_at)
SELECT id, version_id, format, file_name, sha256, created_at FROM resume_exports;

DROP TABLE resume_exports;
ALTER TABLE resume_exports_new RENAME TO resume_exports;
CREATE INDEX resume_exports_version ON resume_exports(version_id);
