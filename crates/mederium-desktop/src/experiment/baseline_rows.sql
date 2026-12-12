WITH RECURSIVE
sources(id,kind,body,ordinal,event_id,turn_number,whole_hash) AS (
    SELECT e.id,e.kind,e.payload,e.sequence,e.id,t.number,NULL
    FROM simulation_events e JOIN simulation_turns t ON t.id=e.turn_id
    WHERE ?1 IS NULL AND e.visibility='Place' AND t.outcome IN ('spoken','silent') AND t.number>?2 AND t.number<=?3
    UNION ALL
    SELECT id,kind,text,ordinal,event_id,turn_number,content_hash FROM memory_sources
    WHERE job_id=?1 AND kind IN ('PreviousSummary','Experience')
    UNION ALL
    SELECT c.job_id||':after','AfterSummary',coalesce(s.text,''),2147483647,NULL,c.through_turn,s.content_hash
    FROM experiment_committed_memory c LEFT JOIN memory_sources s ON s.id=c.source_id WHERE c.job_id=?1
),
sizes AS MATERIALIZED (
    SELECT id,ordinal,
        CASE WHEN length(CAST(body AS BLOB))<=65536 THEN 0 WHEN instr(body,char(0)) OR instr(lower(body),'sk-') OR instr(lower(body),'bearer ')
           OR instr(lower(body),'api_key') OR instr(lower(body),'apikey') OR instr(lower(body),'access_token')
           OR instr(lower(body),'authorization:') THEN 1 ELSE 0 END excluded,
        CASE WHEN length(CAST(body AS BLOB))<=65536 THEN 1 ELSE max(1,(length(body)+8191)/8192) END parts
    FROM sources
),
offsets AS (
    SELECT *, coalesce(sum(CASE WHEN excluded THEN 1 ELSE parts END)
        OVER (ORDER BY ordinal,id ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING),0) start,
        sum(CASE WHEN excluded THEN 1 ELSE parts END) OVER () total FROM sizes
),
positions(n) AS (SELECT ?4+1 UNION ALL SELECT n+1 FROM positions WHERE n<?4+?5)
SELECT n,s.id,s.kind,s.ordinal,s.event_id,s.turn_number,s.whole_hash,
    CASE WHEN o.excluded THEN NULL WHEN o.parts=1 THEN s.body ELSE substr(s.body,(n-o.start-1)*8192+1,8192) END piece,
    n-o.start part,CASE WHEN o.excluded THEN 1 ELSE o.parts END parts,o.total
FROM positions JOIN offsets o ON n>o.start AND n<=o.start+CASE WHEN o.excluded THEN 1 ELSE o.parts END
JOIN sources s ON s.id=o.id ORDER BY n
