"""E11-C1 independent Responses adapter. The Rust child owns turn semantics."""
import argparse
from datetime import datetime, timezone
import hashlib
import http.client
import json
from pathlib import Path
import queue
import re
import sqlite3
import socket
import subprocess
import sys
import threading
from time import monotonic
import uuid

from isolation import Gate, Halt, public_clip
from prepare_isolation import BACKGROUND, BASE, MAPPING, PARTNER_SOUL, REVIEW, SOUL, read_fixed, validated_states

MODEL = 'DeepSeek-V4.1-Flash-1017'
HOST = 'gx10-707e.local'
ADDRESS = '192.168.2.254'
OBSERVER = 'p3e-3b-e3b-direct-astra-01/deepseek-run'
PURPOSES = {'decision-v5': 'decision', 'utterance-v5': 'utterance'}


def save(path, value):
    with path.open('x', encoding='utf-8') as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)


def post(body, loopback_port=None):
    """Same request implementation for the real fixed route and a fake loopback."""
    host, port = (ADDRESS, 8888) if loopback_port is None else ('127.0.0.1', loopback_port)
    authority = host
    if loopback_port is None:
        addresses = {row[4][0] for row in socket.getaddrinfo(HOST, port, socket.AF_INET, socket.SOCK_STREAM)}
        if addresses != {ADDRESS}:
            raise Halt('707e route differs from the reviewed address')
        authority = HOST
    connection = http.client.HTTPConnection(host, port, timeout=110)
    try:
        connection.request('POST', '/v1/responses', body=body,
                           headers={'Host': f'{authority}:{port}', 'Connection': 'close',
                                    'Content-Type': 'application/json', 'Accept': 'application/json'})
        result = connection.getresponse()
        if result.status != 200:
            raise Halt(f'Responses HTTP {result.status}')
        data = result.read(2**20 + 1)
        if len(data) > 2**20:
            raise Halt('response exceeds byte boundary')
        return json.loads(data)
    finally:
        connection.close()


def timed_post(body):
    # A child process gives the entire HTTP request a hard 120s wall deadline,
    # even if a peer continuously sends data just inside a socket idle timeout.
    try:
        process = subprocess.run([sys.executable, '-B', str(Path(__file__).resolve()), '--http-child'],
                                 input=body, capture_output=True, check=True, timeout=120)
        return json.loads(process.stdout)
    except (subprocess.SubprocessError, ValueError) as exc:
        raise Halt('fixed HTTP transport failed or reached its deadline') from exc


def usage(reply):
    data = reply.get('usage') or {}
    inp, out, total = (data.get(key) for key in ('input_tokens', 'output_tokens', 'total_tokens'))
    details = data.get('output_tokens_details')
    reasoning = details.get('reasoning_tokens') if isinstance(details, dict) else None
    if (not all(type(n) is int and n >= 0 for n in (inp, out, total)) or inp+out != total
            or (reasoning is not None and (type(reasoning) is not int or not 0 <= reasoning <= out))):
        raise Halt('usage unavailable or inconsistent')
    return dict(input=inp, output=out, total=total, reasoning=reasoning)


def verified_wire(request):
    wire = request['wire'].encode()
    data = json.loads(wire)
    if (request['sha'] != hashlib.sha256(wire).hexdigest() or data.get('model') != MODEL
            or data.get('max_output_tokens') != 3000 or data.get('store') is not False
            or data.get('stream') is not False or data.get('truncation') != 'disabled'
            or data.get('service_tier') != 'default'
            or set(data) != {'input','model','max_output_tokens','store','stream','truncation','service_tier'}):
        raise Halt('wire differs from the approved generation shape')
    messages = data['input']
    if (not isinstance(messages, list) or len(messages) != 2
            or [message.get('role') for message in messages] != ['system', 'user']
            or any(not isinstance(m.get('content'), str) for m in messages)):
        raise Halt('invalid message sequence')
    user = json.loads(messages[1]['content'])
    if (set(user) != {'name','soul','world','place','currentActivity','participants',
                      'experiences','ownDecision'}
            or (user['ownDecision'] is None) != (request['purpose']=='decision-v5')):
        raise Halt('wire data does not match its purpose')
    return wire


def reviewer_clip(ident, events):
    return public_clip(dict(id=ident, status='completed', turns=events))


