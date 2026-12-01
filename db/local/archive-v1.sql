-- Local archive v1. Portable schema/function definitions; no operational records or private pins.
CREATE SCHEMA __SCHEMA__;
CREATE TABLE __SCHEMA__."search_sources" ("source_id" text NOT NULL,
"country" text NOT NULL,
"weekday" smallint NOT NULL,
"lane" text NOT NULL,
"label" text NOT NULL,
"entry_point" text NOT NULL,
"entry_kind" text NOT NULL,
"enabled" boolean DEFAULT true NOT NULL,
"created_at" timestamp with time zone DEFAULT now() NOT NULL);
CREATE TABLE __SCHEMA__."batches" ("batch_id" text NOT NULL,
"country" text NOT NULL,
"checked_at" timestamp with time zone NOT NULL,
"payload" jsonb NOT NULL);
CREATE TABLE __SCHEMA__."search_runs" ("run_id" text NOT NULL,
"country" text NOT NULL,
"scope_date" date NOT NULL,
"weekday" smallint NOT NULL,
"mode" text NOT NULL,
"opened_at" timestamp with time zone DEFAULT now() NOT NULL,
"expected_sources" integer NOT NULL);
CREATE TABLE __SCHEMA__."search_queue" ("task_id" bigint GENERATED ALWAYS AS IDENTITY NOT NULL,
"run_id" text NOT NULL,
"country" text NOT NULL,
"source_id" text NOT NULL,
"cursor" text NOT NULL,
"parent_id" bigint,
"state" text DEFAULT 'pending'::text NOT NULL,
"attempts" integer DEFAULT 0 NOT NULL,
"lease_token" uuid,
"lease_until" timestamp with time zone,
"retry_after" timestamp with time zone DEFAULT now() NOT NULL,
"observed_count" integer,
"next_cursor" text,
"terminal_evidence" text,
"error_detail" text,
"updated_at" timestamp with time zone DEFAULT now() NOT NULL);
CREATE TABLE __SCHEMA__."discovery_manifest" ("task_id" bigint NOT NULL,
"run_id" text NOT NULL,
"country" text NOT NULL,
"item_id" text NOT NULL,
"job_key" text,
"title" text NOT NULL,
"url" text,
"disposition" text NOT NULL,
"exclusion_reason" text,
"observed_at" timestamp with time zone DEFAULT now() NOT NULL);
CREATE TABLE __SCHEMA__."verification_queue" ("country" text NOT NULL,
"job_key" text NOT NULL,
"url" text,
"state" text DEFAULT 'pending'::text NOT NULL,
"attempts" integer DEFAULT 0 NOT NULL,
"lease_token" uuid,
"lease_until" timestamp with time zone,
"retry_after" timestamp with time zone DEFAULT now() NOT NULL,
"error_detail" text,
"evidence_batch_id" text,
"verified_at" timestamp with time zone,
"updated_at" timestamp with time zone DEFAULT now() NOT NULL);
CREATE TABLE __SCHEMA__."omission_audit" ("run_id" text NOT NULL,
"country" text NOT NULL,
"job_key" text NOT NULL,
"audit_task_id" bigint NOT NULL,
"classification" text NOT NULL,
"prior_run_id" text,
"evidence" text NOT NULL,
"recorded_at" timestamp with time zone DEFAULT now() NOT NULL);
CREATE TABLE __SCHEMA__."priority_verification_queue" ("run_id" text NOT NULL,
"country" text NOT NULL,
"job_key" text NOT NULL,
"priority" integer NOT NULL,
"state" text DEFAULT 'pending'::text NOT NULL,
"attempted_at" timestamp with time zone,
"evidence" text,
"linkedin_state" text DEFAULT 'pending'::text NOT NULL,
"linkedin_display" text,
"linkedin_url" text,
"linkedin_checked_at" timestamp with time zone);
CREATE TABLE __SCHEMA__."verification_receipts" ("country" text NOT NULL,
"job_key" text NOT NULL,
"verified_at" timestamp with time zone NOT NULL,
"evidence_batch_id" text NOT NULL);
CREATE TABLE __SCHEMA__."candidate_scores" ("run_id" text NOT NULL,
"country" text NOT NULL,
"job_key" text NOT NULL,
"source_batch_id" text NOT NULL,
"company" text NOT NULL,
"title" text NOT NULL,
"location" text,
"posting_url" text,
"canonical_identity" text NOT NULL,
"assessed_at" timestamp with time zone,
"scope_eligible" boolean,
"entry_eligible" boolean,
"eligibility" text,
"grade" text,
"application_status" text,
"known_deadline" timestamp with time zone,
"evidence_date" date,
"evidence_urls" jsonb DEFAULT '[]'::jsonb NOT NULL,
"evidence_detail" text,
"requirements_detail" text,
"exclusion_reason" text,
"technical" integer,
"qualification" integer,
"career" integer,
"brand_or_region" integer,
"conditions" integer,
"fit_score" integer GENERATED ALWAYS AS (((((technical + qualification) + career) + brand_or_region) + conditions)) STORED,
"kr_work_track" text,
"remote_scope" text,
"remote_korea_status" text,
"remote_evidence" text);
CREATE TABLE __SCHEMA__."ranking_results" ("run_id" text NOT NULL,
"country" text NOT NULL,
"job_key" text NOT NULL,
"section" text NOT NULL,
"rank" integer NOT NULL,
"fit_score" integer NOT NULL,
"grade" text NOT NULL,
"recommendation" text NOT NULL,
"snapshot" jsonb NOT NULL);
CREATE TABLE __SCHEMA__."ranking_runs" ("run_id" text NOT NULL,
"as_of" date NOT NULL,
"mode" text NOT NULL,
"created_at" timestamp with time zone DEFAULT now() NOT NULL,
"finalized_at" timestamp with time zone,
"model_version" text DEFAULT 'fit-v1'::text NOT NULL,
"search_attempts" jsonb DEFAULT '[]'::jsonb NOT NULL,
"limitations" text);
CREATE TABLE __SCHEMA__."closed_archive" ("country" text NOT NULL,
"job_key" text NOT NULL,
"evidence_batch_id" text NOT NULL,
"quarter_end" date NOT NULL,
"archived_at" timestamp with time zone DEFAULT now() NOT NULL,
"evidence" text NOT NULL);
CREATE TABLE __SCHEMA__."execution_contracts" ("version" text NOT NULL,
"body" text NOT NULL,
"created_at" timestamp with time zone DEFAULT now() NOT NULL);
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_country_check" CHECK (country = ANY (ARRAY['KR'::text, 'CA'::text, 'TEST'::text]));
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_entry_kind_check" CHECK (entry_kind = ANY (ARRAY['list'::text, 'query'::text]));
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_lane_check" CHECK (lane = ANY (ARRAY['discovery'::text, 'audit'::text]));
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_pkey" PRIMARY KEY (source_id);
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_source_id_country_key" UNIQUE (source_id, country);
ALTER TABLE __SCHEMA__."search_sources" ADD CONSTRAINT "search_sources_weekday_check" CHECK (weekday >= 0 AND weekday <= 7);
ALTER TABLE __SCHEMA__."batches" ADD CONSTRAINT "batches_pkey" PRIMARY KEY (batch_id);
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_check" CHECK ((country = 'TEST'::text) = (mode = 'test'::text));
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_country_check" CHECK (country = ANY (ARRAY['KR'::text, 'CA'::text, 'TEST'::text]));
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_expected_sources_check" CHECK (expected_sources > 0);
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_mode_check" CHECK (mode = ANY (ARRAY['shadow'::text, 'test'::text, 'production'::text]));
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_pkey" PRIMARY KEY (run_id);
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_run_id_country_key" UNIQUE (run_id, country);
ALTER TABLE __SCHEMA__."search_runs" ADD CONSTRAINT "search_runs_weekday_check" CHECK (weekday >= 1 AND weekday <= 7);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_attempts_check" CHECK (attempts >= 0);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_check" CHECK ((state = 'leased'::text) = (lease_token IS NOT NULL AND lease_until IS NOT NULL));
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_check1" CHECK (state <> 'done'::text OR observed_count IS NOT NULL AND (next_cursor IS NOT NULL) <> (terminal_evidence IS NOT NULL));
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_observed_count_check" CHECK (observed_count >= 0);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_pkey" PRIMARY KEY (task_id);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_run_id_source_id_cursor_key" UNIQUE (run_id, source_id, cursor);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_state_check" CHECK (state = ANY (ARRAY['pending'::text, 'leased'::text, 'retry'::text, 'blocked'::text, 'done'::text]));
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_task_id_run_id_country_key" UNIQUE (task_id, run_id, country);
ALTER TABLE __SCHEMA__."discovery_manifest" ADD CONSTRAINT "discovery_manifest_check" CHECK (disposition = 'candidate'::text AND job_key IS NOT NULL AND length(TRIM(BOTH FROM job_key)) > 0 AND exclusion_reason IS NULL OR disposition = 'excluded'::text AND exclusion_reason IS NOT NULL AND length(TRIM(BOTH FROM exclusion_reason)) > 0);
ALTER TABLE __SCHEMA__."discovery_manifest" ADD CONSTRAINT "discovery_manifest_disposition_check" CHECK (disposition = ANY (ARRAY['candidate'::text, 'excluded'::text]));
ALTER TABLE __SCHEMA__."discovery_manifest" ADD CONSTRAINT "discovery_manifest_pkey" PRIMARY KEY (task_id, item_id);
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_attempts_check" CHECK (attempts >= 0);
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_check" CHECK ((state = 'leased'::text) = (lease_token IS NOT NULL AND lease_until IS NOT NULL));
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_check1" CHECK (state <> 'verified'::text OR evidence_batch_id IS NOT NULL AND verified_at IS NOT NULL);
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_country_check" CHECK (country = ANY (ARRAY['KR'::text, 'CA'::text, 'TEST'::text]));
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_pkey" PRIMARY KEY (country, job_key);
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_state_check" CHECK (state = ANY (ARRAY['pending'::text, 'leased'::text, 'retry'::text, 'blocked'::text, 'verified'::text]));
ALTER TABLE __SCHEMA__."omission_audit" ADD CONSTRAINT "omission_audit_classification_check" CHECK (classification = ANY (ARRAY['new_posting'::text, 'scope_expansion'::text, 'not_discovered'::text, 'discovered_not_verified'::text, 'excluded_incorrectly'::text, 'unknown'::text]));
ALTER TABLE __SCHEMA__."omission_audit" ADD CONSTRAINT "omission_audit_evidence_check" CHECK (length(TRIM(BOTH FROM evidence)) > 0);
ALTER TABLE __SCHEMA__."omission_audit" ADD CONSTRAINT "omission_audit_pkey" PRIMARY KEY (run_id, job_key);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_check" CHECK (state = 'pending'::text OR attempted_at IS NOT NULL AND length(TRIM(BOTH FROM COALESCE(evidence, ''::text))) > 0);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_check1" CHECK (linkedin_state = 'pending'::text OR linkedin_checked_at IS NOT NULL);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_check2" CHECK (linkedin_state <> 'visible'::text OR length(TRIM(BOTH FROM COALESCE(linkedin_display, ''::text))) > 0 AND length(TRIM(BOTH FROM COALESCE(linkedin_url, ''::text))) > 0);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_linkedin_state_check" CHECK (linkedin_state = ANY (ARRAY['pending'::text, 'visible'::text, 'private'::text, 'unavailable'::text]));
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_pkey" PRIMARY KEY (run_id, country, job_key);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_priority_check" CHECK (priority > 0);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_state_check" CHECK (state = ANY (ARRAY['pending'::text, 'attempted'::text, 'verified'::text, 'blocked'::text]));
ALTER TABLE __SCHEMA__."verification_receipts" ADD CONSTRAINT "verification_receipts_pkey" PRIMARY KEY (country, job_key, verified_at);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_application_status_check" CHECK (application_status = ANY (ARRAY['active'::text, 'unconfirmed'::text, 'closed'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check" CHECK (country = 'KR'::text AND qualification >= 0 AND qualification <= 25 AND career >= 0 AND career <= 20 AND brand_or_region >= 0 AND brand_or_region <= 10 AND conditions >= 0 AND conditions <= 10 OR country = 'CA'::text AND qualification >= 0 AND qualification <= 30 AND career >= 0 AND career <= 15 AND brand_or_region >= 0 AND brand_or_region <= 5 AND conditions >= 0 AND conditions <= 15);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check1" CHECK (assessed_at IS NULL OR scope_eligible IS NOT NULL AND entry_eligible IS NOT NULL AND eligibility IS NOT NULL AND grade IS NOT NULL AND application_status IS NOT NULL AND fit_score IS NOT NULL AND length(TRIM(BOTH FROM COALESCE(evidence_detail, ''::text))) > 0 AND length(TRIM(BOTH FROM COALESCE(requirements_detail, ''::text))) > 0);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check2" CHECK ((grade <> ALL (ARRAY['V1'::text, 'V2'::text, 'V3'::text])) OR evidence_date IS NOT NULL AND jsonb_array_length(evidence_urls) > 0 AND length(TRIM(BOTH FROM COALESCE(posting_url, ''::text))) > 0);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check3" CHECK (grade IS DISTINCT FROM 'V1'::text OR application_status = 'active'::text);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check4" CHECK ((grade <> ALL (ARRAY['V2'::text, 'V3'::text])) OR application_status = 'unconfirmed'::text);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_check5" CHECK (eligibility IS DISTINCT FROM 'ineligible'::text OR length(TRIM(BOTH FROM COALESCE(exclusion_reason, ''::text))) > 0);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_country_check" CHECK (country = ANY (ARRAY['KR'::text, 'CA'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_eligibility_check" CHECK (eligibility = ANY (ARRAY['meets'::text, 'uncertain'::text, 'challenge'::text, 'ineligible'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_evidence_urls_check" CHECK (jsonb_typeof(evidence_urls) = 'array'::text);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_grade_check" CHECK (grade = ANY (ARRAY['V1'::text, 'V2'::text, 'V3'::text, 'V4'::text, 'V5'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_kr_work_track_check" CHECK (kr_work_track = ANY (ARRAY['local'::text, 'remote'::text, 'unknown'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_pkey" PRIMARY KEY (run_id, country, job_key);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_remote_korea_status_check" CHECK (remote_korea_status = ANY (ARRAY['confirmed'::text, 'unconfirmed'::text, 'excluded'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_remote_scope_check" CHECK (remote_scope = ANY (ARRAY['Korea'::text, 'APAC'::text, 'Worldwide'::text]));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_remote_track_guard" CHECK (kr_work_track IS DISTINCT FROM 'remote'::text OR country = 'KR'::text AND remote_korea_status IS NOT NULL AND (remote_korea_status <> 'confirmed'::text OR remote_scope IS NOT NULL AND length(TRIM(BOTH FROM COALESCE(remote_evidence, ''::text))) > 0));
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_technical_check" CHECK (technical >= 0 AND technical <= 35);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_check" CHECK (country = 'KR'::text AND (section = ANY (ARRAY['KR_TOP'::text, 'KR_REMOTE'::text])) AND rank >= 1 AND rank <= 10 OR country = 'CA'::text AND (section = ANY (ARRAY['CA_BEST'::text, 'CA_ENTRY'::text])) AND rank >= 1 AND rank <= 3);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_fit_score_check" CHECK (fit_score >= 60 AND fit_score <= 100);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_grade_check" CHECK (grade = ANY (ARRAY['V1'::text, 'V2'::text, 'V3'::text]));
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_pkey" PRIMARY KEY (run_id, section, rank);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_recommendation_check" CHECK (recommendation = ANY (ARRAY['confirmed'::text, 'conditional'::text, 'challenge'::text]));
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_run_id_country_job_key_key" UNIQUE (run_id, country, job_key);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_section_check" CHECK (section = ANY (ARRAY['KR_TOP'::text, 'KR_REMOTE'::text, 'CA_BEST'::text, 'CA_ENTRY'::text]));
ALTER TABLE __SCHEMA__."ranking_runs" ADD CONSTRAINT "ranking_runs_mode_check" CHECK (mode = ANY (ARRAY['test'::text, 'preview'::text, 'weekly'::text]));
ALTER TABLE __SCHEMA__."ranking_runs" ADD CONSTRAINT "ranking_runs_pkey" PRIMARY KEY (run_id);
ALTER TABLE __SCHEMA__."ranking_runs" ADD CONSTRAINT "ranking_runs_search_attempts_check" CHECK (jsonb_typeof(search_attempts) = 'array'::text);
ALTER TABLE __SCHEMA__."closed_archive" ADD CONSTRAINT "closed_archive_country_check" CHECK (country = ANY (ARRAY['KR'::text, 'CA'::text]));
ALTER TABLE __SCHEMA__."closed_archive" ADD CONSTRAINT "closed_archive_evidence_check" CHECK (length(TRIM(BOTH FROM evidence)) > 0);
ALTER TABLE __SCHEMA__."closed_archive" ADD CONSTRAINT "closed_archive_pkey" PRIMARY KEY (country, job_key, evidence_batch_id);
ALTER TABLE __SCHEMA__."execution_contracts" ADD CONSTRAINT "execution_contracts_pkey" PRIMARY KEY (version);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_parent_id_fkey" FOREIGN KEY (parent_id) REFERENCES __SCHEMA__.search_queue(task_id);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_run_id_country_fkey" FOREIGN KEY (run_id, country) REFERENCES __SCHEMA__.search_runs(run_id, country);
ALTER TABLE __SCHEMA__."search_queue" ADD CONSTRAINT "search_queue_source_id_country_fkey" FOREIGN KEY (source_id, country) REFERENCES __SCHEMA__.search_sources(source_id, country);
ALTER TABLE __SCHEMA__."discovery_manifest" ADD CONSTRAINT "discovery_manifest_task_id_run_id_country_fkey" FOREIGN KEY (task_id, run_id, country) REFERENCES __SCHEMA__.search_queue(task_id, run_id, country);
ALTER TABLE __SCHEMA__."verification_queue" ADD CONSTRAINT "verification_queue_evidence_batch_id_fkey" FOREIGN KEY (evidence_batch_id) REFERENCES __SCHEMA__.batches(batch_id);
ALTER TABLE __SCHEMA__."omission_audit" ADD CONSTRAINT "omission_audit_audit_task_id_run_id_country_fkey" FOREIGN KEY (audit_task_id, run_id, country) REFERENCES __SCHEMA__.search_queue(task_id, run_id, country);
ALTER TABLE __SCHEMA__."omission_audit" ADD CONSTRAINT "omission_audit_prior_run_id_fkey" FOREIGN KEY (prior_run_id) REFERENCES __SCHEMA__.search_runs(run_id);
ALTER TABLE __SCHEMA__."priority_verification_queue" ADD CONSTRAINT "priority_verification_queue_run_id_country_job_key_fkey" FOREIGN KEY (run_id, country, job_key) REFERENCES __SCHEMA__.candidate_scores(run_id, country, job_key);
ALTER TABLE __SCHEMA__."verification_receipts" ADD CONSTRAINT "verification_receipts_evidence_batch_id_fkey" FOREIGN KEY (evidence_batch_id) REFERENCES __SCHEMA__.batches(batch_id);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_run_id_fkey" FOREIGN KEY (run_id) REFERENCES __SCHEMA__.ranking_runs(run_id);
ALTER TABLE __SCHEMA__."candidate_scores" ADD CONSTRAINT "candidate_scores_source_batch_id_fkey" FOREIGN KEY (source_batch_id) REFERENCES __SCHEMA__.batches(batch_id);
ALTER TABLE __SCHEMA__."ranking_results" ADD CONSTRAINT "ranking_results_run_id_country_job_key_fkey" FOREIGN KEY (run_id, country, job_key) REFERENCES __SCHEMA__.candidate_scores(run_id, country, job_key);
ALTER TABLE __SCHEMA__."closed_archive" ADD CONSTRAINT "closed_archive_evidence_batch_id_fkey" FOREIGN KEY (evidence_batch_id) REFERENCES __SCHEMA__.batches(batch_id);
CREATE VIEW __SCHEMA__."run_progress" WITH (security_invoker=true) AS  SELECT r.run_id,
    r.country,
    r.scope_date,
    r.weekday,
    r.mode,
    r.expected_sources,
    q.source_count,
    q.pages,
    q.done_pages,
    q.open_pages,
    q.audit_pages,
    m.candidates,
    m.excluded,
    m.verified,
    m.unresolved,
        CASE
            WHEN q.source_count = r.expected_sources AND q.pages > 0 AND q.open_pages = 0 AND q.audit_pages > 0 AND m.unresolved = 0 THEN 'complete'::text
            ELSE 'partial'::text
        END AS derived_status
   FROM __SCHEMA__.search_runs r
     CROSS JOIN LATERAL ( SELECT count(DISTINCT q_1.source_id) AS source_count,
            count(*) AS pages,
            count(*) FILTER (WHERE q_1.state = 'done'::text) AS done_pages,
            count(*) FILTER (WHERE q_1.state <> 'done'::text OR q_1.observed_count IS DISTINCT FROM (( SELECT count(*)::integer AS count
                   FROM __SCHEMA__.discovery_manifest d
                  WHERE d.task_id = q_1.task_id)) OR q_1.next_cursor IS NOT NULL AND NOT (EXISTS ( SELECT 1
                   FROM __SCHEMA__.search_queue n
                  WHERE n.parent_id = q_1.task_id AND n.cursor = q_1.next_cursor))) AS open_pages,
            count(*) FILTER (WHERE s.lane = 'audit'::text AND q_1.state = 'done'::text) AS audit_pages
           FROM __SCHEMA__.search_queue q_1
             JOIN __SCHEMA__.search_sources s USING (source_id)
          WHERE q_1.run_id = r.run_id) q
     CROSS JOIN LATERAL ( SELECT count(DISTINCT d.job_key) FILTER (WHERE d.disposition = 'candidate'::text) AS candidates,
            count(*) FILTER (WHERE d.disposition = 'excluded'::text) AS excluded,
            count(DISTINCT d.job_key) FILTER (WHERE d.disposition = 'candidate'::text AND v.verified) AS verified,
            count(DISTINCT d.job_key) FILTER (WHERE d.disposition = 'candidate'::text AND NOT v.verified) AS unresolved
           FROM __SCHEMA__.discovery_manifest d
             CROSS JOIN LATERAL ( SELECT (EXISTS ( SELECT 1
                           FROM __SCHEMA__.verification_receipts v_1
                          WHERE v_1.country = d.country AND v_1.job_key = d.job_key AND v_1.verified_at >= r.opened_at)) AS verified) v
          WHERE d.run_id = r.run_id) m;
CREATE VIEW __SCHEMA__."latest_candidate_observations" WITH (security_invoker=true) AS  SELECT DISTINCT ON (b.country, (c.value ->> 'job_key'::text)) b.country,
    c.value ->> 'job_key'::text AS job_key,
    b.batch_id,
    b.checked_at,
    c.value AS candidate
   FROM __SCHEMA__.batches b
     CROSS JOIN LATERAL jsonb_array_elements(b.payload -> 'candidates'::text) c(value)
  WHERE (b.country = ANY (ARRAY['KR'::text, 'CA'::text])) AND NULLIF(c.value ->> 'job_key'::text, ''::text) IS NOT NULL
  ORDER BY b.country, (c.value ->> 'job_key'::text), b.checked_at DESC, b.batch_id DESC;
CREATE VIEW __SCHEMA__."current_candidate_observations" WITH (security_invoker=true) AS  SELECT country,
    job_key,
    batch_id,
    checked_at,
    candidate
   FROM __SCHEMA__.latest_candidate_observations l
  WHERE NOT (EXISTS ( SELECT 1
           FROM __SCHEMA__.closed_archive a
          WHERE a.country = l.country AND a.job_key = l.job_key AND a.evidence_batch_id = l.batch_id));
CREATE VIEW __SCHEMA__."ranking_release_status" WITH (security_invoker=true) AS  SELECT r.run_id,
    r.mode,
    r.as_of,
    r.finalized_at,
    count(s.job_key) AS seeded,
    count(s.job_key) FILTER (WHERE s.assessed_at IS NOT NULL) AS assessed,
    count(s.job_key) FILTER (WHERE s.assessed_at IS NULL) AS unassessed,
    ( SELECT count(*) AS count
           FROM __SCHEMA__.ranking_results z
          WHERE z.run_id = r.run_id) AS ranked,
        CASE
            WHEN r.finalized_at IS NULL THEN 'unfinished'::text
            WHEN r.mode = 'weekly'::text AND count(s.job_key) > 0 AND count(s.job_key) FILTER (WHERE s.assessed_at IS NULL) = 0 THEN 'full_assessment'::text
            ELSE 'partial_or_test'::text
        END AS coverage_status
   FROM __SCHEMA__.ranking_runs r
     LEFT JOIN __SCHEMA__.candidate_scores s USING (run_id)
  GROUP BY r.run_id;
CREATE VIEW __SCHEMA__."ranking_eligible" WITH (security_invoker=true) AS  SELECT s.run_id,
    s.country,
    s.job_key,
    s.source_batch_id,
    s.company,
    s.title,
    s.location,
    s.posting_url,
    s.canonical_identity,
    s.assessed_at,
    s.scope_eligible,
    s.entry_eligible,
    s.eligibility,
    s.grade,
    s.application_status,
    s.known_deadline,
    s.evidence_date,
    s.evidence_urls,
    s.evidence_detail,
    s.requirements_detail,
    s.exclusion_reason,
    s.technical,
    s.qualification,
    s.career,
    s.brand_or_region,
    s.conditions,
    s.fit_score,
    s.kr_work_track,
    s.remote_scope,
    s.remote_korea_status,
    s.remote_evidence
   FROM __SCHEMA__.candidate_scores s
     JOIN __SCHEMA__.ranking_runs r USING (run_id)
  WHERE s.assessed_at IS NOT NULL AND s.scope_eligible AND (s.eligibility = ANY (ARRAY['meets'::text, 'uncertain'::text, 'challenge'::text])) AND (s.grade = ANY (ARRAY['V1'::text, 'V2'::text, 'V3'::text])) AND s.fit_score >= 60 AND s.technical >= 20 AND s.application_status <> 'closed'::text AND s.evidence_date >= (r.as_of - 14) AND s.evidence_date <= r.as_of AND (s.known_deadline IS NULL OR s.known_deadline >= (r.as_of::timestamp without time zone AT TIME ZONE 'Asia/Seoul'::text)) AND NOT (EXISTS ( SELECT 1
           FROM __SCHEMA__.batches b
             CROSS JOIN LATERAL jsonb_array_elements(b.payload -> 'candidates'::text) c(value)
          WHERE b.country = s.country AND (c.value ->> 'job_key'::text) = s.job_key AND (c.value ->> 'application_status'::text) = 'closed'::text AND b.checked_at > (( SELECT batches.checked_at
                   FROM __SCHEMA__.batches
                  WHERE batches.batch_id = s.source_batch_id)))) AND (s.country = 'CA'::text OR COALESCE(s.kr_work_track, 'local'::text) = 'local'::text OR s.kr_work_track = 'remote'::text AND s.remote_korea_status = 'confirmed'::text AND (s.remote_scope = ANY (ARRAY['Korea'::text, 'APAC'::text, 'Worldwide'::text])) AND length(TRIM(BOTH FROM COALESCE(s.remote_evidence, ''::text))) > 0);
CREATE OR REPLACE FUNCTION __SCHEMA__.start_search_run(p_run text, p_country text, p_date date, p_weekday smallint, p_mode text DEFAULT 'shadow'::text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare n int; r __SCHEMA__.search_runs%rowtype;
begin
 select count(*) into n from __SCHEMA__.search_sources where country=p_country and enabled and weekday in (0,p_weekday);
 if n=0 then raise exception 'No source inventory'; end if;
 insert into __SCHEMA__.search_runs(run_id,country,scope_date,weekday,mode,expected_sources) values(p_run,p_country,p_date,p_weekday,p_mode,n) on conflict(run_id) do nothing;
 select * into r from __SCHEMA__.search_runs where run_id=p_run for update;
 if (r.country,r.scope_date,r.weekday,r.mode) is distinct from (p_country,p_date,p_weekday,p_mode) then raise exception 'Run identity conflict'; end if;
 if not exists(select 1 from __SCHEMA__.search_queue where run_id=p_run) then
 insert into __SCHEMA__.search_queue(run_id,country,source_id,cursor) select p_run,p_country,source_id,entry_point from __SCHEMA__.search_sources where country=p_country and enabled and weekday in (0,p_weekday);
 end if;
 return r.expected_sources;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.fail_search(p_task bigint, p_token uuid, p_reason text)
 RETURNS boolean
 LANGUAGE sql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
 with x as(update __SCHEMA__.search_queue set state=case when attempts>=3 then 'blocked' else 'retry' end,retry_after=now()+case when attempts>=3 then interval '7 days' else interval '1 hour' end,error_detail=p_reason,lease_token=null,lease_until=null,updated_at=now() where task_id=p_task and state='leased' and lease_token=p_token and lease_until>now() and length(trim(p_reason))>0 returning 1) select exists(select 1 from x);
$function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.claim_search(p_country text, p_lane text, p_run text DEFAULT NULL::text)
 RETURNS SETOF __SCHEMA__.search_queue
 LANGUAGE sql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
 with picked as (select q.task_id from __SCHEMA__.search_queue q join __SCHEMA__.search_sources s using(source_id) where q.country=p_country and s.lane=p_lane and (p_run is null or q.run_id=p_run) and ((q.state in ('pending','retry','blocked') and q.retry_after<=now()) or (q.state='leased' and q.lease_until<=now())) and (p_lane<>'audit' or not exists(select 1 from __SCHEMA__.search_queue d join __SCHEMA__.search_sources ds using(source_id) where d.run_id=q.run_id and ds.lane='discovery' and ((d.attempts=0 and now()<(select opened_at+interval '6 hours' from __SCHEMA__.search_runs where run_id=q.run_id)) or (d.state='leased' and d.lease_until>now())))) order by q.attempts,q.task_id for update of q skip locked limit 1)
 update __SCHEMA__.search_queue q set state='leased',attempts=q.attempts+1,lease_token=gen_random_uuid(),lease_until=now()+interval '15 minutes',updated_at=now() from picked where q.task_id=picked.task_id returning q.*;
$function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.finish_verification(p_country text, p_key text, p_token uuid, p_batch text, p_reason text DEFAULT NULL::text)
 RETURNS boolean
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare ok boolean; n int;
begin
 select exists(select 1 from __SCHEMA__.batches b cross join lateral jsonb_array_elements(b.payload->'candidates') c where b.batch_id=p_batch and b.country=p_country and c->>'job_key'=p_key and c->>'verification_status'='verified' and c->>'application_status' in ('active','closed') and length(trim(coalesce(c->>'evidence','')))>0 and length(trim(coalesce(c->>'direct_url','')))>0 and b.checked_at>=(select updated_at from __SCHEMA__.verification_queue where country=p_country and job_key=p_key)) into ok;
 if not ok and nullif(trim(p_reason),'') is null then raise exception 'Fresh verified archive evidence or explicit failure reason required'; end if;
 update __SCHEMA__.verification_queue set state=case when ok then 'verified' when attempts>=3 then 'blocked' else 'retry' end, evidence_batch_id=case when ok then p_batch else null end,verified_at=case when ok then now() else null end,error_detail=case when ok then null else p_reason end,retry_after=now()+case when attempts>=3 then interval '7 days' else interval '1 hour' end,lease_token=null,lease_until=null,updated_at=now() where country=p_country and job_key=p_key and state='leased' and lease_token=p_token and lease_until>now();
 get diagnostics n=row_count; return n=1;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.record_verification_receipt()
 RETURNS trigger
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
begin if new.state='verified' then insert into __SCHEMA__.verification_receipts(country,job_key,verified_at,evidence_batch_id) values(new.country,new.job_key,new.verified_at,new.evidence_batch_id) on conflict do nothing; end if; return new; end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.register_run_source(p_run text, p_source text, p_label text, p_entry text, p_kind text, p_lane text DEFAULT 'discovery'::text)
 RETURNS boolean
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare r __SCHEMA__.search_runs%rowtype; s __SCHEMA__.search_sources%rowtype; n int;
begin
 select * into r from __SCHEMA__.search_runs where run_id=p_run for update;
 if not found then raise exception 'Unknown run'; end if;
 if p_lane not in ('discovery','audit') or nullif(trim(p_entry),'') is null then raise exception 'Invalid source'; end if;
 insert into __SCHEMA__.search_sources(source_id,country,weekday,lane,label,entry_point,entry_kind) values(p_source,r.country,r.weekday,p_lane,p_label,p_entry,p_kind) on conflict(source_id) do nothing;
 select * into s from __SCHEMA__.search_sources where source_id=p_source;
 if (s.country,s.lane,s.entry_point,s.entry_kind) is distinct from (r.country,p_lane,p_entry,p_kind) or not s.enabled then raise exception 'Source identity conflict or disabled source'; end if;
 if exists(select 1 from __SCHEMA__.search_queue where run_id=p_run and source_id=p_source) then return false; end if;
 insert into __SCHEMA__.search_queue(run_id,country,source_id,cursor) values(p_run,r.country,p_source,s.entry_point);
 update __SCHEMA__.search_runs set expected_sources=expected_sources+1 where run_id=p_run;
 return true;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.append_batch(p_country text, p_payload jsonb)
 RETURNS text
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare pref text; bid text; seq int;
begin
 if p_country not in ('KR','CA','REPORT','CLEANUP') or p_payload->>'schema_version' is distinct from '3' or jsonb_typeof(p_payload->'candidates') is distinct from 'array' or jsonb_typeof(p_payload->'pending_queue') is distinct from 'array' or jsonb_typeof(p_payload->'search_log') is distinct from 'array' or jsonb_typeof(p_payload->'statistics') is distinct from 'object' then raise exception 'Invalid archive envelope'; end if;
 perform pg_advisory_xact_lock(hashtext('__SCHEMA__.batches.'||p_country));
 pref:=p_country||'-'||to_char(now() at time zone 'Asia/Seoul','YYYYMMDD')||'-B';
 select coalesce(max(substring(batch_id from 'B([0-9]+)$')::int),0)+1 into seq from __SCHEMA__.batches where country=p_country and left(batch_id,length(pref))=pref;
 bid:=pref||lpad(seq::text,greatest(3,length(seq::text)),'0');
 insert into __SCHEMA__.batches(batch_id,country,checked_at,payload) values(bid,p_country,now(),p_payload);
 return bid;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.enqueue_ranking_priority(p_run text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare affected int;
begin
 if not exists(select 1 from __SCHEMA__.ranking_runs where run_id=p_run and finalized_at is null) then raise exception 'Unknown/finalized run'; end if;
 with pool as(select * from __SCHEMA__.ranking_eligible where run_id=p_run), ranked as(select *,row_number() over(partition by country,coalesce(kr_work_track,'local') order by fit_score desc,grade,job_key) pos from pool), ent as(select *,row_number() over(order by fit_score desc,grade,job_key) pos from pool where country='CA' and entry_eligible), picks as(select country,job_key,pos from ranked where (country='KR' and pos<=30) or (country='CA' and pos<=12) union all select country,job_key,pos from ent where pos<=12)
 insert into __SCHEMA__.priority_verification_queue(run_id,country,job_key,priority) select p_run,country,job_key,min(pos)::int from picks group by country,job_key on conflict(run_id,country,job_key) do update set priority=least(priority_verification_queue.priority,excluded.priority);
 get diagnostics affected=row_count; return affected;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.seed_ranking(p_run text, p_date date, p_mode text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare r __SCHEMA__.ranking_runs%rowtype; n int;
begin
 if p_mode not in ('preview','weekly') then raise exception 'Use isolated test fixtures for tests'; end if;
 insert into __SCHEMA__.ranking_runs(run_id,as_of,mode) values(p_run,p_date,p_mode) on conflict(run_id) do nothing;
 select * into r from __SCHEMA__.ranking_runs where run_id=p_run for update;
 if (r.as_of,r.mode) is distinct from (p_date,p_mode) or r.finalized_at is not null then raise exception 'Ranking identity conflict or finalized'; end if;
 with latest as(select distinct on(b.country,c->>'job_key') b.country,b.batch_id,c from __SCHEMA__.batches b cross join lateral jsonb_array_elements(b.payload->'candidates') c where b.country in ('KR','CA') and nullif(c->>'job_key','') is not null order by b.country,c->>'job_key',b.checked_at desc,b.batch_id desc)
 insert into __SCHEMA__.candidate_scores(run_id,country,job_key,source_batch_id,company,title,location,posting_url,canonical_identity)
 select p_run,country,c->>'job_key',batch_id,coalesce(c->>'company','Unknown'),coalesce(c->>'title','Unknown'),c->>'region',coalesce(c->>'direct_url',c->>'alternate_url'),c->>'job_key' from latest on conflict(run_id,country,job_key) do update set source_batch_id=excluded.source_batch_id,company=excluded.company,title=excluded.title,location=excluded.location,posting_url=excluded.posting_url,assessed_at=null,scope_eligible=null,entry_eligible=null,eligibility=null,grade=null,application_status=null,known_deadline=null,evidence_date=null,evidence_urls='[]'::jsonb,evidence_detail=null,requirements_detail=null,exclusion_reason=null,technical=null,qualification=null,career=null,brand_or_region=null,conditions=null,kr_work_track=null,remote_scope=null,remote_korea_status=null,remote_evidence=null where candidate_scores.source_batch_id<>excluded.source_batch_id;
 get diagnostics n=row_count;
 update __SCHEMA__.priority_verification_queue q set state='pending',attempted_at=null,evidence=null,linkedin_state='pending',linkedin_display=null,linkedin_url=null,linkedin_checked_at=null from __SCHEMA__.candidate_scores s where s.run_id=p_run and s.assessed_at is null and q.run_id=s.run_id and q.country=s.country and q.job_key=s.job_key;
 return n;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.finalize_ranking(p_run text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare r __SCHEMA__.ranking_runs%rowtype; n int;
begin
 select * into r from __SCHEMA__.ranking_runs where run_id=p_run for update;
 if not found then raise exception 'Unknown run'; end if;
 if r.finalized_at is not null then
   if r.mode='weekly' and exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and assessed_at is null) then raise exception 'LEGACY_PARTIAL: create new weekly run; existing historical results preserved'; end if;
   return (select count(*)::int from __SCHEMA__.ranking_results where run_id=p_run);
 end if;
 if r.mode='weekly' then
   if exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and country='KR' and kr_work_track is null) then raise exception 'WEEKLY_INCOMPLETE: classify KR local/remote/unknown track before finalize'; end if;
   if not exists(select 1 from jsonb_array_elements(r.search_attempts) a where a->>'scope'='KR_REMOTE' and nullif(trim(a->>'method'),'') is not null and nullif(trim(a->>'result'),'') is not null) then raise exception 'WEEKLY_INCOMPLETE: independent KR_REMOTE search results required'; end if;
   if exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and assessed_at is null) then raise exception 'WEEKLY_INCOMPLETE: assess all seeded candidates before finalize'; end if;
   if exists(select 1 from __SCHEMA__.latest_candidate_observations l left join __SCHEMA__.candidate_scores s on s.run_id=p_run and s.country=l.country and s.job_key=l.job_key where s.job_key is null or s.source_batch_id<>l.batch_id) then raise exception 'WEEKLY_STALE: refresh latest archive observations before finalize'; end if;
   perform __SCHEMA__.enqueue_ranking_priority(p_run);
   if exists(select 1 from __SCHEMA__.ranking_eligible e join __SCHEMA__.priority_verification_queue q using(run_id,country,job_key) where e.run_id=p_run and (q.state='pending' or q.linkedin_state='pending')) then raise exception 'WEEKLY_INCOMPLETE: priority verification/LinkedIn still pending'; end if;
 end if;
 if not exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and assessed_at is not null) then raise exception 'No assessed candidates'; end if;
 if exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and assessed_at is null) and nullif(trim(r.limitations),'') is null then raise exception 'Unassessed candidates require explicit coverage limitation'; end if;
 if exists(select 1 from __SCHEMA__.ranking_eligible e join __SCHEMA__.priority_verification_queue q using(run_id,country,job_key) where e.run_id=p_run and (q.state='pending' or q.linkedin_state='pending')) and nullif(trim(r.limitations),'') is null then raise exception 'Incomplete priority verification or LinkedIn attempt'; end if;
 if exists(select 1 from __SCHEMA__.ranking_eligible e where e.run_id=p_run) and not exists(select 1 from __SCHEMA__.ranking_eligible e join __SCHEMA__.priority_verification_queue q using(run_id,country,job_key) where e.run_id=p_run and q.state<>'pending' and q.linkedin_state<>'pending') then raise exception 'Eligible candidates exist but no priority verification and LinkedIn attempt completed'; end if;
 with pool as(select e.*,q.state q_state,q.linkedin_state,q.linkedin_display,q.linkedin_url,q.linkedin_checked_at,q.evidence q_evidence from __SCHEMA__.ranking_eligible e join __SCHEMA__.priority_verification_queue q using(run_id,country,job_key) where e.run_id=p_run and q.state<>'pending' and q.linkedin_state<>'pending' and (e.known_deadline is null or e.known_deadline>=greatest(r.as_of::timestamp at time zone 'Asia/Seoul',case when r.mode='test' then r.as_of::timestamp at time zone 'Asia/Seoul' else now() end))),
 dedup as(select distinct on(country,canonical_identity) * from pool order by country,canonical_identity,fit_score desc,grade,job_key),
 kr as(select d.*,'KR_TOP'::text section,row_number() over(order by fit_score desc,grade,job_key) rn from dedup d where country='KR' and coalesce(kr_work_track,'local')='local' order by fit_score desc,grade,job_key limit 10),
 kr_remote as(select d.*,'KR_REMOTE'::text section,row_number() over(order by fit_score desc,grade,job_key) rn from dedup d where country='KR' and kr_work_track='remote' order by fit_score desc,grade,job_key limit 10),
 ca_counts as(select count(*) total,count(*) filter(where entry_eligible) entries from dedup where country='CA'),
 ca_entry_order as(select job_key,row_number() over(order by fit_score desc,grade,job_key) pos from dedup where country='CA' and entry_eligible),
 ca_best as(select d.*,'CA_BEST'::text section,row_number() over(order by fit_score desc,grade,d.job_key) rn from dedup d cross join ca_counts c left join ca_entry_order eo on eo.job_key=d.job_key where d.country='CA' and (not d.entry_eligible or eo.pos<=c.entries-least(3,c.entries,greatest(0,c.total-3))) order by fit_score desc,grade,d.job_key limit 3),
 ca_entry as(select d.*,'CA_ENTRY'::text section,row_number() over(order by fit_score desc,grade,job_key) rn from dedup d where country='CA' and entry_eligible and not exists(select 1 from ca_best b where b.canonical_identity=d.canonical_identity) order by fit_score desc,grade,job_key limit 3),
 allp as(select * from kr union all select * from kr_remote union all select * from ca_best union all select * from ca_entry)
 insert into __SCHEMA__.ranking_results(run_id,country,job_key,section,rank,fit_score,grade,recommendation,snapshot)
 select p_run,country,job_key,section,rn::int,fit_score,grade,case when eligibility='challenge' or fit_score<70 then 'challenge' when grade='V1' and eligibility='meets' then 'confirmed' else 'conditional' end,to_jsonb(allp) from allp;
 get diagnostics n=row_count;
 if ((select count(*) from __SCHEMA__.ranking_results where run_id=p_run and section='KR_TOP')<10 or (r.mode='weekly' and (select count(*) from __SCHEMA__.ranking_results where run_id=p_run and section='KR_REMOTE')<10) or (select count(*) from __SCHEMA__.ranking_results where run_id=p_run and section='CA_BEST')<3 or (select count(*) from __SCHEMA__.ranking_results where run_id=p_run and section='CA_ENTRY')<3) and (jsonb_array_length(r.search_attempts)=0 or nullif(trim(r.limitations),'') is null) then raise exception 'Short TOP requires documented supplementary search and reason'; end if;
 update __SCHEMA__.ranking_runs set finalized_at=now() where run_id=p_run; return n;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.checkpoint_search(p_task bigint, p_token uuid, p_items jsonb, p_count integer, p_next text, p_terminal text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare t __SCHEMA__.search_queue%rowtype; n int; is_audit boolean;
begin
 select * into t from __SCHEMA__.search_queue where task_id=p_task for update;
 if not found or t.state<>'leased' or t.lease_token is distinct from p_token or t.lease_until<=now() then raise exception 'Invalid or expired lease'; end if;
 if jsonb_typeof(p_items) is distinct from 'array' or p_count is null or p_count<0 or jsonb_array_length(p_items)<>p_count then raise exception 'Manifest count mismatch'; end if;
 if (p_next is null)=(p_terminal is null) or nullif(trim(coalesce(p_next,p_terminal)),'') is null then raise exception 'Require next cursor OR terminal evidence'; end if;
 if p_next is not null and exists(select 1 from __SCHEMA__.search_queue where run_id=t.run_id and source_id=t.source_id and cursor=p_next) then raise exception 'Repeated cursor'; end if;
 if t.country in ('KR','CA') and exists(select 1 from jsonb_array_elements(p_items) x where x->>'disposition'='candidate' and not exists(select 1 from __SCHEMA__.batches b cross join lateral jsonb_array_elements(b.payload->'candidates') c where b.country=t.country and b.payload->>'work_task_id'=t.task_id::text and c->>'job_key'=x->>'job_key')) then raise exception 'Candidate archive for page missing; use commit_search_page'; end if;
 insert into __SCHEMA__.discovery_manifest(task_id,run_id,country,item_id,job_key,title,url,disposition,exclusion_reason)
 select t.task_id,t.run_id,t.country,x->>'item_id',x->>'job_key',x->>'title',x->>'url',x->>'disposition',x->>'exclusion_reason' from jsonb_array_elements(p_items) x;
 get diagnostics n=row_count;
 if n<>p_count then raise exception 'Manifest insert mismatch'; end if;
 insert into __SCHEMA__.verification_queue(country,job_key,url)
 select distinct on (job_key) country,job_key,url from __SCHEMA__.discovery_manifest where task_id=p_task and disposition='candidate' order by job_key,url nulls last
 on conflict(country,job_key) do update set url=coalesce(excluded.url,verification_queue.url),state=case when verification_queue.state='verified' and verification_queue.verified_at<(select opened_at from __SCHEMA__.search_runs where run_id=t.run_id) then 'pending' else verification_queue.state end,updated_at=case when verification_queue.state='leased' then verification_queue.updated_at else now() end;
 select lane='audit' into is_audit from __SCHEMA__.search_sources where source_id=t.source_id;
 if is_audit then
 insert into __SCHEMA__.omission_audit(run_id,country,job_key,audit_task_id,classification,evidence)
 select distinct on(m.job_key) m.run_id,m.country,m.job_key,p_task,'unknown','Audit-only discovery; absent from current discovery manifests. Historical publication and exact omission cause require evidence.' from __SCHEMA__.discovery_manifest m where m.task_id=p_task and m.disposition='candidate' and not exists(select 1 from __SCHEMA__.discovery_manifest d join __SCHEMA__.search_queue q on q.task_id=d.task_id join __SCHEMA__.search_sources s on s.source_id=q.source_id where d.run_id=t.run_id and d.job_key=m.job_key and s.lane='discovery') on conflict(run_id,job_key) do nothing;
 end if;
 if p_next is not null then insert into __SCHEMA__.search_queue(run_id,country,source_id,cursor,parent_id) values(t.run_id,t.country,t.source_id,p_next,t.task_id); end if;
 update __SCHEMA__.search_queue set state='done',observed_count=p_count,next_cursor=p_next,terminal_evidence=p_terminal,lease_token=null,lease_until=null,updated_at=now() where task_id=p_task;
 return n;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.commit_search_page(p_task bigint, p_token uuid, p_items jsonb, p_count integer, p_next text, p_terminal text, p_payload jsonb)
 RETURNS text
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare t __SCHEMA__.search_queue%rowtype; bid text; data jsonb; existing jsonb; n int;
begin
 select * into t from __SCHEMA__.search_queue where task_id=p_task for update;
 if not found or t.country not in ('KR','CA') then raise exception 'Unknown operating task'; end if;
 if jsonb_typeof(p_items) is distinct from 'array' or jsonb_typeof(p_payload->'candidates') is distinct from 'array' then raise exception 'Invalid page payload'; end if;
 if exists(select 1 from jsonb_array_elements(p_items) x where x->>'disposition'='candidate' and not exists(select 1 from jsonb_array_elements(p_payload->'candidates') c where c->>'job_key'=x->>'job_key')) or exists(select 1 from jsonb_array_elements(p_payload->'candidates') c where nullif(c->>'job_key','') is null or not exists(select 1 from jsonb_array_elements(p_items) x where x->>'disposition'='candidate' and x->>'job_key'=c->>'job_key')) then raise exception 'Manifest/archive candidate mismatch'; end if;
 data:=p_payload||jsonb_build_object('work_task_id',p_task,'work_run_id',t.run_id,'manifest_items',p_items,'next_cursor',p_next,'terminal_evidence',p_terminal);
 if t.state='done' then
 select b.batch_id,b.payload into bid,existing from __SCHEMA__.batches b where b.country=t.country and b.payload->>'work_task_id'=p_task::text order by b.checked_at desc limit 1;
 if bid is not null and existing=data then return bid; end if;
 raise exception 'Already completed with different archive';
 end if;
 if t.state<>'leased' or t.lease_token is distinct from p_token or t.lease_until<=now() then raise exception 'Invalid/expired lease'; end if;
 bid:=__SCHEMA__.append_batch(t.country,data);
 n:=__SCHEMA__.checkpoint_search(p_task,p_token,p_items,p_count,p_next,p_terminal);
 if n<>p_count then raise exception 'Checkpoint mismatch'; end if;
 return bid;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.claim_verification(p_country text)
 RETURNS SETOF __SCHEMA__.verification_queue
 LANGUAGE sql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
 with picked as(select v.country,v.job_key from __SCHEMA__.verification_queue v left join __SCHEMA__.latest_candidate_observations l on l.country=v.country and l.job_key=v.job_key
 left join lateral(select max(fit_score) score,min(known_deadline) deadline from __SCHEMA__.candidate_scores s join __SCHEMA__.ranking_runs r using(run_id) where s.country=v.country and s.job_key=v.job_key and r.mode='weekly' and r.as_of>=(now() at time zone 'Asia/Seoul')::date-14 and s.assessed_at is not null and s.eligibility<>'ineligible') r on true
 where v.country=p_country and ((v.state in ('pending','retry','blocked') and v.retry_after<=now()) or (v.state='leased' and v.lease_until<=now()))
 and not exists(select 1 from __SCHEMA__.closed_archive a where a.country=v.country and a.job_key=v.job_key and a.evidence_batch_id=l.batch_id)
 order by case when r.deadline between now() and now()+interval '3 days' then 0 when substring(coalesce(l.candidate->>'deadline','') from '^([0-9]{4}-[0-9]{2}-[0-9]{2})') between to_char(now() at time zone 'Asia/Seoul','YYYY-MM-DD') and to_char((now() at time zone 'Asia/Seoul')+interval '3 days','YYYY-MM-DD') then 0 when v.updated_at<now()-interval '7 days' then 1 when r.score>=80 then 2 when coalesce(l.candidate->>'title','')~*'(devops|site reliability|cloud|platform|infrastructure|incident management|인프라|클라우드|SRE)' then 3 else 4 end,v.attempts,v.updated_at,v.job_key for update of v skip locked limit 1)
 update __SCHEMA__.verification_queue v set state='leased',attempts=v.attempts+1,lease_token=gen_random_uuid(),lease_until=now()+interval '15 minutes',updated_at=now() from picked where v.country=picked.country and v.job_key=picked.job_key returning v.*;
$function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.requeue_due_verifications(p_country text)
 RETURNS integer
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare n int;
begin
 if p_country not in ('KR','CA') then raise exception 'Invalid country'; end if;
 update __SCHEMA__.verification_queue v set state='pending',attempts=0,retry_after=now(),updated_at=now() from __SCHEMA__.current_candidate_observations l where v.country=p_country and l.country=v.country and l.job_key=v.job_key and v.state='verified' and coalesce(l.candidate->>'application_status','unconfirmed')<>'closed' and (v.verified_at<now()-interval '7 days' or l.checked_at>v.verified_at);
 get diagnostics n=row_count; return n;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.archive_closed_candidate(p_country text, p_key text, p_batch text, p_quarter_end date, p_evidence text)
 RETURNS boolean
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare n int;
begin
 if p_country not in ('KR','CA') or p_quarter_end is null or p_quarter_end >=(now() at time zone 'Asia/Seoul')::date or (p_quarter_end+1)<>date_trunc('quarter',(p_quarter_end+1)::timestamp)::date or nullif(trim(p_evidence),'') is null then raise exception 'Invalid archive request'; end if;
 perform pg_advisory_xact_lock(hashtext('__SCHEMA__.batches.'||p_country));
 insert into __SCHEMA__.closed_archive(country,job_key,evidence_batch_id,quarter_end,evidence)
 select l.country,l.job_key,l.batch_id,p_quarter_end,p_evidence from __SCHEMA__.latest_candidate_observations l where l.country=p_country and l.job_key=p_key and l.batch_id=p_batch and l.candidate->>'application_status'='closed' and l.candidate->>'verification_status'='verified' and length(trim(coalesce(l.candidate->>'evidence','')))>0 and (l.checked_at at time zone 'Asia/Seoul')::date<=p_quarter_end and not exists(select 1 from __SCHEMA__.verification_queue v where v.country=l.country and v.job_key=l.job_key and v.state='leased') on conflict do nothing;
 get diagnostics n=row_count; return n=1;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.record_partial_search(p_task bigint, p_token uuid, p_items jsonb, p_reason text, p_payload jsonb)
 RETURNS text
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare t __SCHEMA__.search_queue%rowtype; bid text; data jsonb;
begin
 select * into t from __SCHEMA__.search_queue where task_id=p_task for update;
 if not found or t.country not in ('KR','CA') or t.state<>'leased' or t.lease_token is distinct from p_token or t.lease_until<=now() then raise exception 'Invalid/expired operating task'; end if;
 if nullif(trim(p_reason),'') is null or jsonb_typeof(p_items) is distinct from 'array' or jsonb_typeof(p_payload->'candidates') is distinct from 'array' then raise exception 'Invalid partial page'; end if;
 if exists(select 1 from jsonb_array_elements(p_items) x where x->>'disposition'='candidate' and not exists(select 1 from jsonb_array_elements(p_payload->'candidates') c where c->>'job_key'=x->>'job_key')) or exists(select 1 from jsonb_array_elements(p_payload->'candidates') c where nullif(c->>'job_key','') is null or not exists(select 1 from jsonb_array_elements(p_items) x where x->>'disposition'='candidate' and x->>'job_key'=c->>'job_key')) then raise exception 'Partial manifest/archive mismatch'; end if;
 data:=p_payload||jsonb_build_object('search_status','partial','partial_work_task_id',p_task,'work_run_id',t.run_id,'partial_manifest_items',p_items,'partial_reason',p_reason);
 bid:=__SCHEMA__.append_batch(t.country,data);
 insert into __SCHEMA__.verification_queue(country,job_key,url)
 select distinct on(c->>'job_key') t.country,c->>'job_key',coalesce(c->>'direct_url',c->>'alternate_url') from jsonb_array_elements(p_payload->'candidates') c order by c->>'job_key'
 on conflict(country,job_key) do update set url=coalesce(excluded.url,verification_queue.url),updated_at=case when verification_queue.state='leased' then verification_queue.updated_at else now() end;
 if not __SCHEMA__.fail_search(p_task,p_token,p_reason) then raise exception 'Partial retry transition failed'; end if;
 return bid;
end $function$
;
CREATE OR REPLACE FUNCTION __SCHEMA__.validate_report_manifest(p_run text, p_manifest jsonb)
 RETURNS boolean
 LANGUAGE plpgsql
 SET search_path TO 'pg_catalog', '__SCHEMA__'
AS $function$
declare expected jsonb; r __SCHEMA__.ranking_release_status%rowtype;
begin
 select * into r from __SCHEMA__.ranking_release_status where run_id=p_run;
 if not found or r.coverage_status<>'full_assessment' or r.as_of<>(now() at time zone 'Asia/Seoul')::date then raise exception 'Report ranking not current and fully assessed'; end if;
 if exists(select 1 from __SCHEMA__.latest_candidate_observations l left join __SCHEMA__.candidate_scores s on s.run_id=p_run and s.country=l.country and s.job_key=l.job_key where s.job_key is null or s.source_batch_id<>l.batch_id) then raise exception 'Ranking stale; refresh new run before send'; end if;
 if jsonb_typeof(p_manifest->'directions') is distinct from 'array' or jsonb_array_length(p_manifest->'directions')<>4 then raise exception 'Four directions required'; end if;
 if exists(select 1 from jsonb_array_elements_text(p_manifest->'directions') x where x !~ '^(📈|📉|➡️|❔)[[:space:]]+[^[:space:]]') then raise exception 'Direction emoji missing'; end if;
 select coalesce(jsonb_agg(jsonb_build_object('section',section,'rank',rank,'job_key',job_key,'fit_score',fit_score,'grade',grade,'recommendation',recommendation) order by section,rank),'[]'::jsonb) into expected from __SCHEMA__.ranking_results where run_id=p_run;
 if exists(select 1 from __SCHEMA__.candidate_scores where run_id=p_run and country='KR' and kr_work_track is not null) and p_manifest->'section_order' is distinct from '["1","2","6","6-A","7","3","3-A","3-B","4","5","5-A","8"]'::jsonb then raise exception 'Report section order or KR remote section missing'; end if;
 if p_manifest->'top_cards' is distinct from expected then raise exception 'TOP manifest differs from ranking_results'; end if;
 return true;
end $function$
;
CREATE TRIGGER verification_receipt AFTER UPDATE ON __SCHEMA__.verification_queue FOR EACH ROW EXECUTE FUNCTION __SCHEMA__.record_verification_receipt();
ALTER TABLE __SCHEMA__."search_sources" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."search_sources" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."batches" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."batches" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."search_runs" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."search_runs" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."search_queue" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."search_queue" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."discovery_manifest" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."discovery_manifest" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."verification_queue" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."verification_queue" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."omission_audit" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."omission_audit" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."priority_verification_queue" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."priority_verification_queue" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."verification_receipts" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."verification_receipts" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."candidate_scores" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."candidate_scores" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."ranking_results" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."ranking_results" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."ranking_runs" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."ranking_runs" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."closed_archive" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."closed_archive" TO CURRENT_USER USING (true) WITH CHECK (true);
ALTER TABLE __SCHEMA__."execution_contracts" ENABLE ROW LEVEL SECURITY; CREATE POLICY local_owner ON __SCHEMA__."execution_contracts" TO CURRENT_USER USING (true) WITH CHECK (true);
REVOKE ALL ON SCHEMA __SCHEMA__ FROM PUBLIC; REVOKE ALL ON ALL TABLES IN SCHEMA __SCHEMA__ FROM PUBLIC; REVOKE ALL ON ALL FUNCTIONS IN SCHEMA __SCHEMA__ FROM PUBLIC;