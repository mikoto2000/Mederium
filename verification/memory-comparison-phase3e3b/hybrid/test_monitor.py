import unittest

from run import completion
from recovery_monitor import idle_window


def observation(counter, rows=(), active=0):
    return {'gpu': [[0]]*4, 'active':active, 'posts':len(rows),
            'finishes':list(rows), 'completed':[counter]*4}


TIMESTAMP = '2026-12-13T00:00:01+00:00'
PREVIOUS = '2026-12-13T00:00:00+00:00'
FIRST = {'t':TIMESTAMP, 'input':12, 'output':5, 'finish':'stop', 'request_id':'example-1'}
SECOND = FIRST | {'t':'2026-12-13T00:00:02+00:00','request_id':'example-2'}


class ObservationTests(unittest.TestCase):
    def test_known_terminal_and_new(self):
        self.assertTrue(idle_window(observation(7,[FIRST]), {'E1':FIRST}))
        self.assertEqual(completion(observation(8,[FIRST,SECOND]), {'E1':FIRST},
                                    observation(7), TIMESTAMP, (12,5,17,None), 'stop'), SECOND)

    def test_reject_unsafe(self):
        for traffic in (observation(8,[FIRST,SECOND]), observation(8,[FIRST,FIRST]),
                        observation(7,[FIRST]), observation(8,[FIRST],active=1),
                        observation(8,[FIRST]) | {'posts':2}):
            with self.subTest(traffic=traffic), self.assertRaises(ValueError):
                completion(traffic, {}, observation(7), PREVIOUS, (12,5,17,0), 'stop')

    def test_truncated_is_terminal_but_not_valid(self):
        terminal = FIRST | {'finish':'length'}
        self.assertEqual(completion(observation(8,[terminal]), {}, observation(7),
                                    PREVIOUS, (12,5,17,0), 'length'), terminal)
        with self.assertRaises(ValueError):
            completion(observation(8,[terminal]), {}, observation(7), PREVIOUS, (12,5,17,0), 'stop')


if __name__ == '__main__':
    unittest.main()
