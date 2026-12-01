-- Only the registered body is immutable. Names, icons and model bindings remain editable.
CREATE TRIGGER immutable_world_markdown_update BEFORE UPDATE OF data ON worlds
WHEN json_extract(OLD.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown')
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_agent_markdown_update BEFORE UPDATE OF data ON agents
WHEN json_extract(OLD.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown')
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_world_markdown_insert BEFORE INSERT ON worlds
WHEN EXISTS(SELECT 1 FROM worlds w WHERE w.id=NEW.id AND json_extract(w.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown'))
  OR EXISTS(SELECT 1 FROM management_targets t WHERE t.target='world:'||NEW.id
    AND json_extract(t.preview,'$.value.markdown') IS NOT json_extract(NEW.data,'$.markdown')
    AND EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted'))
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;

CREATE TRIGGER immutable_agent_markdown_insert BEFORE INSERT ON agents
WHEN EXISTS(SELECT 1 FROM agents a WHERE a.id=NEW.id AND json_extract(a.data,'$.markdown') IS NOT json_extract(NEW.data,'$.markdown'))
  OR EXISTS(SELECT 1 FROM management_targets t WHERE t.target='agent:'||NEW.id
    AND json_extract(t.preview,'$.value.markdown') IS NOT json_extract(NEW.data,'$.markdown')
    AND EXISTS(SELECT 1 FROM pending_commands p WHERE p.target=t.target AND p.status='Accepted'))
BEGIN SELECT RAISE(ABORT,'DefinitionImmutable'); END;
