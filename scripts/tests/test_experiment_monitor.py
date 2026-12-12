import unittest
from scripts.tests.experiment_fake_issuer import lease_expiry, observation
from scripts.experiment_harness.monitor import tick, MonitorStop

MINUTE=60000
HOUR=60*MINUTE


class MonitorTests(unittest.TestCase):
    def test_issuer_grants_near_deadline(self):
        for duration in (HOUR,6*HOUR):
            self.assertEqual(lease_expiry(1000,duration,1001),1001)
            with self.assertRaises(ValueError):
                lease_expiry(1001,duration,1001)

    def test_two_days_without_extending_deadline(self):
        deadline=48*HOUR
        state={"state":"Active","lease":{"validUntilMs":6*HOUR},"managed":{"deadlineMs":deadline}}
        renewals=[]
        def update(action, now):
            if action=="renew":
                renewals.append(now)
                state["lease"]["validUntilMs"]=lease_expiry(now,6*HOUR,deadline)
            else:
                state["lease"]["observation"]=observation(now, deadline)
            return state
        for now in range(0,deadline,MINUTE):
            tick(now,state,True,lambda a:update(a,now))
            self.assertLessEqual(state["lease"]["observation"]["valid_until_ms"], deadline)
        self.assertEqual(renewals, [n * 299 * MINUTE for n in range(1, 10)])
        self.assertEqual(state["lease"]["validUntilMs"],deadline)
        with self.assertRaises(MonitorStop):
            tick(deadline,state,True,lambda _:self.fail("deadline"))

    def test_restart_uses_ledger_freshness_and_never_revives_expired_observation(self):
        state={"state":"Active","lease":{"validUntilMs":6*HOUR,"observation":{"status":"current",
               "observed_ms":0,"valid_until_ms":3*MINUTE}},"managed":{"deadlineMs":48*HOUR}}
        tick(MINUTE-1,state,True,lambda _:self.fail("fresh observation"))
        with self.assertRaisesRegex(MonitorStop,"MonitoringGap"):
            tick(3*MINUTE,state,True,lambda _:self.fail("expired observation"))

    def test_issuer_failure_persists_a_stop_across_monitor_restart(self):
        import sqlite3
        import tempfile
        import uuid
        from contextlib import closing
        from pathlib import Path
        from types import SimpleNamespace
        from unittest.mock import patch
        from scripts.experiment_harness.monitor import run
        lease = str(uuid.uuid4())
        scope = {"mode":"monitored-shared", "allowMonitoringGap":False, "lease":lease}
        plan = {"phases":[{"options":{"fakeGrant":{"resource":scope}}}]}
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            args = SimpleNamespace(lease=lease, through_phase=1, inbox=root/"in", outbox=root/"out")
            args.inbox.mkdir()
            args.outbox.mkdir()
            path = root/"run.sqlite"
            for attempt in range(2):
                with closing(sqlite3.connect(path)) as db:
                    if attempt == 0:
                        db.execute("CREATE TABLE run(id INTEGER PRIMARY KEY,command TEXT)")
                        db.execute("INSERT INTO run VALUES(1,NULL)")
                        db.commit()
                    journal = SimpleNamespace(db=db, plan=plan, snapshot=lambda: {"phase":0,"state":"Running"})
                    with patch("scripts.experiment_harness.monitor.stop_marker", return_value=root/"stop"), patch("scripts.experiment_harness.monitor.allocation_control",
                               side_effect=MonitorStop("IssuerUnavailable")) as authority:
                        reason = "NativeStopUnconfirmed"
                        with self.assertRaisesRegex(MonitorStop, reason):
                            run(journal, args)
                        self.assertIn("allocationStop", [c.args[2] for c in authority.call_args_list])
                    self.assertEqual(db.execute("SELECT command FROM run").fetchone(), ("pause",))
                    self.assertEqual(db.execute("SELECT reason FROM monitor_stop WHERE lease=?",
                                                (lease,)).fetchone(), ("IssuerUnavailable",))

    def test_native_stop_commits_when_journal_cannot_write(self):
        import sqlite3
        import tempfile
        from pathlib import Path
        from types import SimpleNamespace
        from unittest.mock import patch
        from scripts.experiment_harness.monitor import halt
        with tempfile.TemporaryDirectory() as directory:
            marker = Path(directory)/"stop"
            db = sqlite3.connect(":memory:")
            self.addCleanup(db.close)
            db.execute("PRAGMA query_only=ON")
            receipt = {"lease":"unit","stopReason":"MonitoringGap"}
            with patch("scripts.experiment_harness.monitor.stop_marker",return_value=marker), patch(
                    "scripts.experiment_harness.monitor.allocation_control",return_value=receipt) as api:
                with self.assertRaisesRegex(MonitorStop,"MonitoringGap"):
                    halt(SimpleNamespace(db=db),None,"unit","MonitoringGap")
                self.assertEqual(api.call_args.args[2], "allocationStop")
                self.assertEqual(marker.read_bytes(), b"MonitoringGap")

    def test_near_deadline_rejects_evidence_beyond_T(self):
        state={"state":"Active","lease":{"validUntilMs":1000},"managed":{"deadlineMs":1000}}
        with self.assertRaisesRegex(MonitorStop,"MonitoringGap"):
            tick(999,state,True,lambda _:state | {"lease":state["lease"] | {"observation":observation(999,1001)}})

    def test_owner_refuses_planned_resume_after_monitor_fault(self):
        import tempfile
        from pathlib import Path
        from types import SimpleNamespace
        from unittest.mock import Mock, patch
        from scripts.experiment_harness.campaign import run_campaign
        from scripts.experiment_harness.core import HarnessError
        journal = SimpleNamespace(plan={"setup":{"baselineEvidence":1}, "phases":[{},{}]},
                                  snapshot=lambda: {"phase":1,"state":"Paused","stopReason":"PhaseBoundary"})
        adapter = Mock()
        with tempfile.TemporaryDirectory() as directory:
            marker = Path(directory)/"stop"
            marker.touch()
            with patch("scripts.experiment_harness.monitor.stop_marker",return_value=marker):
                with self.assertRaisesRegex(HarnessError,"MonitorLatched"):
                    run_campaign(journal,adapter,"resume",2)
        adapter.initialize.assert_not_called()

    def test_gap_refusal_expiry_owner_loss(self):
        state={"state":"Active","lease":{"validUntilMs":6*HOUR},"managed":{"deadlineMs":48*HOUR}}
        with self.assertRaises(MonitorStop):
            tick(0,state,False,lambda _:self.fail("owner lost"))
        with self.assertRaises(MonitorStop):
            tick(6*HOUR,state,True,lambda _:self.fail("expired"))
        def failed(_):
            raise MonitorStop("IssuerUnavailable")
        with self.assertRaises(MonitorStop):
            tick(5*HOUR,state,True,failed)
        stale={"status":"current","observed_ms":0,"valid_until_ms":3*MINUTE}
        with self.assertRaises(MonitorStop):
            tick(3*MINUTE,state,True,lambda _:state | {"lease":state["lease"] | {"observation":stale}})
