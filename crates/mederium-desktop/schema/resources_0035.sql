DROP VIEW resource_world_account_state;
DROP VIEW resource_energy_account_state;

-- Confirmed balances and account receipts remain authoritative. Pending
-- dispatches keep their original execution IDs and communication facts.
UPDATE world_token_periods SET held=0 WHERE held<>0;
UPDATE resident_energy SET held=0 WHERE held<>0;
DROP TABLE resource_world_holds;
DROP TABLE resource_energy_holds;

CREATE VIEW resource_world_account_state AS
SELECT e.id AS execution_id,e.world_id,e.period_id,0 AS held,
       COALESCE((SELECT a.target FROM resource_account_versions a
                 WHERE a.execution_id=e.id AND a.account='World'
                 ORDER BY a.usage_revision DESC LIMIT 1),0) AS accounted,
       1+(SELECT count(*) FROM resource_account_versions a
          WHERE a.execution_id=e.id AND a.account='World')
        +EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AS revision
FROM resource_executions e
JOIN resource_required_accounts r ON r.execution_id=e.id AND r.account='World'
WHERE e.scope='World';

CREATE VIEW resource_energy_account_state AS
SELECT e.id AS execution_id,e.agent_id,0 AS held,
       COALESCE((SELECT a.target FROM resource_account_versions a
                 WHERE a.execution_id=e.id AND a.account='Energy'
                 ORDER BY a.usage_revision DESC LIMIT 1),0) AS accounted,
       1+(SELECT count(*) FROM resource_account_versions a
          WHERE a.execution_id=e.id AND a.account='Energy')
        +EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id) AS revision
FROM resource_executions e
JOIN resource_required_accounts r ON r.execution_id=e.id AND r.account='Energy'
WHERE e.scope='World';
