-- Placement is the participation intent. Existing placed residents that were
-- still awaiting a separate invitation become participating without starting
-- observation or any execution. Placement, IDs, memory and history stay intact.
UPDATE memberships
SET present=1,
    revision=1+max(revision,COALESCE((SELECT accepted_revision FROM management_targets
        WHERE target='membership:'||memberships.agent_id),0))
WHERE present=0
  AND EXISTS(SELECT 1 FROM resident_placements l WHERE l.agent_id=memberships.agent_id)
  AND NOT EXISTS(SELECT 1 FROM resident_retirements r WHERE r.agent_id=memberships.agent_id)
  AND NOT EXISTS(SELECT 1 FROM resident_deletions d WHERE d.agent_id=memberships.agent_id)
  AND NOT EXISTS(SELECT 1 FROM pending_commands p
      WHERE p.target='membership:'||memberships.agent_id AND p.status='Accepted');

UPDATE management_targets
SET accepted_revision=(SELECT m.revision FROM memberships m WHERE 'membership:'||m.agent_id=target),
    applied_revision=(SELECT m.revision FROM memberships m WHERE 'membership:'||m.agent_id=target),
    preview=json_object('kind','Member','value',json_object('agentId',substr(target,12),
        'present',json('true'),'revision',(SELECT m.revision FROM memberships m WHERE 'membership:'||m.agent_id=target))),
    applied_payload=json_object('kind','Member','value',json_object('agentId',substr(target,12),
        'present',json('true'),'revision',(SELECT m.revision FROM memberships m WHERE 'membership:'||m.agent_id=target)))
WHERE target LIKE 'membership:%'
  AND json_extract(preview,'$.value.present')=0
  AND EXISTS(SELECT 1 FROM memberships m WHERE 'membership:'||m.agent_id=target AND m.present=1);
