"""Bounded feasibility models; deliberately excludes complete product behavior."""
import hashlib
import io
import sqlite3
import zipfile

def next_start(started, completed, interval):
    return max(started+interval,completed)

def compression_plan(turns, fixed, raw, output, context):
    if min(turns,fixed,raw,output,context)<0: raise ValueError('negative capacity')
    if fixed+output>=context: return 'configuration-blocked',0
    if turns>=100 or fixed+raw+output>context:
        if turns==0: return 'configuration-blocked',0
        return 'compact',max(1,(turns*20+99)//100)
    return 'ready',0

def commit_head(db, attempt, expected_revision):
    with db:
        body=db.execute('SELECT body FROM staging WHERE attempt=?',(attempt,)).fetchone()
        if not body or not body[0]: return False
        result=db.execute('UPDATE memory SET head=?,revision=revision+1 '
                          'WHERE id=1 AND revision=? AND selected_attempt=?',
                          (body[0],expected_revision,attempt))
        return result.rowcount==1

def next_stage(before_bytes, after_bytes, depth, calls):
    if depth>=16 or calls>=128: return 'stop-limit'
    if after_bytes>=before_bytes: return 'stop-no-progress'
    return 'continue'

def reserve(db, op, amounts):
    try:
        with db:
            db.execute('INSERT INTO ops(id) VALUES(?)',(op,))
            for account, amount in amounts.items():
                if amount < 0: raise ValueError('negative reservation')
                updated=db.execute('UPDATE accounts SET balance=balance-? WHERE id=? AND balance>=?',
                                   (amount,account,amount))
                if updated.rowcount!=1: raise ValueError('insufficient')
                db.execute('INSERT INTO holds VALUES(?,?,?,NULL)',(op,account,amount))
        return True
    except (ValueError,sqlite3.IntegrityError): return False

def settle(db, op, account, actual):
    if actual<0: raise ValueError('negative actual')
    with db:
        hold=db.execute('SELECT amount,actual FROM holds WHERE op=? AND account=?',(op,account)).fetchone()
        if hold is None: raise ValueError('missing hold')
        if hold[1] is not None:
            if hold[1]!=actual: raise ValueError('correction requires new evidence revision')
            return
        db.execute('UPDATE holds SET actual=? WHERE op=? AND account=?',(actual,op,account))
        db.execute('UPDATE accounts SET balance=balance+? WHERE id=?',(hold[0]-actual,account))

def fragments(text, limit):
    if limit<4: raise ValueError('limit smaller than UTF-8 scalar')
    result=[]; part=''
    for scalar in text:
        if len((part+scalar).encode())>limit:
            result.append(part); part=''
        part+=scalar
    if part: result.append(part)
    return result

def publish(state, attempt, summary):
    if attempt!=state['attempt'] or state.get('committed') or not summary: return False
    if len(summary.encode())>=len(state['source'].encode()): return False
    state.update(head=summary,committed=True)
    return True

def validate_zip(raw, manifest):
    try:
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            entries=z.infolist()
            if len(entries)>100 or sum(e.file_size for e in entries)>1000000: return False
            names=[e.filename for e in entries]
            if len(names)!=len(set(names)) or set(names)!=set(manifest): return False
            for e in entries:
                name=e.filename
                if name.startswith('/') or '\\' in name or ':' in name or '..' in name.split('/'): return False
                if e.flag_bits&1 or (e.external_attr>>16)&0o170000==0o120000: return False
                if e.file_size>max(1,e.compress_size)*100: return False
                if hashlib.sha256(z.read(e)).hexdigest()!=manifest[name]: return False
        return True
    except (ValueError,zipfile.BadZipFile,RuntimeError): return False

def permitted(lifecycle, path, guarded):
    return not guarded or path in ('view','export','usage_query_non_inference')

def apply(state, seen, command, target, expected):
    if command in seen: return True
    if state[target]!=expected: return False
    state[target]+=1; seen.add(command)
    return True
