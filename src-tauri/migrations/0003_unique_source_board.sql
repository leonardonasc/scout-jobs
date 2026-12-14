CREATE UNIQUE INDEX idx_job_sources_adapter_board ON job_sources(adapter, url);

UPDATE app_metadata SET value = '3' WHERE key = 'schema_epoch';
