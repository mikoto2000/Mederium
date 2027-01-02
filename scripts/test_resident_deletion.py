"""Run the product SQLite deletion migration against isolated synthetic stores."""

import sqlite3
import unittest
from pathlib import Path


SCHEMA = Path(__file__).resolve().parents[1] / "crates/mederium-desktop/schema"


class ResidentDeletionSchemaTests(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:", isolation_level=None)
        self.addCleanup(self.db.close)
        for migration in sorted(SCHEMA.glob("resources_*.sql")):
            if int(migration.stem.rsplit("_", 1)[1]) <= 79:
                self.db.executescript(migration.read_text(encoding="utf-8"))
        self.version = 79
        self.db.execute("PRAGMA foreign_keys=ON")
        self.db.executescript("""
            UPDATE checkpoint SET lifecycle='Stopped';
            INSERT INTO worlds VALUES('w',1,1,'{"id":"w","revision":1,"name":"庭"}');
            INSERT INTO places VALUES('p',1,'w','{"id":"p","revision":1,"worldId":"w"}');
            INSERT INTO agents
                VALUES('a',1,'w',NULL,'{"id":"a","revision":1,"worldId":"w",
                                        "name":"同名","markdown":"本人のSOUL"}'),
                      ('b',1,'w',NULL,'{"id":"b","revision":1,"worldId":"w",
                                        "name":"同名","markdown":"別人のSOUL"}');
            INSERT INTO memberships VALUES('a',0,3),('b',0,1);
            INSERT INTO resident_placements VALUES('a','p');
        """)
        self.db.executescript("""
            INSERT INTO simulation_turns
                VALUES('turn',1,'{"worldId":"w","placeId":"p"}','["a","b"]','spoken',NULL);
            INSERT INTO simulation_events(id,turn_id,subject_agent_id,visibility,kind,payload)
                VALUES('speech','turn','a','Place','UtterancePublished','{"speaker":"同名","text":"発話"}'),
                      ('private','turn','a','Self','SpeakingIntentDeclared','{"reason":"本人の内面"}'),
                      ('other','turn','b','Self','SpeakingIntentDeclared','{"reason":"別人の内面"}');
            INSERT INTO experienced_turns VALUES('a','turn'),('b','turn');
            INSERT INTO resident_memory_cursors VALUES('a',1),('b',1);
            INSERT INTO agent_experiences VALUES
                ('a','speech'),('a','private'),('b','speech'),('b','other');
            INSERT INTO memory_jobs(
                id,agent_id,expected_head_revision,source_turn_count,compacted_through,
                context_json,snapshot_hash,status)
                VALUES('job-a','a',0,1,1,'{"body":"本人の入力"}','digest','Committed'),
                      ('job-b','b',0,1,1,'{"body":"別人の入力"}','digest','Committed');
            INSERT INTO memory_sources(
                id,job_id,ordinal,kind,event_id,turn_number,text,content_hash)
                VALUES('source-a','job-a',0,'Experience','private',1,'本人の内面','ha'),
                      ('source-b','job-b',0,'Experience','speech',1,'発話','hb');
            INSERT INTO memory_heads VALUES('a',1,'source-a',1),('b',1,'source-b',1);
            INSERT INTO memory_steps(
                id,job_id,ordinal,depth,ranges_json,input_hash,output_source_id)
                VALUES('step-a','job-a',0,1,'["本人の入力"]','digest','source-a');
            INSERT INTO memory_attempts(execution_id,step_id,generation,state)
                VALUES('attempt-a','step-a',1,'Accepted');
            INSERT INTO memory_candidates VALUES('attempt-a','本人の候補','digest');
            INSERT INTO management_targets VALUES('agent:a',1,1,'本人の定義','本人の定義');
            INSERT INTO pending_commands(id,fingerprint,target,before_revision,after_revision,payload,status)
                VALUES('edit','digest','agent:a',0,1,'本人の定義','Applied');
            INSERT INTO management_receipts VALUES('notice','digest');
            INSERT INTO publication_pending(command_id,kind,text,subject_agent_id)
                VALUES('notice','AgentLeft','同名','a');
            BEGIN IMMEDIATE;
            INSERT INTO world_token_settings(
                world_id,revision,mode,capacity,cycle,timezone,alert_enabled,alert_threshold,current_period)
                VALUES('w',1,'Uncapped',NULL,'Manual','UTC',0,0,'period');
            INSERT INTO world_token_periods VALUES('period','w',0,NULL,'Manual','UTC',NULL,7,0,1);
            INSERT INTO resource_residents VALUES('a','w',printf('%064d',1),0,'Assessed',2,NULL);
            INSERT INTO resource_executions(
                id,cohort_id,world_id,period_id,scope,agent_id,purpose,
                configuration_revision,identity,created_ms)
                VALUES('assessment','cohort','w','period','World','a','Stamina',1,'{}',0);
            INSERT INTO stamina_attempts VALUES('assessment','a',1);
            INSERT INTO stamina_candidates VALUES('assessment',1,100,'本人の候補理由');
            INSERT INTO stamina_completions VALUES('assessment',1);
            INSERT INTO resident_assessments VALUES('a','assessment',1,100,1,'本人の評価理由');
            INSERT INTO resident_energy VALUES('a',100,96,0,1);
            INSERT INTO speech_energy_debits VALUES('turn','a',4,100,96);
            INSERT INTO turn_recovery_receipts VALUES('turn','a',95,96,0,1,1,0,0);
            INSERT INTO resource_send_intents VALUES('assessment',0);
            INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES('assessment',0);
            INSERT INTO resource_header_facts VALUES('assessment',200);
            INSERT INTO resource_communication_facts VALUES('assessment','Response');
            INSERT INTO resource_result_facts VALUES('assessment','Valid');
            INSERT INTO resource_usage_facts VALUES('assessment','Known',7,'{}');
            INSERT INTO resource_required_accounts VALUES('assessment','World'),('assessment','Energy');
            INSERT INTO resource_account_receipts
                VALUES('assessment','World',7,7,0,0),('assessment','Energy',7,7,0,0);
            INSERT INTO resource_commands VALUES('care','QueueCare','{}','{}');
            INSERT INTO care_queue VALUES('care','w',1,0);
            INSERT INTO care_targets VALUES('care','a',1);
            INSERT INTO care_energy_receipts VALUES('care','a',94,95,0,1,1);
            INSERT INTO care_completions VALUES('care',1);
            COMMIT;
        """)

    def migrate(self, version=81):
        self.db.execute("PRAGMA foreign_keys=OFF")
        sql = "\n".join(
            (SCHEMA / f"resources_{number:04}.sql").read_text(encoding="utf-8")
            for number in range(self.version + 1, version + 1)
        )
        self.db.executescript("BEGIN IMMEDIATE;\n" + sql + "\nCOMMIT;")
        self.version = version
        self.db.execute("PRAGMA foreign_keys=ON")
        self.assertEqual(self.rows("PRAGMA foreign_key_check"), [])

    def rows(self, sql):
        return self.db.execute(sql).fetchall()

    def delete(self):
        self.db.execute(
            """INSERT INTO resource_commands VALUES('delete','DeleteResident','{}','{"agentId":"a"}')"""
        )
        self.db.execute("INSERT INTO resident_deletions VALUES('a','delete',1)")

    def test_v79_upgrade_purges_only_the_target_and_retains_shared_history(self):
        retained = [
            "resource_executions", "resource_dispatch_claims", "resource_header_facts",
            "resource_communication_facts", "resource_result_facts", "resource_usage_facts",
            "resource_account_versions", "world_token_periods", "speech_energy_debits",
            "turn_recovery_receipts", "care_energy_receipts", "observation_turn_origins",
        ]
        histories = {table: self.rows(f"SELECT * FROM {table}") for table in retained}
        self.migrate()
        other_experiences = self.rows("SELECT * FROM agent_experiences WHERE agent_id='b'")
        self.delete()
        self.assertEqual(
            self.rows("SELECT world_id,model_profile_id,data FROM agents WHERE id='a'"),
            [(None, None, '{"id":"a","revision":1}')],
        )
        for sql in [
            "SELECT * FROM agent_experiences WHERE agent_id='a'",
            "SELECT * FROM experienced_turns WHERE agent_id='a'",
            "SELECT * FROM resident_memory_positions WHERE agent_id='a'",
            "SELECT * FROM memory_heads WHERE agent_id='a'",
            "SELECT * FROM memory_sources WHERE job_id='job-a'",
            "SELECT * FROM memory_candidates WHERE execution_id='attempt-a'",
            "SELECT * FROM pending_commands WHERE target='agent:a'",
            "SELECT * FROM publication_pending WHERE subject_agent_id='a'",
            "SELECT * FROM resident_energy WHERE agent_id='a'",
            "SELECT * FROM resident_assessments WHERE agent_id='a'",
            "SELECT * FROM resource_residents WHERE agent_id='a'",
            "SELECT * FROM stamina_candidates WHERE execution_id='assessment'",
        ]:
            with self.subTest(sql=sql):
                self.assertEqual(self.rows(sql), [])
        self.assertEqual(self.rows("SELECT context_json FROM memory_jobs WHERE id='job-a'"), [("{}",)])
        self.assertEqual(self.rows("SELECT * FROM agent_experiences WHERE agent_id='b'"), other_experiences)
        self.assertEqual(self.rows("SELECT id FROM simulation_events ORDER BY id"), [("other",), ("speech",)])
        self.assertEqual(self.rows("SELECT json_extract(data,'$.markdown') FROM agents WHERE id='b'"),
                         [("別人のSOUL",)])
        for table, before in histories.items():
            with self.subTest(table=table):
                self.assertEqual(self.rows(f"SELECT * FROM {table}"), before)
        with self.assertRaisesRegex(sqlite3.IntegrityError, "SpeechEnergyDebitImmutable"):
            self.db.execute("DELETE FROM speech_energy_debits WHERE agent_id='a'")
        self.assertEqual(self.rows("PRAGMA foreign_key_check"), [])

    def test_failed_purge_rolls_back_while_retained_id_cannot_be_rewritten(self):
        self.migrate()
        self.db.execute("""
            CREATE TRIGGER fixture_abort BEFORE DELETE ON memory_heads
            WHEN OLD.agent_id='a' BEGIN SELECT RAISE(ABORT,'fixture'); END
        """)
        self.db.execute("BEGIN IMMEDIATE")
        with self.assertRaisesRegex(sqlite3.IntegrityError, "fixture"):
            self.delete()
        self.db.rollback()
        self.assertEqual(self.rows("SELECT * FROM resident_deletions"), [])
        self.assertEqual(self.rows("SELECT id FROM resource_commands WHERE id='delete'"), [])
        self.assertEqual(self.rows("SELECT id FROM memory_sources ORDER BY id"), [("source-a",), ("source-b",)])
        self.db.execute("DROP TRIGGER fixture_abort")
        self.delete()
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("UPDATE agents SET data=json_set(data,'$.name','new') WHERE id='a'")
        with self.assertRaises(sqlite3.IntegrityError):
            self.db.execute("DELETE FROM resident_deletions WHERE agent_id='a'")
        self.assertEqual(self.rows("PRAGMA foreign_key_check"), [])

    def test_settled_legacy_energy_usage_cannot_be_reopened_after_deletion(self):
        self.migrate()
        self.db.execute(
            """INSERT INTO resource_usage_reviews VALUES(
                'review','assessment','session',0,10,1,9,'{}','ProviderStatement')"""
        )
        self.delete()
        with self.assertRaisesRegex(sqlite3.IntegrityError, "DeletedResidentEnergy"):
            self.db.execute(
                """INSERT INTO resource_usage_revisions VALUES(
                    'assessment',2,9,'{}','review','approval')"""
            )
        self.assertEqual(
            self.rows("SELECT total FROM resource_effective_usage WHERE execution_id='assessment'"),
            [(7,)],
        )
        self.assertEqual(self.rows("PRAGMA foreign_key_check"), [])

    def test_v80_upgrade_preserves_the_garden_guard_and_allows_world_only_correction(self):
        self.migrate(80)
        self.db.executescript("""
            INSERT INTO worlds VALUES('other-world',1,NULL,'{"id":"other-world","revision":1,"name":"別世界"}');
            INSERT INTO resource_executions(
                id,cohort_id,world_id,period_id,scope,agent_id,purpose,
                configuration_revision,identity,created_ms)
                VALUES('world-only','cohort','w','period','World','a','Summary',1,'{}',0);
            INSERT INTO resource_send_intents VALUES('world-only',0);
            INSERT INTO resource_dispatch_claims(execution_id,claimed_ms) VALUES('world-only',0);
            INSERT INTO resource_header_facts VALUES('world-only',200);
            INSERT INTO resource_communication_facts VALUES('world-only','Response');
            INSERT INTO resource_result_facts VALUES('world-only','Valid');
            INSERT INTO resource_usage_facts VALUES('world-only','Known',11,'{}');
            INSERT INTO resource_required_accounts VALUES('world-only','World');
            INSERT INTO resource_account_receipts VALUES('world-only','World',11,11,0,0);
        """)
        guard_query = """
            SELECT sql FROM sqlite_schema WHERE name='world_purge_requires_stopped_live_world'
        """
        old_guard = self.rows(guard_query)
        self.assertEqual(len(old_guard), 1)

        self.migrate()
        self.assertEqual(self.rows(guard_query), old_guard)
        self.db.execute("INSERT INTO world_purge_guard VALUES(1,'other-world')")
        self.db.execute("DELETE FROM world_purge_guard")
        self.delete()
        self.db.executescript("""
            INSERT INTO resource_usage_reviews VALUES(
                'review-world','world-only','session',0,10,1,13,'{}','ProviderStatement');
            INSERT INTO resource_commands VALUES('approval-world','ApproveUsage','{}','{}');
            INSERT INTO resource_usage_revisions VALUES(
                'world-only',2,13,'{}','review-world','approval-world');
            INSERT INTO resource_account_adjustments VALUES('world-only','World',2,13,2,0,0);
        """)
        self.assertEqual(
            self.rows("""
                SELECT account,usage_revision,target FROM resource_account_versions
                WHERE execution_id='world-only' ORDER BY usage_revision
            """),
            [("World", 1, 11), ("World", 2, 13)],
        )
        self.assertEqual(
            self.rows("""
                SELECT account,usage_revision,target FROM resource_account_versions
                WHERE execution_id='assessment' ORDER BY account
            """),
            [("Energy", 1, 7), ("World", 1, 7)],
        )
        self.assertEqual(self.rows("PRAGMA foreign_key_check"), [])


if __name__ == "__main__":
    unittest.main()
