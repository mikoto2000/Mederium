-- No existing account, reservation, history or guard is rewritten.
CREATE TABLE money_policies (
 world_id TEXT PRIMARY KEY REFERENCES worlds(id),
 mode TEXT NOT NULL CHECK(mode IN ('Protected','Uncapped')),
 revision INTEGER NOT NULL CHECK(revision>0)
);
INSERT INTO money_policies SELECT world_id,'Protected',1 FROM budget_global_settings;
CREATE TABLE uncapped_consents (
 world_id TEXT NOT NULL REFERENCES worlds(id), profile_id TEXT NOT NULL REFERENCES model_profiles(id),
 policy_revision INTEGER NOT NULL, profile_revision INTEGER NOT NULL,
 connection_revision INTEGER NOT NULL, contract_revision INTEGER NOT NULL,
 confirmed_ms INTEGER NOT NULL,
 PRIMARY KEY(world_id,profile_id)
);
CREATE TABLE money_policy_receipts(command_id TEXT PRIMARY KEY,input_json TEXT NOT NULL);
CREATE TABLE fee_facts (
 execution_id TEXT NOT NULL REFERENCES executions(id), revision INTEGER NOT NULL,
 world_id TEXT NOT NULL, agent_id TEXT, profile_id TEXT NOT NULL, occurred_ms INTEGER NOT NULL,
 protection TEXT NOT NULL CHECK(protection IN ('Protected','Uncapped')),
 source TEXT NOT NULL CHECK(source IN ('APIReported','Calculated','Estimated','VerifiedNoCharge','Unknown')),
 amount_nano_usd INTEGER CHECK(amount_nano_usd>=0), reason TEXT NOT NULL,
 PRIMARY KEY(execution_id,revision),
 CHECK((source='Unknown' AND amount_nano_usd IS NULL) OR (source!='Unknown' AND amount_nano_usd IS NOT NULL))
);
CREATE TABLE money_policy_catchups (
 execution_id TEXT NOT NULL REFERENCES executions(id), account_id TEXT NOT NULL REFERENCES budget_accounts(id),
 period_sequence INTEGER NOT NULL, amount INTEGER NOT NULL CHECK(amount>=0),
 PRIMARY KEY(execution_id,account_id)
);
CREATE TABLE connection_method_evidence (
 profile_id TEXT PRIMARY KEY REFERENCES model_profiles(id), execution_id TEXT NOT NULL REFERENCES executions(id),
 profile_revision INTEGER NOT NULL, connection_revision INTEGER NOT NULL, contract_revision INTEGER NOT NULL,
 requests INTEGER NOT NULL CHECK(requests IN (0,1)), tokens INTEGER NOT NULL CHECK(tokens IN (0,1)),
 reason TEXT NOT NULL
);
-- Preserve historical fee evidence without repricing it with today's tariff.
INSERT INTO fee_facts
SELECT b.execution_id,COALESCE(m.revision,1),json_extract(b.snapshot_json,'$.world_id'),
 json_extract(b.snapshot_json,'$.owner.agentId'),b.profile_id,json_extract(b.snapshot_json,'$.validated_at_ms'),
 'Protected',CASE WHEN m.target IS NULL THEN 'Unknown'
 WHEN json_extract(b.snapshot_json,'$.spec.pricing.kind')='VerifiedNoCharge' THEN 'VerifiedNoCharge' ELSE 'Calculated' END,
 m.target,'LegacyFrozenEvidence'
FROM native_execution_bindings b
LEFT JOIN execution_money_entries m ON m.execution_id=b.execution_id AND m.revision=(SELECT max(x.revision) FROM execution_money_entries x WHERE x.execution_id=b.execution_id);
