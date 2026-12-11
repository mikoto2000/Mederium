-- Only residents already present at the migration boundary receive provisional values.
INSERT INTO resident_memory_traits(agent_id,revision,origin,short_capacity,long_capacity,table_version)
SELECT id,1,'Provisional',12000,6000,'resident-memory-capacity-v1' FROM agents WHERE true
ON CONFLICT(agent_id) DO NOTHING;
