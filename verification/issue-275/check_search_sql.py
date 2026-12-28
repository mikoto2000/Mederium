"""Exercise the product SQL and migrations on a disposable, synthetic database."""

from contextlib import closing
import json
import re
import sqlite3
import statistics
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "crates/mederium-desktop"
SOURCE = (ROOT / "src/resource_player/history.rs").read_text(encoding="utf-8-sig")
PUBLIC_ROWS = re.search(r'macro_rules! public_rows.*?"([^"]+)"', SOURCE, re.S)[1]
BASE = 9_007_199_254_740_993
SCOPE = ("world", "place")


def product_query(name):
    arguments = re.search(rf'const {name}: &str = concat!\((.*?)\);', SOURCE, re.S)[1]
    parts = re.findall(r'"([^"]*)"|(public_rows!\(\))', arguments)
    return "".join(PUBLIC_ROWS if shared else literal for literal, shared in parts)


SEARCH = product_query("SEARCH_PAGE")
BEFORE = product_query("CONTEXT_BEFORE")
FOLLOWING = product_query("CONTEXT_FROM_TARGET")
OPTIONS = product_query("RESIDENT_OPTIONS")
CURSOR_EXISTS = product_query("CURSOR_EXISTS")


def connect(path):
    conn = sqlite3.connect(path)
    conn.execute("PRAGMA foreign_keys=ON")
    return conn


