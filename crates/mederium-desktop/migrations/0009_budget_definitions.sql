CREATE UNIQUE INDEX budget_agent_world_identity ON agents(id,world_id);
CREATE TABLE budget_account_definitions (
    account_id TEXT PRIMARY KEY REFERENCES budget_accounts(id),
    scope TEXT NOT NULL CHECK(scope IN ('activity','app_daily','app_monthly','world_daily','world_monthly')),
    unit TEXT NOT NULL CHECK(unit IN ('money','tokens','requests')),
    refill TEXT NOT NULL CHECK(refill IN ('manual','daily','monthly')),
    owner_kind TEXT NOT NULL CHECK(owner_kind IN ('agent','connection_test','app','world')),
    timezone TEXT NOT NULL CHECK(length(timezone) BETWEEN 1 AND 128),
    world_id TEXT REFERENCES worlds(id),
    agent_id TEXT REFERENCES agents(id),
    revision INTEGER NOT NULL CHECK(revision>0),
    active INTEGER NOT NULL CHECK(active IN (0,1)),
    FOREIGN KEY(agent_id,world_id) REFERENCES agents(id,world_id),
    CHECK((scope='activity' AND owner_kind='agent' AND world_id IS NOT NULL AND agent_id IS NOT NULL)
       OR (scope='activity' AND owner_kind='connection_test' AND world_id IS NOT NULL AND agent_id IS NULL)
       OR (scope IN ('app_daily','app_monthly') AND owner_kind='app' AND world_id IS NULL AND agent_id IS NULL)
       OR (scope IN ('world_daily','world_monthly') AND owner_kind='world' AND world_id IS NOT NULL AND agent_id IS NULL)),
    CHECK(scope='activity' OR (unit='money' AND
       ((scope IN ('app_daily','world_daily') AND refill='daily') OR
        (scope IN ('app_monthly','world_monthly') AND refill='monthly'))))
) STRICT;
CREATE UNIQUE INDEX active_budget_scope_owner ON budget_account_definitions(scope,owner_kind,COALESCE(agent_id,world_id,'app')) WHERE active=1;
CREATE TRIGGER budget_definition_identity_immutable BEFORE UPDATE OF account_id,scope,unit,refill,owner_kind,world_id,agent_id ON budget_account_definitions
WHEN NEW.account_id!=OLD.account_id OR NEW.scope!=OLD.scope OR NEW.unit!=OLD.unit OR NEW.refill!=OLD.refill
     OR NEW.owner_kind!=OLD.owner_kind OR NEW.world_id IS NOT OLD.world_id OR NEW.agent_id IS NOT OLD.agent_id BEGIN
    SELECT RAISE(ABORT,'BudgetIdentityImmutable');
END;
