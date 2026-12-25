-- Evidence of a model contract confirmed after a companion reservation overrun.
ALTER TABLE companion_executions ADD COLUMN recovery_profile_id TEXT REFERENCES model_profiles(id);
ALTER TABLE companion_executions ADD COLUMN recovery_contract_revision INTEGER CHECK(recovery_contract_revision>0);
