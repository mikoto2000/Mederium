ALTER TABLE model_contract_versions ADD COLUMN facts_json TEXT;
-- Reconstruct only where the archived revisions match the current records.
-- Stale legacy records remain unconfirmed; never infer their previous facts.
UPDATE model_contract_versions AS v SET facts_json=(
    SELECT json_object('url',json_extract(c.data,'$.url'),'authMode',json_extract(c.data,'$.authMode'),
        'modelId',json_extract(p.data,'$.modelId'),'billingClass',json_extract(p.data,'$.billingClass'),
        'contextLimit',json_extract(p.data,'$.contextLimit'),'maxOutput',json_extract(p.data,'$.maxOutput'))
    FROM model_profiles p JOIN connections c ON c.id=p.connection_id
    WHERE p.id=v.profile_id AND p.revision=v.profile_revision AND c.revision=v.connection_revision
);
