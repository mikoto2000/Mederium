"""Offline E11-C1 gate and evaluator projection. No transport is provided here."""
import re
from dataclasses import dataclass, field
from pathlib import Path

SCENES = dict.fromkeys(('F01', 'F02', 'F03', 'F04', 'F05', 'F06'), 1) | {'U01': 2, 'U02': 2}
TURN_ORDER = tuple(scene for scene, count in SCENES.items() for _ in range(3 * count))
MAX_CALLS, MAX_TOKENS, MAX_SECONDS = 90, 1_350_000, 14_400
COMMUNICATION_AND_CLOSE = 120 + 45
EVENT_FIELDS = {'speech': ('speaker', 'text'), 'action': ('speaker', 'text'), 'silence': ()}


class Halt(Exception):
    """The next operation is outside the reviewed experiment."""


def reserve_folder(root: Path, scene: str, condition: str) -> Path:
    marker = root / 'e11-c1-isolated.marker'
    if (scene not in SCENES or condition not in ('H', 'R', 'M') or marker.is_symlink()
            or not marker.is_file() or marker.read_text(encoding='utf-8') != 'E11-C1\n'):
        raise Halt('invalid study root or branch')
    branch = root / f'{scene}-{condition}'
    try:
        branch.mkdir()
    except FileExistsError as exc:
        raise Halt('branch already exists') from exc
    return branch


@dataclass
class Gate:
    tokens: int = 0
    calls: int = 0
    turns: int = 0
    stopped: bool = False
    flight: str | None = None
    participants: tuple[str, ...] = ()
    decided: set[str] = field(default_factory=set)
    used: set[str] = field(default_factory=set)
    speaker: str | None = None
    spoke: bool = False
    phase_verified: bool = False

    def require(self, condition, message):
        if self.stopped or not condition:
            self.stopped = True
            raise Halt(message)

    def open_turn(self, scene, participants):
        self.require(not self.participants and len(set(participants)) == 2 and len(participants) == 2
                     and 0 <= self.turns < len(TURN_ORDER) and scene == TURN_ORDER[self.turns]
                     and (self.phase_verified or (scene == 'F01' and self.turns < 3)),
                     'turn outside the approved stage')
        self.participants = tuple(participants)
        self.decided.clear()
        self.speaker = None
        self.spoke = False

    def release_stage_two(self, *, wire_verified, settlement_verified, server_clear):
        self.require(self.turns == 3 and self.flight is None and not self.participants
                     and wire_verified is True and settlement_verified is True and server_clear is True,
                     'F01 technical review incomplete')
        self.phase_verified = True

    def select_speaker(self, participant):
        self.require(self.flight is None and self.decided == set(self.participants)
                     and self.speaker is None and participant in self.participants,
                     'invalid speaker selection')
        self.speaker = participant

    def begin(self, execution, purpose, participant, *, now):
        self.require(isinstance(execution, str) and bool(execution) and execution not in self.used
                     and self.flight is None and participant in self.participants
                     and self.tokens < MAX_TOKENS
                     and self.calls < (MAX_CALLS if self.phase_verified else 9)
                     and 0 <= now <= MAX_SECONDS - COMMUNICATION_AND_CLOSE,
                     'dispatch limit or flight violation')
        if purpose == 'decision':
            self.require(participant not in self.decided and self.speaker is None,
                         'duplicate or out-of-order decision')
            self.decided.add(participant)
        else:
            self.require(purpose == 'utterance' and participant == self.speaker and not self.spoke,
                         'unauthorized purpose or speaker')
            self.spoke = True
        self.flight = execution
        self.used.add(execution)
        self.calls += 1

    def complete(self, execution, *, tokens, settled, server_clear, contract=True):
        self.require(execution == self.flight and execution is not None
                     and type(tokens) is int and tokens >= 0 and settled is True and server_clear is True,
                     'unresolved generation or usage')
        self.tokens += tokens
        self.flight = None
        self.require(contract is True, 'result failed the product response contract')

    def close_turn(self):
        self.require(self.flight is None and len(self.decided) == 2
                     and (self.speaker is None or self.spoke), 'turn incomplete')
        self.participants = ()
        self.turns += 1


def public_clip(record):
    clip = record.get('id')
    status = record.get('status')
    if not isinstance(clip, str) or not re.fullmatch(r'clip-[0-9a-f]{12}', clip):
        raise Halt('invalid anonymous identifier')
    if status not in {'pending', 'completed', 'technical_stop'}:
        raise Halt('invalid clip status')
    turns = record.get('turns')
    if not isinstance(turns, list) or (status == 'pending' and turns):
        raise Halt('unexpected events in pending material')
    events = []
    for item in turns:
        if not isinstance(item, dict) or item.get('kind') not in EVENT_FIELDS:
            raise Halt('non-public event')
        kind = item['kind']
        fields = EVENT_FIELDS[kind]
        if any(not isinstance(item.get(key), str) for key in fields):
            raise Halt('invalid public event')
        events.append({'kind': kind, **{key: item[key] for key in fields}})
    return {'id': clip, 'status': status, 'turns': events}
