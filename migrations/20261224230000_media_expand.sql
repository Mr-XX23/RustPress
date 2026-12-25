ALTER TABLE media ADD COLUMN width INTEGER NULL;
ALTER TABLE media ADD COLUMN height INTEGER NULL;

UPDATE app_meta SET value = '13' WHERE key = 'schema_phase';