def fixture(conn, count):
    ledger = (ROOT / "src/resource_ledger.rs").read_text(encoding="utf-8-sig")
    for name in re.findall(r'include_str!\("\.\./schema/(resources_\d+.sql)"\)', ledger):
        migration = (ROOT / "schema" / name).read_text(encoding="utf-8-sig")
        conn.executescript("BEGIN;\n" + migration + "\nCOMMIT;")
    conn.executescript("""
        INSERT INTO worlds VALUES('world',1,1,json_object('name','同名'));
        INSERT INTO worlds VALUES('other-world',1,NULL,json_object('name','同名'));
        INSERT INTO places VALUES('place',1,'world',json_object('name','同名'));
        INSERT INTO places VALUES('other-place',1,'world',json_object('name','同名'));
        INSERT INTO places VALUES('foreign-place',1,'other-world',json_object('name','同名'));
        INSERT INTO agents VALUES('resident',1,'world',NULL,json_object('name','アリス'));
        INSERT INTO agents VALUES('moved',1,'world',NULL,json_object('name','アリス'));
        INSERT INTO agents VALUES('new',1,'world',NULL,json_object('name','新人'));
        INSERT INTO agents VALUES('foreign-resident',1,'other-world',NULL,json_object('name','アリス'));
        INSERT INTO memberships VALUES('resident',1,1),('moved',1,1),('new',1,1),('foreign-resident',1,1);
        UPDATE resident_placements SET place_id='other-place' WHERE agent_id='moved';
        INSERT INTO management_receipts VALUES('queued-scene','queued-scene');
        INSERT INTO publication_pending(command_id,kind,text)
        VALUES('queued-scene','SceneIntroduced','窓辺の情景%_ 公開待ち');
        INSERT INTO publication_places
        SELECT sequence,'place' FROM publication_pending WHERE command_id='queued-scene';
    """)
    conn.executemany(
        "INSERT INTO simulation_turns(id,number,snapshot,participant_ids,outcome) "
        "VALUES(?,?,json_object('worldId',?,'placeId',?),'[]',?)",
        [
            (str(n), n, *SCOPE, "silent" if n in (4, 5) else "spoken")
            for n in range(1, count + 1)
        ] + [
            ("other", count + 1, "world", "other-place", "spoken"),
            ("foreign", count + 2, "other-world", "foreign-place", "spoken"),
            ("failed", count + 3, *SCOPE, "failed"),
        ],
    )
    events = [
        (BASE, "1", "moved", "Place", "UtterancePublished",
         {"text": "初めてのお茶%_", "speaker": "昔の名前", "private": "PRIVATE_CONTENT"}),
        (BASE + 1, "1", "moved", "Place", "ActivityChanged",
         {"currentActivity": "お茶%_を用意", "private": "PRIVATE_CONTENT"}),
        (BASE + 2, "2", "resident", "Place", "AgentJoined", {"text": "お茶%_に参加"}),
        (BASE + 3, "3", "moved", "Place", "AgentLeft", {"text": "お茶%_から退出"}),
        (BASE + 4, "4", None, "Place", "SilenceRecorded", {"text": "PRIVATE_CONTENT"}),
        (BASE + 5, "5", None, "Place", "SilenceRecorded", {}),
        (BASE + 6, "other", "moved", "Place", "UtterancePublished", {"text": "お茶%_ 別場"}),
        (BASE + 7, "foreign", "foreign-resident", "Place", "UtterancePublished", {"text": "お茶%_ 別世界"}),
        (BASE + 8, "failed", None, "Place", "SilenceRecorded", {"text": "PRIVATE_CONTENT"}),
        (BASE + 9, "failed", "resident", "Place", "ActivityChanged", {"currentActivity": "PRIVATE_CONTENT"}),
        (BASE + 10, "1", "resident", "Self", "AgentLeft", {"text": "PRIVATE_CONTENT"}),
        (BASE + 11, "1", "resident", "Management", "ThemeIntroduced", {"text": "PRIVATE_CONTENT"}),
        (BASE + 12, "1", None, "Place", "FutureKind", {"text": "PRIVATE_CONTENT"}),
        (BASE + 13, "1", None, "Place", "ThemeReceived", {"text": "PRIVATE_CONTENT"}),
        (BASE + 14, "1", None, "Place", "ThemeIntroduced", {"text": "公開テーマ", "speaker": "PRIVATE_CONTENT"}),
        (BASE + 15, "6", "resident", "Place", "UtterancePublished", {"text": "お茶XX、慣れた場所"}),
        (BASE + 16, "6", "resident", "Place", "SceneIntroduced",
         {"text": "窓辺の情景%_ 霧", "speaker": "PRIVATE_CONTENT", "reason": "PRIVATE_CONTENT"}),
        (BASE + 17, "other", None, "Place", "SceneIntroduced", {"text": "窓辺の情景%_ 別場"}),
        (BASE + 18, "foreign", None, "Place", "SceneIntroduced", {"text": "窓辺の情景%_ 別世界"}),
        (BASE + 19, "failed", None, "Place", "SceneIntroduced", {"text": "窓辺の情景%_ 失敗"}),
        (BASE + 20, "6", None, "Self", "SceneIntroduced", {"text": "窓辺の情景%_ 非公開"}),
        (BASE + 21, "6", None, "Management", "SceneIntroduced", {"text": "窓辺の情景%_ 管理"}),
        (BASE + 22, "6", None, "Place", "SceneIntroduced", {"text": {"private": "PRIVATE_CONTENT"}}),
        (BASE + 23, "6", "resident", "Place", "ActivityChanged",
         {"text": "採集時のミナ: 同じ鉢に水をやる", "currentActivity": "同じ鉢に水をやる",
          "speaker": "PRIVATE_CONTENT", "reason": "PRIVATE_CONTENT"}),
        (BASE + 24, "6", "moved", "Place", "ActivityChanged",
         {"text": "採集時のユイ: 同じ鉢に水をやる", "currentActivity": "同じ鉢に水をやる"}),
    ]
    events += [
        (BASE + n * 4, str(n), "resident", "Place", "UtterancePublished",
         {"text": "定期記録 " + "庭でお茶を楽しんでいます。" * 8, "speaker": "アリス"})
        for n in range(7, count + 1)
    ]
    events += [
        (BASE + n * 4 + 1, str(n), "resident", "Self", "Decision",
         {"text": "定期記録", "reason": "PRIVATE_CONTENT"})
        for n in range(7, count + 1)
    ]
    conn.executemany(
        "INSERT INTO simulation_events VALUES(?,?,?,?,?,?,?)",
        [(seq, f"event-{seq}", turn, agent, visibility, kind, json.dumps(payload, ensure_ascii=False))
         for seq, turn, agent, visibility, kind, payload in events],
    )
    conn.commit()


def values(keyword, *, agent=None, first=None, last=None, before=None):
    return (*SCOPE, before, keyword, agent, first, last, 51)


def measure(conn, label, binds):
    samples = []
    for _ in range(15):
        started = time.perf_counter()
        rows = conn.execute(SEARCH, binds).fetchall()
        samples.append((time.perf_counter() - started) * 1000)
    page = [
        dict(sequenceKey=str(seq), turnNumber=position, kind=kind,
             text=text, speaker=speaker, speakerId=subject)
        for seq, position, kind, text, speaker, subject in rows[:50]
    ]
    size = len(json.dumps(page, ensure_ascii=False, separators=(",", ":")).encode())
    print(f"{label}: rows={len(page)} bytes={size} "
          f"median={statistics.median(samples):.2f} ms p95={max(samples):.2f} ms")


