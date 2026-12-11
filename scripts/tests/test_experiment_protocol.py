import sys
import unittest
import uuid

from scripts.experiment_harness.core import HarnessError
from scripts.experiment_harness.protocol import Pipe


def request(method):
    return {"operationId": str(uuid.uuid4()), "method": method}


class ProtocolTests(unittest.TestCase):
    def test_two_interleaved_operations_and_no_stderr_backpressure(self):
        child = """
import json, sys
def respond(request, status):
    print(json.dumps(dict(operationId=request['operationId'], stateRevision=1,
                          status=status, result={})), flush=True)
sys.stderr.buffer.write(b'x' * (2 * 1024 * 1024))
sys.stderr.flush()
run = json.loads(sys.stdin.readline())
respond(run, 'accepted')
control = json.loads(sys.stdin.readline())
respond(run, 'completed')
respond(control, 'completed')
"""
        with Pipe([sys.executable, "-u", "-c", child], timeout=5) as client:
            run, control = request("advance"), request("pause")
            client.send(run)
            self.assertEqual(client.receive()["status"], "accepted")
            client.send(control)
            self.assertEqual(client.receive()["operationId"], run["operationId"])
            self.assertEqual(client.receive()["operationId"], control["operationId"])

    def test_bad_frames_unexpected_eof_and_deadline(self):
        for child, code in [
            ("print('{')", "InvalidFrame"),
            ("print('x' * (1024 * 1024 + 1))", "InvalidFrame"),
            ("pass", "TransportClosed"),
            ("import sys; sys.stdin.read()", "ResponseTimeout"),
        ]:
            with self.subTest(code=code):
                with Pipe([sys.executable, "-u", "-c", child], timeout=0.7) as client:
                    with self.assertRaisesRegex(HarnessError, code):
                        client.receive()
                self.assertIsNotNone(client.child.returncode)

    def test_owner_conflict_is_the_only_stderr_startup_marker_retained(self):
        for line, expected in [("IdConflict", "IdConflict"), ("untrusted fixture text", None)]:
            child = f"import sys; sys.stderr.write({line!r} + chr(10))"
            with Pipe([sys.executable, "-u", "-c", child]) as client:
                with self.assertRaisesRegex(HarnessError, "TransportClosed"):
                    client.receive()
            self.assertEqual(client.startup_code, expected)

    def test_rejects_unsolicited_completion(self):
        child = """
import json, uuid
print(json.dumps(dict(operationId=str(uuid.uuid4()), stateRevision=1,
                     status='completed', result={})))
"""
        with Pipe([sys.executable, "-u", "-c", child], timeout=5) as client:
            with self.assertRaisesRegex(HarnessError, "UnexpectedReceipt"):
                client.receive()
