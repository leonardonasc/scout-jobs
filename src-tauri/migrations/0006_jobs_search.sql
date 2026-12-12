-- Busca de vagas (Fase 4): índice FTS5 com trigramas, sem diferenciar
-- maiúsculas nem acentos. Mantido por gatilhos; é derivado de `jobs` e não
-- entra na cópia de restauração (os gatilhos o refazem).
CREATE VIRTUAL TABLE jobs_fts USING fts5(
    title,
    company,
    description,
    tokenize = 'trigram remove_diacritics 1'
);

INSERT INTO jobs_fts (rowid, title, company, description)
SELECT j.id, j.title, COALESCE(c.name, ''), COALESCE(j.description_plain, '')
FROM jobs j LEFT JOIN companies c ON c.id = j.company_id;

CREATE TRIGGER jobs_fts_after_insert AFTER INSERT ON jobs BEGIN
    INSERT INTO jobs_fts (rowid, title, company, description)
    VALUES (
        new.id,
        new.title,
        COALESCE((SELECT name FROM companies WHERE id = new.company_id), ''),
        COALESCE(new.description_plain, '')
    );
END;

CREATE TRIGGER jobs_fts_after_delete AFTER DELETE ON jobs BEGIN
    DELETE FROM jobs_fts WHERE rowid = old.id;
END;

CREATE TRIGGER jobs_fts_after_update AFTER UPDATE OF title, company_id, description_plain ON jobs BEGIN
    DELETE FROM jobs_fts WHERE rowid = old.id;
    INSERT INTO jobs_fts (rowid, title, company, description)
    VALUES (
        new.id,
        new.title,
        COALESCE((SELECT name FROM companies WHERE id = new.company_id), ''),
        COALESCE(new.description_plain, '')
    );
END;
