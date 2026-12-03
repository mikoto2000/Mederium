CREATE VIEW resource_world_account_state AS
SELECT execution_id,world_id,period_id,held,accounted,revision
FROM resource_world_holds
UNION ALL
SELECT e.id,e.world_id,e.period_id,0,
       COALESCE((SELECT a.target FROM resource_account_versions a
                 WHERE a.execution_id=e.id AND a.account='World'
                 ORDER BY a.usage_revision DESC LIMIT 1),0),
       1+(SELECT count(*) FROM resource_account_versions a
          WHERE a.execution_id=e.id AND a.account='World')
        +EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
FROM resource_executions e
WHERE e.scope='World' AND e.reservation_total IS NULL
  AND NOT EXISTS(SELECT 1 FROM resource_world_holds h WHERE h.execution_id=e.id);

CREATE VIEW resource_energy_account_state AS
SELECT execution_id,agent_id,held,accounted,revision
FROM resource_energy_holds
UNION ALL
SELECT e.id,e.agent_id,0,
       COALESCE((SELECT a.target FROM resource_account_versions a
                 WHERE a.execution_id=e.id AND a.account='Energy'
                 ORDER BY a.usage_revision DESC LIMIT 1),0),
       1+(SELECT count(*) FROM resource_account_versions a
          WHERE a.execution_id=e.id AND a.account='Energy')
        +EXISTS(SELECT 1 FROM resource_unsent_receipts n WHERE n.execution_id=e.id)
FROM resource_executions e
JOIN resource_required_accounts r ON r.execution_id=e.id AND r.account='Energy'
WHERE e.scope='World' AND e.reservation_total IS NULL
  AND NOT EXISTS(SELECT 1 FROM resource_energy_holds h WHERE h.execution_id=e.id);
