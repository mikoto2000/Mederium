-- Bindings: 1 world, 2 next UTC ms, 3 exclusive end, 4 connection,
-- 5 model, 6 kind, 7 live world, 8 previous category, 9 previous ID, 10 batch size.
-- Limit each indexed source before merging the acceptance keys. Apply the
-- attribution filter after batching so even a sparse filter advances the scan.
WITH generation_batch AS (
 SELECT e.id, e.created_ms AS accepted_ms, 'Generation' AS category,
        CASE e.purpose
          WHEN 'Decision' THEN 'Observation' WHEN 'Utterance' THEN 'Observation'
          WHEN 'Summary' THEN 'Observation' WHEN 'Stamina' THEN 'Evaluation'
          WHEN 'MemoryTraits' THEN 'Evaluation' WHEN 'ConnectionTest' THEN 'Evaluation'
          ELSE 'Other'
        END AS kind, e.purpose,
        p.id AS place_id, json_extract(p.data,'$.name') AS place_name,
        CASE WHEN p.id IS NOT NULL THEN 'Place' ELSE 'Unknown' END AS place_scope,
        json_extract(e.identity,'$.connectionId') AS connection_id,
        json_extract(e.identity,'$.connectionName') AS connection_name,
        json_extract(e.identity,'$.profileId') AS profile_id,
        json_extract(e.identity,'$.modelId') AS model_id,
        json_extract(e.identity,'$.modelName') AS model_name,
        CASE WHEN n.execution_id IS NOT NULL THEN 'Unsent'
             WHEN c.status='Response' THEN 'Response'
             WHEN c.status='Interrupted' THEN 'Interrupted'
             WHEN d.execution_id IS NULL THEN 'Reserved'
             WHEN h.execution_id IS NOT NULL THEN 'Headers'
             ELSE 'Unknown' END AS transmission,
        COALESCE(ur.total, u.total) AS total, COALESCE(ur.evidence, u.evidence) AS evidence,
        CASE WHEN v.source='ProviderStatement' THEN 'Statement'
             WHEN v.source='VerifiedAdapterRecount' THEN 'Estimated'
             ELSE NULL END AS total_source,
        e.scope='World' AND e.reservation_total IS NULL AND u.execution_id IS NOT NULL AND ur.revision IS NULL AS postpaid,
        CASE WHEN n.execution_id IS NOT NULL OR d.execution_id IS NULL THEN 'NotApplicable'
             WHEN COALESCE(ur.total,u.total) IS NULL THEN 'Unresolved'
             WHEN EXISTS(SELECT 1 FROM resource_required_accounts a WHERE a.execution_id=e.id
                         AND CASE WHEN ur.revision IS NULL THEN
                             NOT EXISTS(SELECT 1 FROM resource_account_receipts r
                                        WHERE r.execution_id=e.id AND r.account=a.account)
                           ELSE NOT EXISTS(SELECT 1 FROM resource_account_adjustments r
                                        WHERE r.execution_id=e.id AND r.account=a.account
                                          AND r.usage_revision=ur.revision)
                           END) THEN 'Pending'
             ELSE 'Settled' END AS settlement
 FROM resource_executions e
 LEFT JOIN simulation_turns t ON t.id=e.turn_id AND ?7 AND json_valid(t.snapshot)
     AND json_extract(t.snapshot,'$.worldId')=e.world_id
 LEFT JOIN places p ON p.world_id=e.world_id AND p.id=json_extract(t.snapshot,'$.placeId')
 LEFT JOIN resource_dispatch_claims d ON d.execution_id=e.id
 LEFT JOIN resource_unsent_receipts n ON n.execution_id=e.id
 LEFT JOIN resource_header_facts h ON h.execution_id=e.id
 LEFT JOIN resource_communication_facts c ON c.execution_id=e.id
 LEFT JOIN resource_usage_facts u ON u.execution_id=e.id
 LEFT JOIN resource_usage_revisions ur ON ur.execution_id=e.id AND ur.revision=(
     SELECT max(v.revision) FROM resource_usage_revisions v WHERE v.execution_id=e.id
 )
 LEFT JOIN resource_usage_reviews v ON v.id=ur.review_id
 WHERE e.world_id=?1 AND e.created_ms>=?2 AND e.created_ms<?3
   AND (?6 IS NULL OR ?6 IN ('Observation','Evaluation','Other'))
   AND (e.created_ms,'Generation',e.id)>(?2,?8,?9)
 ORDER BY e.created_ms, e.id LIMIT ?10
), companion_batch AS (
 SELECT e.id, e.used_ms, 'Companion', 'Companion', e.purpose,
        e.place_id, json_extract(p.data,'$.name'),
        CASE WHEN e.place_id IS NULL THEN 'World' ELSE 'Place' END,
        e.connection_id, e.connection_name, e.profile_id, e.model, NULL,
        CASE e.communication WHEN 'NotDispatched' THEN 'Unsent'
             WHEN 'Response' THEN 'Response' WHEN 'Interrupted' THEN 'Interrupted'
             ELSE 'Unknown' END,
        e.known, NULL,
        CASE WHEN e.usage_revision>0 AND EXISTS(
                  SELECT 1 FROM companion_usage_corrections cc
                  WHERE cc.execution_id=e.id AND cc.previous_revision=e.usage_revision-1
                    AND cc.total=e.known AND cc.source='ProviderStatement')
             THEN 'Statement' ELSE 'Unrecorded' END,
        0, CASE e.settlement WHEN 'Settled' THEN 'Settled'
                ELSE CASE WHEN e.known IS NULL THEN 'Unresolved' ELSE 'Pending' END END
 FROM companion_executions e
 LEFT JOIN places p ON p.id=e.place_id AND p.world_id=e.world_id
 WHERE ?7 AND e.world_id=?1 AND e.used_ms>=?2 AND e.used_ms<?3
   AND (?6 IS NULL OR ?6='Companion')
   AND (e.used_ms,'Companion',e.id)>(?2,?8,?9)
 ORDER BY e.used_ms, e.id LIMIT ?10
), count_batch AS (
 SELECT m.id, m.created_utc_ms, 'InputCount', 'Metadata', 'InputCount',
        NULL, NULL, 'Unknown',
        json_extract(m.identity,'$.connectionId'), json_extract(m.identity,'$.connectionName'),
        json_extract(m.identity,'$.profileId'), json_extract(m.identity,'$.modelId'),
        json_extract(m.identity,'$.modelName'),
        CASE WHEN c.status='NotDispatched' THEN 'Unsent' WHEN d.count_id IS NULL THEN 'Reserved'
             WHEN c.status='Complete' THEN 'Response'
             WHEN h.count_id IS NOT NULL THEN 'Headers' ELSE 'Unknown' END,
        NULL, NULL, NULL, 0, 'NotApplicable'
 FROM resource_metadata_counts m JOIN resource_metadata_context x ON x.count_id=m.id
 LEFT JOIN resource_metadata_claims d ON d.count_id=m.id
 LEFT JOIN resource_metadata_headers h ON h.count_id=m.id
 LEFT JOIN resource_metadata_completions c ON c.count_id=m.id
 WHERE x.world_id=?1 AND m.created_utc_ms>=?2 AND m.created_utc_ms<?3
   AND (?6 IS NULL OR ?6='Metadata')
   AND (m.created_utc_ms,'InputCount',m.id)>(?2,?8,?9)
 ORDER BY m.created_utc_ms, m.id LIMIT ?10
), list_batch AS (
 SELECT m.id, m.created_ms, 'ModelList', 'Metadata', 'ModelList',
        NULL, NULL, 'Unknown', m.connection_id, m.connection_name, NULL, NULL, NULL,
        CASE WHEN o.status='Unsent' THEN 'Unsent'
             WHEN o.status='Completed' THEN 'Response'
             WHEN o.http_status IS NOT NULL THEN 'Headers' ELSE 'Unknown' END,
        NULL, NULL, NULL, 0, 'NotApplicable'
 FROM resource_model_list_claims m
 LEFT JOIN resource_model_list_outcomes o ON o.request_id=m.id
 WHERE m.world_id=?1 AND m.created_ms>=?2 AND m.created_ms<?3
   AND (?6 IS NULL OR ?6='Metadata')
   AND (m.created_ms,'ModelList',m.id)>(?2,?8,?9)
 ORDER BY m.created_ms, m.id LIMIT ?10
), facts AS (
 SELECT * FROM generation_batch
 UNION ALL SELECT * FROM companion_batch
 UNION ALL SELECT * FROM count_batch
 UNION ALL SELECT * FROM list_batch
)
SELECT *, ((?4 IS NULL OR connection_id IS ?4)
       AND (?5 IS NULL OR model_id IS ?5)
       AND (?6 IS NULL OR kind=?6)) AS matches_filter
 FROM facts ORDER BY accepted_ms, category, id LIMIT ?10
