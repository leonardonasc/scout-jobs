-- Páginas públicas de empresas na Gupy (decisão do usuário, 14/12/2026):
-- amplia o CHECK de adapter pelo mesmo procedimento da 0011.
PRAGMA writable_schema = ON;

UPDATE sqlite_master
SET sql = replace(sql, 'CHECK (adapter IN (''greenhouse'', ''lever'', ''ashby'', ''himalayas'', ''remotive'', ''jobicy'', ''remoteok''))', 'CHECK (adapter IN (''greenhouse'', ''lever'', ''ashby'', ''himalayas'', ''remotive'', ''jobicy'', ''remoteok'', ''gupy''))')
WHERE type = 'table' AND name = 'job_sources';

PRAGMA writable_schema = RESET;

CREATE TEMP TABLE migration_0014_guard (ok INTEGER NOT NULL CHECK (ok = 1));
INSERT INTO migration_0014_guard
SELECT COUNT(*) FROM sqlite_master
WHERE type = 'table' AND name = 'job_sources' AND instr(sql, '''gupy''') > 0;
DROP TABLE migration_0014_guard;

CREATE TABLE migration_0014_bump (id INTEGER);
DROP TABLE migration_0014_bump;
