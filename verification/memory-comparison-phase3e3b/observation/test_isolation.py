import tempfile
import unittest
from pathlib import Path

from isolation import Gate, Halt, public_clip, reserve_folder


class IsolationTest(unittest.TestCase):
    def test_turn_sequence_and_silent_close(self):
        gate = Gate()
        gate.open_turn('F01', ('record', 'partner'))
        gate.begin('a', 'decision', 'record', now=0)
        gate.complete('a', tokens=10, settled=True, server_clear=True)
        gate.begin('b', 'decision', 'partner', now=3)
        gate.complete('b', tokens=20, settled=True, server_clear=True)
        gate.close_turn()
        self.assertEqual((gate.turns, gate.calls, gate.tokens), (1, 2, 30))

    def test_winner_can_speak_once_and_purpose_cannot_be_substituted(self):
        gate = Gate()
        gate.open_turn('F01', ('record', 'partner'))
        for who in ('record', 'partner'):
            gate.begin(who, 'decision', who, now=0)
            gate.complete(who, tokens=20, settled=True, server_clear=True)
        gate.select_speaker('partner')
        with self.assertRaises(Halt):
            gate.begin('new', 'utterance', 'record', now=0)
        with self.assertRaises(Halt):
            gate.begin('new', 'utterance', 'partner', now=0)

    def test_never_allow_recovery_or_summary_requests(self):
        for purpose in ('correction', 'summary', 'stamina', 'count'):
            with self.subTest(purpose=purpose):
                gate = Gate()
                gate.open_turn('F01', ('record', 'partner'))
                with self.assertRaises(Halt):
                    gate.begin('a', purpose, 'record', now=0)
                self.assertEqual(gate.calls, 0)

    def test_unsettled_or_unobservable_stops_future_requests(self):
        for usage, settled, clear in ((None, True, True), (10, False, True), (10, True, False)):
            gate = Gate()
            gate.open_turn('F01', ('record', 'partner'))
            gate.begin('a', 'decision', 'record', now=0)
            with self.assertRaises(Halt):
                gate.complete('a', tokens=usage, settled=settled, server_clear=clear)
            with self.assertRaises(Halt):
                gate.begin('b', 'decision', 'partner', now=1)
            self.assertEqual(gate.calls, 1)

    def test_stop_thresholds_and_stage_one_cannot_be_skipped(self):
        for state, now in (({'tokens':1_350_000}, 1), ({'calls':9}, 1), ({}, 14_236)):
            gate = Gate(**state)
            gate.open_turn('F01', ('record', 'partner'))
            with self.assertRaises(Halt):
                gate.begin('a', 'decision', 'record', now=now)
        gate = Gate()
        with self.assertRaises(Halt):
            gate.open_turn('F02', ('record', 'partner'))

    def test_folder_requires_explicit_root_and_each_branch_is_new(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with self.assertRaises(Halt):
                reserve_folder(root, 'F01', 'H')
            (root / 'e11-c1-isolated.marker').write_text('E11-C1\n')
            h = reserve_folder(root, 'F01', 'H')
            r = reserve_folder(root, 'F01', 'R')
            self.assertNotEqual(h, r)
            with self.assertRaises(Halt):
                reserve_folder(root, 'F01', 'H')
            with self.assertRaises(Halt):
                reserve_folder(root, '../F01', 'M')

    def test_public_clip_never_includes_private_fields_or_fakes_completion(self):
        frame = dict(id='clip-0123456789ab', status='pending', turns=[],
                     condition='R', summary='private', tokens=0)
        self.assertEqual(public_clip(frame), dict(id=frame['id'], status='pending', turns=[]))
        frame['turns'] = [dict(kind='speech', speaker='相手', text='どうですか？', basis='private')]
        with self.assertRaises(Halt):
            public_clip(frame)
        frame['status'] = 'completed'
        self.assertEqual(set(public_clip(frame)['turns'][0]), {'kind', 'speaker', 'text'})


    def test_all_approved_turns_and_call_counters(self):
        gate = Gate()
        sequence = ['F01'] * 3 + [f'F{i:02}' for i in range(2, 7) for _ in range(3)]
        sequence += ['U01'] * 6 + ['U02'] * 6
        for index, scene in enumerate(sequence):
            if index == 3:
                gate.release_stage_two(wire_verified=True, settlement_verified=True, server_clear=True)
            gate.open_turn(scene, ('record', 'partner'))
            for who in ('record', 'partner'):
                execution = f'{index}-decision-{who}'
                gate.begin(execution, 'decision', who, now=10)
                gate.complete(execution, tokens=10, settled=True, server_clear=True)
            gate.select_speaker('record')
            execution = f'{index}-utterance'
            gate.begin(execution, 'utterance', 'record', now=10)
            gate.complete(execution, tokens=20, settled=True, server_clear=True)
            gate.close_turn()
        self.assertEqual((gate.turns, gate.calls, gate.tokens), (30, 90, 1200))
        with self.assertRaises(Halt):
            gate.open_turn('U02', ('record', 'partner'))

    def test_bad_result_stops_without_losing_confirmed_usage(self):
        gate = Gate()
        gate.open_turn('F01', ('record', 'partner'))
        gate.begin('bad', 'decision', 'record', now=0)
        with self.assertRaises(Halt):
            gate.complete('bad', tokens=100, settled=True, server_clear=True, contract=False)
        self.assertEqual((gate.tokens, gate.flight, gate.turns), (100, None, 0))
        with self.assertRaises(Halt):
            gate.begin('replacement', 'decision', 'record', now=1)

    def test_stage_one_review_cannot_be_overridden_by_nominal_finish(self):
        gate = Gate(turns=3)
        with self.assertRaises(Halt):
            gate.release_stage_two(wire_verified=True, settlement_verified=True, server_clear=False)
        with self.assertRaises(Halt):
            gate.open_turn('F02', ('record', 'partner'))

    def test_cannot_skip_a_fixed_scene_after_stage_one(self):
        gate = Gate(turns=3, phase_verified=True)
        with self.assertRaises(Halt):
            gate.open_turn('F03', ('record', 'partner'))


if __name__ == '__main__':
    unittest.main()
