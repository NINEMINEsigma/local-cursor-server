-- Snapshot the provider label at call time; historical labels are unknown.
ALTER TABLE llm_calls ADD COLUMN provider_name TEXT;
