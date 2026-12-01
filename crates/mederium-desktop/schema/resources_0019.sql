CREATE TABLE resource_transport_failures (
 execution_id TEXT PRIMARY KEY REFERENCES resource_dispatch_claims(execution_id),
 evidence TEXT NOT NULL CHECK(evidence IN ('NotDispatched','Unknown','ResponseHeaders')),
 reason TEXT NOT NULL,
 http_status INTEGER CHECK(http_status BETWEEN 100 AND 599),
 CHECK((evidence='ResponseHeaders')=(http_status IS NOT NULL))
) STRICT;
CREATE TRIGGER resource_transport_failure_immutable_update BEFORE UPDATE ON resource_transport_failures
BEGIN SELECT RAISE(ABORT,'ResourceTransportFactImmutable'); END;
CREATE TRIGGER resource_transport_failure_immutable_delete BEFORE DELETE ON resource_transport_failures
BEGIN SELECT RAISE(ABORT,'ResourceTransportFactImmutable'); END;
CREATE TRIGGER resource_transport_unsent_consistent BEFORE INSERT ON resource_transport_failures
WHEN NEW.evidence='NotDispatched' AND (EXISTS(SELECT 1 FROM resource_header_facts WHERE execution_id=NEW.execution_id) OR EXISTS(SELECT 1 FROM resource_communication_facts WHERE execution_id=NEW.execution_id) OR EXISTS(SELECT 1 FROM resource_usage_versions WHERE execution_id=NEW.execution_id) OR EXISTS(SELECT 1 FROM resource_account_versions WHERE execution_id=NEW.execution_id))
BEGIN SELECT RAISE(ABORT,'ResourceTransportContradiction'); END;
CREATE TRIGGER resource_header_refuse_unsent BEFORE INSERT ON resource_header_facts
WHEN EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=NEW.execution_id)
BEGIN SELECT RAISE(ABORT,'ResourceTransportContradiction'); END;
CREATE TRIGGER resource_communication_refuse_unsent BEFORE INSERT ON resource_communication_facts
WHEN EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=NEW.execution_id)
BEGIN SELECT RAISE(ABORT,'ResourceTransportContradiction'); END;
CREATE TRIGGER resource_usage_refuse_unsent BEFORE INSERT ON resource_usage_facts
WHEN EXISTS(SELECT 1 FROM resource_unsent_receipts WHERE execution_id=NEW.execution_id)
BEGIN SELECT RAISE(ABORT,'ResourceTransportContradiction'); END;
CREATE TRIGGER resource_metadata_header_refuse_unsent BEFORE INSERT ON resource_metadata_headers
WHEN EXISTS(SELECT 1 FROM resource_metadata_completions WHERE count_id=NEW.count_id AND status='NotDispatched')
BEGIN SELECT RAISE(ABORT,'MetadataTransportContradiction'); END;
