-- Update stored settings once. Neither memory nor ledger data is rewritten.
UPDATE worlds SET data=json_set(json_remove(data,'$.memoryTurns','$.compressionPercent'),
    '$.shortMemoryCapacity',12000,'$.longMemoryCapacity',6000);
UPDATE management_targets SET
    preview=json_set(json_remove(preview,'$.value.memoryTurns','$.value.compressionPercent'),
        '$.value.shortMemoryCapacity',12000,'$.value.longMemoryCapacity',6000),
    applied_payload=json_set(json_remove(applied_payload,'$.value.memoryTurns','$.value.compressionPercent'),
        '$.value.shortMemoryCapacity',12000,'$.value.longMemoryCapacity',6000)
WHERE target LIKE 'world:%';
UPDATE pending_commands SET payload=json_set(
    json_remove(payload,'$.value.memoryTurns','$.value.compressionPercent'),
    '$.value.shortMemoryCapacity',12000,'$.value.longMemoryCapacity',6000)
WHERE target LIKE 'world:%';
