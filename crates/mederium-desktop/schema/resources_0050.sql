CREATE TABLE resource_memory_trait_failures (
 execution_id TEXT PRIMARY KEY REFERENCES resource_result_failures(execution_id),
 code TEXT NOT NULL CHECK(code IN (
  'InvalidJson','MissingAxis','MissingField','UnknownField','DuplicateField','InvalidType',
  'InvalidLevel','InvalidBasis','BasisLevelMismatch','ResponseTooLarge','OtherContractViolation'
 )),
 axis TEXT CHECK(axis IN ('ShortTerm','LongTerm'))
) STRICT;
CREATE TRIGGER resource_memory_trait_failures_require_rejection BEFORE INSERT ON resource_memory_trait_failures
WHEN NOT EXISTS (
 SELECT 1 FROM resource_result_failures f
 JOIN resource_executions e ON e.id=f.execution_id
 JOIN resource_result_facts r ON r.execution_id=f.execution_id
 WHERE f.execution_id=NEW.execution_id AND f.failure='PurposeContract'
   AND e.purpose='MemoryTraits' AND r.status='Invalid'
)
BEGIN SELECT RAISE(ABORT,'ResourceMemoryTraitFailureRequiresInvalidAssessment'); END;
CREATE TRIGGER resource_memory_trait_failures_no_update BEFORE UPDATE ON resource_memory_trait_failures
BEGIN SELECT RAISE(ABORT,'ResourceMemoryTraitFailureImmutable'); END;
CREATE TRIGGER resource_memory_trait_failures_no_delete BEFORE DELETE ON resource_memory_trait_failures
BEGIN SELECT RAISE(ABORT,'ResourceMemoryTraitFailureImmutable'); END;
