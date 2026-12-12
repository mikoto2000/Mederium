import unittest
from scripts.experiment_harness.monitor import tick, MonitorStop

MINUTE=60000
HOUR=60*MINUTE


class MonitorTests(unittest.TestCase):
    def test_two_days_without_extending_deadline(self):
        deadline=48*HOUR
        state={"state":"Active","lease":{"validUntilMs":6*HOUR},"managed":{"deadlineMs":deadline}}
        renewals=[]
        def update(action, now):
            if action=="renew":
                renewals.append(now)
                state["lease"]["validUntilMs"]=min(now+6*HOUR,deadline)
            else:
                state["lease"]["observation"]={"status":"current","observed_ms":now,"valid_until_ms":now+3*MINUTE,"competition":True}
            return state
        for now in range(0,deadline,MINUTE):
            tick(now,state,True,lambda a:update(a,now))
        self.assertGreaterEqual(len(renewals),8)
        self.assertEqual(state["lease"]["validUntilMs"],deadline)
        with self.assertRaises(MonitorStop):
            tick(deadline,state,True,lambda _:self.fail("deadline"))

    def test_restart_uses_ledger_freshness_and_never_revives_expired_observation(self):
        state={"state":"Active","lease":{"validUntilMs":6*HOUR,"observation":{"status":"current",
               "observed_ms":0,"valid_until_ms":3*MINUTE}},"managed":{"deadlineMs":48*HOUR}}
        tick(MINUTE-1,state,True,lambda _:self.fail("fresh observation"))
        with self.assertRaisesRegex(MonitorStop,"MonitoringGap"):
            tick(3*MINUTE,state,True,lambda _:self.fail("expired observation"))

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