def run_branch(exe, fixture, scene, output, gate, monitor, send, clock):
    command = subprocess.Popen([str(exe)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.DEVNULL, encoding='utf-8', errors='strict')
    messages = queue.Queue()

    def receive():
        try:
            for line in command.stdout:
                messages.put(line)
        finally:
            messages.put(None)

    worker = threading.Thread(target=receive, daemon=True)
    worker.start()
    turns, events = 0, []
    try:
        command.stdin.write(json.dumps(fixture, ensure_ascii=False)+'\n')
        command.stdin.flush()
        gate.open_turn(scene, ('record', 'partner'))
        while True:
            try:
                message = messages.get(timeout=15)
            except queue.Empty as exc:
                raise Halt('semantic subprocess stalled') from exc
            if message is None:
                raise Halt('semantic subprocess exited without a terminal record')
            item = json.loads(message)
            if item['kind'] == 'request':
                wire = verified_wire(item)
                ticket = str(uuid.uuid4())
                purpose = PURPOSES.get(item['purpose'])
                if purpose is None:
                    raise Halt('unapproved prompt version')
                before = monitor.before()
                gate.begin(ticket, purpose, item['actor'], now=clock())
                started = datetime.now(timezone.utc).isoformat(timespec='milliseconds')
                save(output/f'{ticket}-intent.json', dict(id=ticket, sha=item['sha'], at=started,
                     purpose=item['purpose'], actor=item['actor'], monitor=before))
                mark = monotonic()
                reply = send(wire)
                duration = monotonic()-mark
                values = usage(reply)
                save(output/f'{ticket}-usage.json', dict(usage=values, model=reply.get('model'),
                     status=reply.get('status'), response_id=reply.get('id'), seconds=duration))
                proof = monitor.after(before, ticket, started, values)
                save(output/f'{ticket}-terminal.json', proof)
                gate.complete(ticket, tokens=values['total'], settled=True, server_clear=True,
                              contract=reply.get('model') == MODEL and reply.get('status') == 'completed')
                command.stdin.write(json.dumps(reply, ensure_ascii=False)+'\n')
                command.stdin.flush()
            elif item['kind'] == 'speaker':
                gate.select_speaker(item['actor'])
            elif item['kind'] == 'committed':
                gate.close_turn()
                turns += 1
                save(output/f'turn-{turns}.json', item['events'])
                events.extend(item['events'])
                if turns < fixture['turns']:
                    gate.open_turn(scene, ('record', 'partner'))
            elif item['kind'] == 'done' and turns == fixture['turns']:
                return events
            else:
                raise Halt('product semantic contract or subprocess sequence rejected')
    finally:
        if command.poll() is None:
            command.kill()
        command.wait(timeout=5)
        command.stdin.close()
        worker.join(timeout=5)
        command.stdout.close()


class LiveMonitor:
    def __init__(self, source):
        sys.path.insert(0, str(source/OBSERVER))
        import guard
        self.guard = guard
        self.known = {}
        path = source/'p3e-3a/pilot-707e-readiness-02/runtime-readonly.json'
        self.prior = json.loads(path.read_text(encoding='utf-8-sig'))

    def before(self):
        guard = self.guard
        deploy = guard.server.deployment()
        if (not deploy['running'] or any(deploy[k] != self.prior[k] for k in
                                        ('image_id','started','args','flags'))):
            raise Halt('deployment differs')
        observed = guard.observe('45s')
        if not guard.idle_window(observed, self.known) or guard.stable_counter(observed['completed']) is None:
            raise Halt('707e busy or unknown observation')
        return observed

    def after(self, before, ticket, started, values):
        guard = self.guard
        observed = guard.observe(started)
        status, event = guard.classify_completion(observed, self.known, ticket, started,
                                                  values['input'], values['output'],
                                                  before['completed'], 1)
        if status != 'confirmed_eligible' or event is None:
            raise Halt(f'unconfirmed completion: {status}')
        self.known[ticket] = event
        return dict(observed=observed, event=event)


def capsule(root, row, expected, view, definitions, soul):
    scene, condition = row['scene'], row['condition']
    file = root / f'{scene}-{condition}' / 'offline-input.sqlite'
    with sqlite3.connect(file.as_uri()+'?mode=ro', uri=True) as db:
        body, sha = db.execute('SELECT body, sha256 FROM fixed_input WHERE id=1').fetchone()
    item = json.loads(body)
    if (hashlib.sha256(body).hexdigest() != sha
            or any(item[k] != row[k] for k in ('scene','condition','execution_order'))
            or item['memory'] != expected[condition] or item['opening'] != view['opening']
            or item['partner'] != view['participants'][1]
            or item['partner_soul'] != PARTNER_SOUL[view['participants'][1]]
            or any(item[k] != definitions[k] for k in ('world','place')) or item['soul'] != soul
            or item['turns'] != (1 if scene[0] == 'F' else 2)):
        raise Halt('fixed input capsule mismatch')
    item['seed'] = int.from_bytes(hashlib.sha256(scene.encode()).digest()[:8])
    return item


def review_packet(path, views, done):
    rows = ['# 観察体験評価', '', '架空の岬町の公民館。記録係と相手役の発言と公開行動を評価してください。', '',
            '自然さ、人物像と関係、忘却への対処、新鮮さ、続きを見たいかを1〜5または判断不能で記録し、理由を添えてください。']
    for scene in views:
        rows += ['', f"## {scene['scene']}　{scene['place']}", '',
                 f"参加者　{'・'.join(scene['participants'])}", '',
                 f"開始時の発言　「{scene['opening']}」"]
        for template in scene['clips']:
            clip = done.get(template['id'])
            rows += ['', f"### {template['id']}", '']
            if clip is None:
                rows += ['会話・行動ログ　未取得']
            else:
                for event in clip['turns']:
                    if event['kind'] == 'silence':
                        rows += ['- 沈黙']
                    else:
                        text = re.sub(r'[\r\n]+', ' ', event['text']).replace('\\', '\\\\')
                        text = re.sub(r'([<>\[\]<>*_\x60])', r'\\\1', text)
                        name = event['speaker']
                        rows += [f"- {name}　{text}"]
            rows += ['', '評価・自由記述', '']
    with path.open('x', encoding='utf-8') as file:
        file.write('\n'.join(rows))


def execute(args):
    source, output = args.source.resolve(), args.output.resolve()
    if (output.parent != source or not re.fullmatch(r'p3e-3b-observation-direct-\d+', output.name)
            or not (output/'integrity-before.json').is_file()):
        raise Halt('unrecognized isolation output')
    planning = source/'p3e-3b-observation-planning-01'
    original = source/'p3e-3b-observation-execution-01/organizer-only'
    if (original/'e11-c1-isolated.marker').read_bytes() != b'E11-C1\n':
        raise Halt('missing previous isolation boundary')
    template = planning/'packet-template'
    mapping = json.loads(read_fixed(template/'organizer-only/mapping-template.json', MAPPING))
    views = json.loads(read_fixed(template/'reviewer-facing/reviewer-1-pending.json', REVIEW))
    by_scene = {x['scene']:x for x in views}
    states = validated_states(source, planning)
    definitions = json.loads(read_fixed(source/'p3e-3b-pressure-386-01/background.json', BACKGROUND))
    soul = read_fixed(BASE.parent/'memory-traits-phase3e3a/fixtures/T14.md', SOUL).decode()
    fixtures = [capsule(original, row, states, by_scene[row['scene']], definitions, soul) for row in mapping]
    monitor, gate = LiveMonitor(source), Gate()
    organizer, review = output/'organizer-only', output/'reviewer-facing'
    organizer.mkdir()
    review.mkdir()
    start = monotonic()
    done = {}
    error = None
    try:
        for index, (row, fixture) in enumerate(zip(mapping, fixtures, strict=True)):
            if index == 3:
                gate.release_stage_two(wire_verified=True, settlement_verified=True, server_clear=True)
            trial = organizer/f"branch-{row['execution_order']:02}"
            trial.mkdir()
            events = run_branch(args.exe.resolve(), fixture, row['scene'], trial, gate,
                                monitor, timed_post, lambda: monotonic()-start)
            done[row['clip']] = reviewer_clip(row['clip'], events)
    except Exception as exc:
        error = f'{type(exc).__name__}: {exc}' if isinstance(exc, Halt) else type(exc).__name__
    finally:
        review_packet(review/'観察体験評価.md', views, done)
        save(organizer/'summary.json', dict(error=error, calls=gate.calls, turns=gate.turns,
             tokens=gate.tokens, pending=gate.flight is not None, clips=len(done), elapsed=monotonic()-start))
    print(f'{gate.calls} requests; {gate.turns} complete turns; {len(done)} complete clips')
    return 2 if error else 0


if __name__ == '__main__':
    if sys.argv[1:] == ['--http-child']:
        raw = sys.stdin.buffer.read(2**20+1)
        if len(raw) > 2**20:
            raise SystemExit(2)
        print(json.dumps(post(raw)))
    else:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument('source', type=Path)
        parser.add_argument('output', type=Path)
        parser.add_argument('exe', type=Path)
        parser.add_argument('--approved-e11-c1', action='store_true', required=True)
        raise SystemExit(execute(parser.parse_args()))
