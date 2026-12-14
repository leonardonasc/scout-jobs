-- Fontes de APIs públicas de vagas (Fase 8): amplia o CHECK de adapter.
-- job_sources tem filhas com ON DELETE RESTRICT, e o sqlx roda a migration
-- dentro de uma transação, onde foreign_keys não pode ser desligado; recriar
-- a tabela falharia no DROP. Afrouxar um CHECK não muda o conteúdo em disco,
-- então segue o procedimento documentado em sqlite.org/lang_altertable.html
-- ("other kinds of table schema changes"): troca só o texto do CHECK no
-- esquema, recarrega o esquema, confere que a troca aconteceu (senão a
-- migration falha e nada é gravado) e força as outras conexões a relerem.
PRAGMA writable_schema = ON;

UPDATE sqlite_master
SET sql = replace(sql, 'CHECK (adapter IN (''greenhouse'', ''lever'', ''ashby''))', 'CHECK (adapter IN (''greenhouse'', ''lever'', ''ashby'', ''himalayas'', ''remotive'', ''jobicy'', ''remoteok''))')
WHERE type = 'table' AND name = 'job_sources';

PRAGMA writable_schema = RESET;

CREATE TEMP TABLE migration_0011_guard (ok INTEGER NOT NULL CHECK (ok = 1));
INSERT INTO migration_0011_guard
SELECT COUNT(*) FROM sqlite_master
WHERE type = 'table' AND name = 'job_sources' AND instr(sql, '''remoteok''') > 0;
DROP TABLE migration_0011_guard;

-- DDL comum incrementa o schema_version: conexões já abertas releem o esquema.
CREATE TABLE migration_0011_bump (id INTEGER);
DROP TABLE migration_0011_bump;
