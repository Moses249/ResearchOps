-- Explicit initialization only. Never run from startup or a GET request.
-- Application checks schema owner/version before using an existing installation.
CREATE SCHEMA researchops_settings;
REVOKE ALL ON SCHEMA researchops_settings FROM PUBLIC;
CREATE TABLE researchops_settings.schema_version (
  singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
  version integer NOT NULL CHECK (version = 1)
);
INSERT INTO researchops_settings.schema_version VALUES (true, 1);
CREATE TABLE researchops_settings.workspaces (
  workspace_id uuid PRIMARY KEY,
  backend text NOT NULL CHECK (backend IN ('supabase','local')),
  revision bigint NOT NULL CHECK (revision > 0),
  envelope jsonb NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE researchops_settings.attempts (
  workspace_id uuid NOT NULL REFERENCES researchops_settings.workspaces,
  attempt_id uuid NOT NULL,
  expected_revision bigint NOT NULL,
  payload_hash text NOT NULL,
  revision bigint NOT NULL,
  PRIMARY KEY (workspace_id, attempt_id)
);
ALTER TABLE researchops_settings.schema_version ENABLE ROW LEVEL SECURITY;
ALTER TABLE researchops_settings.workspaces ENABLE ROW LEVEL SECURITY;
ALTER TABLE researchops_settings.attempts ENABLE ROW LEVEL SECURITY;
CREATE POLICY settings_owner ON researchops_settings.schema_version TO CURRENT_USER USING (true) WITH CHECK (true);
CREATE POLICY settings_owner ON researchops_settings.workspaces TO CURRENT_USER USING (true) WITH CHECK (true);
CREATE POLICY settings_owner ON researchops_settings.attempts TO CURRENT_USER USING (true) WITH CHECK (true);
REVOKE ALL ON ALL TABLES IN SCHEMA researchops_settings FROM PUBLIC;
DO $$ DECLARE r text; BEGIN
  FOREACH r IN ARRAY ARRAY['anon','authenticated'] LOOP
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname=r) THEN
      EXECUTE format('REVOKE ALL ON SCHEMA researchops_settings FROM %I',r);
      EXECUTE format('REVOKE ALL ON ALL TABLES IN SCHEMA researchops_settings FROM %I',r);
    END IF;
  END LOOP;
END $$;
