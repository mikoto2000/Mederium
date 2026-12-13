import json
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from isolation import Gate, Halt
from run_direct import run_branch, post, reviewer_clip

BINARY = Path(sys.argv.pop(1)).resolve()


def answer(text):
    return dict(model='DeepSeek-V4.1-Flash-1017', status='completed',
                output=[dict(type='message', role='assistant', status='completed',
                             content=[dict(type='output_text', text=text, annotations=[])])],
                usage=dict(input_tokens=100, output_tokens=30, total_tokens=130))


def decision(wants):
    return answer(json.dumps(dict(wantsToSpeak=wants, speakingDesire=100 if wants else 0,
                                  reason='会話の流れに沿う', currentActivity=None, activityKind=None)))


class Tap:
    def before(self):
        return None

    def after(self, *_):
        return {'fake_completion': 'stop'}


class DirectTest(unittest.TestCase):
    def run_fake(self, answers, turns=1, following=None):
        queue = iter(answers)
        received = []

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                wire = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                received.append(wire)
                response = json.dumps(next(queue), ensure_ascii=False).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(response)))
                self.end_headers()
                self.wfile.write(response)

            def log_message(self, *args):
                pass

        gate = Gate(phase_verified=turns == 2, turns=18 if turns == 2 else 0)
        fixture = dict(world='架空の岬町', place='公民館', soul='記録係', partner='都',
                       partner_soul='率直に話す', opening='どうしますか？', turns=turns, seed=99,
                       memory=dict(body='以前の要約', short=[dict(text='片付けた')]*118))
        with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server, tempfile.TemporaryDirectory() as tmp:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            root = Path(tmp)
            try:
                if following is not None:
                    with self.assertRaises(Halt):
                        run_branch(BINARY, fixture, 'F01', root, gate, Tap(),
                                   lambda body: post(body, server.server_port), lambda: 0)
                    self.assertFalse((root/'turn-1.json').exists())
                else:
                    events = run_branch(BINARY, fixture, 'U01' if turns == 2 else 'F01', root, gate,
                                        Tap(), lambda body: post(body, server.server_port), lambda: 0)
                    self.assertTrue((root/f'turn-{turns}.json').exists())
                    return received, events
            finally:
                server.shutdown()
                thread.join()
        return received

    def test_partner_wins_and_only_public_events_are_projected(self):
        requests, result = self.run_fake([decision(True), decision(False), answer('手伝いましょう。')])
        self.assertEqual(len(requests), 3)
        self.assertTrue(all(r['max_output_tokens']==3000 and 'reasoning' not in r for r in requests))
        clip = reviewer_clip('clip-000000000001', result)
        self.assertEqual(clip['turns'], [dict(kind='speech', speaker='都', text='手伝いましょう。')])

    def test_silent_has_no_utterance_request(self):
        requests, result = self.run_fake([decision(False), decision(False)])
        self.assertEqual(len(requests), 2)
        self.assertEqual(result, [dict(kind='silence')])

    def test_two_turns_include_only_that_branches_public_reply_and_own_decision(self):
        requests, result = self.run_fake([decision(True), decision(False), answer('次の棚を見ましょう。'),
                                          decision(False), decision(False)], turns=2)
        self.assertEqual(len(requests), 5)
        self.assertEqual(result[-1], dict(kind='silence'))
        for request in requests[3:]:
            self.assertIn('次の棚を見ましょう。', request['input'][1]['content'])

    def test_invalid_contract_preserves_absence_of_turn_commit(self):
        requests = self.run_fake([answer('this is not a decision')], following='stop')
        self.assertEqual(len(requests), 1)


    def test_invalid_utterance_is_never_published(self):
        requests = self.run_fake([decision(True), decision(False), answer('都:')],
                                 following='stop')
        self.assertEqual(len(requests), 3)

    def test_another_branch_never_inherits_the_first_reply(self):
        self.run_fake([decision(True), decision(False), answer('前の分岐だけの話。')])
        requests, _ = self.run_fake([decision(False), decision(False)])
        self.assertTrue(all('前の分岐だけの話。' not in req['input'][1]['content'] for req in requests))

if __name__ == '__main__':
    unittest.main()