def verify(conn, count):
    readonly = conn.total_changes
    assert not conn.execute(SEARCH, values("PRIVATE_CONTENT")).fetchall()
    assert not conn.execute(SEARCH, ("other-world", "foreign-place", *values("お茶%_")[2:])).fetchall()
    assert not conn.execute(SEARCH, ("world", "other-place", *values("お茶%_")[2:])).fetchall()
    assert [r[0] for r in conn.execute(SEARCH, values("お茶%_"))] == [
        BASE + 3, BASE + 2, BASE + 1, BASE
    ]
    assert [r[0] for r in conn.execute(SEARCH, values("お茶%_", agent="moved", first=1, last=1))] == [
        BASE + 1, BASE,
    ]
    assert [r[0] for r in conn.execute(SEARCH, values("昔の名前"))] == [BASE]
    assert dict(conn.execute(OPTIONS, SCOPE)) == {"resident": "アリス", "moved": "アリス", "new": "新人"}
    assert [r[0] for r in conn.execute(SEARCH, values("場は静かだった。"))] == [BASE + 5, BASE + 4]

    following = conn.execute(FOLLOWING, (*SCOPE, BASE + 5, 26)).fetchall()
    preceding = conn.execute(BEFORE, (*SCOPE, BASE + 5, 26)).fetchall()
    assert len(following) == 26 and following[0][0] == BASE + 5
    assert [r[0] for r in preceding] == [BASE + n for n in range(4, -1, -1)]
    assert "PRIVATE_CONTENT" not in str(following + preceding)

    scene = (BASE + 16, 6, "SceneIntroduced", "窓辺の情景%_ 霧", None, None)
    assert conn.execute(SEARCH, values("窓辺の情景%_", first=6, last=6)).fetchall() == [scene]
    assert conn.execute(SEARCH, values("窓辺の情景%_")).fetchall() == [scene]
    assert not conn.execute(SEARCH, values("窓辺の情景%_", agent="resident")).fetchall()
    assert not conn.execute(SEARCH, values("窓辺の情景%_", last=5)).fetchall()
    scene_following = conn.execute(FOLLOWING, (*SCOPE, scene[0], 26)).fetchall()
    assert scene_following[0] == scene
    assert not any(row[2] == "SceneIntroduced" for row in scene_following[1:])
    assert conn.execute(BEFORE, (*SCOPE, scene[0], 26)).fetchone()[0] == BASE + 15
    hidden_scene = conn.execute(FOLLOWING, (*SCOPE, BASE + 17, 26)).fetchone()
    assert hidden_scene[0] > BASE + 22
    assert conn.execute(CURSOR_EXISTS, (*SCOPE, scene[0])).fetchone() == (1,)
    assert conn.execute(CURSOR_EXISTS, (*SCOPE, BASE + 17)).fetchone() == (0,)
    # The same keyword is present in the durable queue but yielded only the published row.
    assert conn.execute(
        "SELECT text FROM selected_publication_pending WHERE kind='SceneIntroduced'"
    ).fetchone() == ("窓辺の情景%_ 公開待ち",)

    mina = (BASE + 23, 6, "ActivityChanged", "採集時のミナ: 同じ鉢に水をやる", None, "resident")
    yui = (BASE + 24, 6, "ActivityChanged", "採集時のユイ: 同じ鉢に水をやる", None, "moved")
    assert conn.execute(SEARCH, values("採集時のミナ")).fetchall() == [mina]
    assert conn.execute(SEARCH, values("同じ鉢に水をやる")).fetchall() == [yui, mina]
    assert conn.execute(SEARCH, values("同じ鉢に水をやる", agent="resident")).fetchall() == [mina]
    assert conn.execute(FOLLOWING, (*SCOPE, mina[0], 26)).fetchmany(2) == [mina, yui]
    assert conn.execute(FOLLOWING, (*SCOPE, BASE + 1, 26)).fetchone()[3] == "お茶%_を用意"

    first = conn.execute(SEARCH, values("定期記録")).fetchall()
    second = conn.execute(SEARCH, values("定期記録", before=first[49][0])).fetchall()
    assert len(first) == len(second) == 51
    assert first[50][0] == second[0][0] and first[0][0] == BASE + count * 4
    assert readonly == conn.total_changes

    for case, binds in [
        ("oldest match", values("初めてのお茶%_")),
        ("no match", values("存在しない文言")),
        ("page 1", values("定期記録")),
        ("page 2", values("定期記録", before=first[49][0])),
    ]:
        measure(conn, case, binds)
    print("QUERY PLAN:", [r[3] for r in conn.execute(
        "EXPLAIN QUERY PLAN " + SEARCH, values("存在しない文言")
    )])


if __name__ == "__main__":
    print(f"SQLite {sqlite3.sqlite_version}")
    scratch = ROOT.parents[1] / ".workflow-state"
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mederium-search-", dir=scratch) as temp:
        for count in (2_000, 20_000):
            print(f"{count} turns")
            path = Path(temp) / f"{count}.db"
            with closing(connect(path)) as conn:
                fixture(conn, count)
            with closing(connect(path)) as conn:
                verify(conn, count)
    print("PASS: literal search, scope, public projection, scene context, pagination and reopen")
