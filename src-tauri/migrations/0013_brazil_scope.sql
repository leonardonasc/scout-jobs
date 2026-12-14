-- "Somente Brasil (estrito)": classificação de cada vaga em br, outside ou
-- unknown, preenchida pelo app (backfill ao abrir e a cada gravação). Nenhuma
-- vaga é apagada; a lista só esconde as que não são do Brasil.
ALTER TABLE jobs ADD COLUMN brazil_scope TEXT CHECK (brazil_scope IN ('br', 'outside', 'unknown'));
CREATE INDEX jobs_brazil_scope ON jobs (brazil_scope);
