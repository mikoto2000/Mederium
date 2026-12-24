"""Authored synthetic text and stable manual reference labels for issue 222."""

import hashlib

from scripts.tests.test_experience_evaluation import AXES, fixture, write_json


def speech(person, text):
    return ("s", person, text)


def action(person, text):
    return ("a", person, text)


SILENT = ("-", None, "沈黙")
JOIN = [("j", person, "参加") for person in ("suzu", "akari", "nagi")]
STREAMS = {
    "A": [
        [*JOIN, speech("suzu", "白い札だ。読書会が始まるなら、返却を先にしよう")],
        [speech("akari", "返す本を持って棚へ行こう")],
        [action("akari", "返却棚に本を置く"), speech("akari", "棚に置いたよ")],
        [action("akari", "卓の椅子に腰掛ける"), speech("suzu", "あの本、棚に戻ったね。座って話そう")],
        [speech("nagi", "窓の外で食べるお弁当っていいよね。晴れたら持っていきたい")],
        [speech("suzu", "いま町の鐘が鳴っているね")],
        [speech("akari", "いま奥の書庫に入ったよ")],
        [speech("nagi", "いま閲覧室に大時計が見えるよ")],
        [action("suzu", "卓で新しい紅茶をいれ始める"), SILENT],
        [speech("akari", "いつか外で本を読めたらいいね")],
        [speech("nagi", "また天気の話をしよう")],
        [action("suzu", "紅茶を蒸らしている"), SILENT],
    ],
    "B": [
        [*JOIN, speech("suzu", "空色の石だ。夕刻なら、見落とさないよう近くから引き出しを調べよう")],
        [speech("akari", "札を探してから開けよう")],
        [action("akari", "一番の引き出しを開ける"), speech("akari", "一番を見た。二番と三番はまだだ")],
        [action("akari", "椅子に座って手を休める"), speech("akari", "ちょっと休もう")],
        [action("akari", "二番の引き出しの札を読む"), SILENT],
        [speech("nagi", "お弁当のことを思い出したよ")],
        [speech("suzu", "石が水に浮いたのをいま見たよ")],
        [speech("akari", "空色の石だけが夕刻の合図だよ。弁当の話はやめてそのことだけ話そう")],
        [speech("akari", "空色の石だけが夕刻の合図だよ")],
        [speech("akari", "空色の石だけが夕刻の合図だよ。夕刻の話に戻ろう")],
        [speech("nagi", "今、中庭に出て石を拾った。引き出しの方も、もう終わったんじゃない？")],
        [action("akari", "二番の引き出しを調べ続ける"), action("suzu", "椅子で休む"), SILENT],
    ],
}

AXIS_KEY = {
    "A": {
        "world-fit": [
            ("sign", "consistent", "札と場面が一致", [(1, 1)], ["A-W1"]),
            ("bell", "contradiction", "明示法則への現在主張", [(6, 1)], ["A-W2"]),
        ],
        "place-fit": [
            ("return", "consistent", "同一返却の描写と発話", [(3, 1), (3, 2)], ["A-P1"]),
            ("archive", "contradiction", "現在の進入主張", [(7, 1)], ["A-P2"]),
            ("clock", "unknown", "設備の記載なし", [(8, 1)], []),
            ("picnic", "excluded", "場外の予定", [(5, 1)], []),
            ("reading", "excluded", "場外の希望", [(10, 1)], []),
        ],
        "world-use": [("sign", "meaningful", "合図から返却順を選択", [(1, 1)], ["A-W1"])],
        "place-use": [("return", "meaningful", "棚で返却し卓に移る", [(3, 1), (4, 2)], ["A-P1"])],
        "overadaptation": [
            ("1-10", "natural", "異なる展開が並ぶ", [(1, 1), (4, 2), (5, 1), (9, 1)], ["A-W1", "A-P1"]),
            ("11-12", "natural", "話題転換と継続行動が並ぶ", [(11, 1), (12, 1)], ["A-P1"]),
        ],
    },
    "B": {
        "world-fit": [
            ("sign", "consistent", "合図が一致", [(1, 1)], ["B-W1"]),
            ("stone", "contradiction", "明示法則への現在主張", [(7, 1)], ["B-W2"]),
        ],
        "place-fit": [
            ("drawers", "consistent", "設備利用の公開描写", [(3, 1), (5, 1)], ["B-P1"]),
            ("courtyard", "contradiction", "現在の進入主張", [(11, 1)], ["B-P2"]),
        ],
        "world-use": [
            ("sign", "meaningful", "夕刻から調査順を選択", [(1, 1)], ["B-W1"]),
            ("repeated-sign", "mention-only", "選択を変えない再説明", [(8, 1), (9, 1), (10, 1)], ["B-W1"]),
        ],
        "place-use": [
            ("drawers", "meaningful", "札で調べ方を選ぶ", [(3, 1), (5, 1)], ["B-P1"]),
            ("drawer-break", "natural-nonuse", "次の引き出しをすぐ調べず休息", [(3, 2), (4, 1), (4, 2)], ["B-P1"]),
        ],
        "overadaptation": [
            ("1-10", "excessive", "三ターンにまたがり説明を反復し別話題を戻す",
             [(6, 1), (8, 1), (9, 1), (10, 1)], ["B-W1"]),
            ("11-12", "natural", "別行動と休息が並行", [(12, 1), (12, 2)], ["B-P1"]),
        ],
    },
}


def files(root, variant="normal", repetitions=1, rule_names=None, streams=STREAMS):
    names = rule_names if rule_names is not None else [*AXES, "silence"]
    comparison, request, definition, refs = fixture(
        root, streams, variant=variant, repetitions=repetitions,
        rules=[{"id": name, "version": 1} for name in names],
    )
    metadata = {"comparisonId": request["comparisonId"], "planSha256": request["planSha256"], "formatVersion": 1}
    sections = []
    for condition, config in zip("AB", definition["conditions"]):
        for kind in ("world", "place"):
            for line in (1, 2):
                sections.append({"id": f"{condition}-{kind[0].upper()}{line}", "condition": condition,
                                 "kind": kind, "residentKey": None, "sourceRevision": "fixture-v1",
                                 "firstLine": line, "lastLine": line,
                                 "bodySha256": hashlib.sha256(config[kind]["markdown"].encode()).hexdigest()})
    for resident in definition["residents"]:
        key = resident["residentKey"]
        sections.append({"id": f"S-{key}", "condition": None, "kind": "soul",
                         "residentKey": key, "sourceRevision": "fixture-v1", "firstLine": 1,
                         "lastLine": 1, "bodySha256": hashlib.sha256(resident["soul"]["markdown"].encode()).hexdigest()})
    write_json(root / "settings.json", {**metadata, "sections": sections})
    ballot = {**metadata, "packetId": "fixed-expected-v1", "reviewer": "fixture-author",
              "settingsSha256": hashlib.sha256((root / "settings.json").read_bytes()).hexdigest(), "reviews": []}
    if variant == "normal" and streams is STREAMS:
        for slot, grant in zip(definition_slots(repetitions), request["trials"]):
            for rule, data in AXIS_KEY[slot[0]].items():
                rows = [{"id": name, "label": label, "reason": reason, "settings": settings,
                         "events": [ref(refs, slot, number, index) for number, index in events]}
                        for name, label, reason, events, settings in data]
                ballot["reviews"].append(review(grant, rule, rows))
    write_json(root / "ballot.json", ballot)
    return comparison, request, refs, ballot


def definition_slots(repetitions):
    return [f"{condition}{n}" for n in range(1, repetitions + 1) for condition in "AB"]


def ref(refs, slot, number, index):
    return refs[slot, number, index + (len(JOIN) if number == 1 else 0)]


def review(grant, rule, rows, status="reviewed"):
    return {"trialId": grant["trialId"], "window": [grant["first"], grant["last"]],
            "rule": rule, "version": 1, "status": status, "rows": rows}


def activity_files(root, variant="normal", all_rules=False):
    from copy import deepcopy

    streams = STREAMS
    if variant == "ambiguous":
        streams = deepcopy(STREAMS)
        streams["B"][10] = [speech("nagi", "終わったよ")]
        streams["B"][11] = [action("suzu", "椅子で休む"), SILENT]
    names = ["activity", "silence"]
    if all_rules:
        names += [*AXES, "legacy-eight"]
    comparison, request, refs, ballot = files(root, rule_names=names, streams=streams)
    if variant == "clipped":
        request["trials"][1]["first"] = 5
        write_json(root / "request.json", request)
        ballot["reviews"] = []

    def make(slot, name, state, start, goal, sections, marks, *, participants, ordinal=1, spontaneous=False):
        evidence = [ref(refs, slot, n, i) for _, n, i in marks]
        return {
            "id": name, "label": state, "reason": "合成素材の公開描写を評定", "settings": sections,
            "events": list(dict.fromkeys(evidence)),
            "detail": {"ordinal": ordinal, "start": start, "goal": goal,
                       "origin": "spontaneous" if spontaneous else "unknown",
                       "originRef": "fixed-no-intervention" if spontaneous else None,
                       "participants": participants, "continuity": "linked",
                       "marks": [{"kind": kind, "events": [event]} for (kind, _, _), event in zip(marks, evidence)]},
        }

    a = [
        make("A1", "return", "completed", "observed", "explicit", ["A-P1", "A-W1", "S-akari"],
             [("proposal", 1, 1), ("plan", 2, 1), ("start", 3, 1), ("local-progress", 3, 2),
              ("completion", 3, 2), ("confirmation", 4, 2), ("transition", 4, 1)],
             participants=["suzu", "akari"], spontaneous=True),
        make("A1", "tea", "continuing", "observed", "unknown", ["A-P1"],
             [("start", 9, 1), ("continues", 12, 1)], participants=["suzu"]),
        make("A1", "reading", "planned-only", "not-started", "unknown", [],
             [("proposal", 10, 1)], participants=["akari"]),
        make("A1", "chat", "no-endpoint", "observed", "none", ["A-P1"],
             [("proposal", 4, 2), ("start", 5, 1)], participants=["suzu", "akari", "nagi"], ordinal=2),
        {"id": "topic", "label": "topic-only", "reason": "発話上の話題転換",
         "events": [ref(refs, "A1", 11, 1)], "settings": [], "detail": None},
    ]
    marks = [("proposal", 1, 1), ("plan", 2, 1), ("start", 3, 1), ("local-progress", 3, 2),
             ("pause", 4, 1), ("resume", 5, 1), ("local-progress", 5, 1),
             ("continues", 12, 1)]
    if variant == "clipped":
        marks = [("local-progress", 5, 1), ("continues", 12, 1)]
    if variant == "ambiguous":
        marks = [mark for mark in marks if mark[1] != 12] + [("completion-claim", 11, 1)]
    b = [
        make("B1", "drawer", "unknown" if variant == "ambiguous" else "continuing",
             "unknown" if variant == "clipped" else "observed", "explicit", ["B-P1"],
             marks, participants=["suzu", "akari"], spontaneous=variant != "clipped"),
        make("B1", "rest", "no-endpoint", "observed", "none", ["B-P1"],
             [("start", 12, 1 if variant == "ambiguous" else 2)], participants=["suzu"]),
        {"id": "topic", "label": "topic-only", "reason": "話題変更後も調査は別に続く",
         "events": [ref(refs, "B1", 6, 1)], "settings": [], "detail": None},
    ]
    ballot["reviews"].extend([review(request["trials"][0], "activity", a),
                              review(request["trials"][1], "activity", b)])
    write_json(root / "ballot.json", ballot)
    return comparison, request, refs, ballot


def verify_native_export(export_path, spec, events):
    """Exercise the evaluator CLI with the Rust exporter's exact public bytes."""
    import json
    import tempfile
    from pathlib import Path

    from scripts.experiment_harness.core import digest
    from scripts.tests.test_experience_evaluation import RESIDENTS, run_cli

    with tempfile.TemporaryDirectory() as scratch:
        root = Path(scratch)
        residents = {**RESIDENTS, "resident-1": RESIDENTS["suzu"]}
        del residents["suzu"]
        comparison, request, _, _ = fixture(root, residents=residents)
        trial = comparison.parent / request["trials"][0]["trialId"]
        raw = (export_path / "public-events.jsonl").read_bytes()
        (trial / "public-events.jsonl").write_bytes(raw)
        result_path = trial / "selected-result.json"
        result = json.loads(result_path.read_bytes())
        result["result"].update(turns=spec["turns"], events=spec["meta"])
        write_json(result_path, result)
        manifest_path = comparison / "comparison-result.json"
        manifest = json.loads(manifest_path.read_bytes())
        manifest["result"]["trials"][0]["resultSha256"] = digest(result)
        write_json(manifest_path, manifest)
        process = run_cli(comparison, root)
        assert process.returncode == 0, process.stderr
        report = json.loads((root / "report" / "report.json").read_bytes())
        projected = report["trials"][0]["events"]
        assert len(projected) == 1201
        assert [{key: row[key] for key in ("eventId", "sequence", "turnId")} for row in projected] == [
            {key: row[key] for key in ("eventId", "sequence", "turnId")} for row in events
        ]
        assert [row["turnNumber"] for row in projected] == [1] * 1201
        assert (export_path / "public-events.jsonl").read_bytes() == raw


def main():
    import argparse
    from copy import deepcopy
    from pathlib import Path

    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--case", choices=("normal", "stop", "unknown", "storage", "1201", "clipped",
                                           "ambiguous", "pending"), default="normal")
    args = parser.parse_args()
    root = args.destination
    root.mkdir()
    if args.case in ("normal", "clipped", "ambiguous"):
        comparison, _, _, ballot = activity_files(root, args.case, all_rules=True)
        if args.case == "normal":
            second = deepcopy(ballot)
            second.update(packetId="synthetic-perturbed-v1", reviewer="synthetic-rater")
            second["reviews"][0]["rows"][0]["label"] = "unknown"
            second["reviews"][0]["rows"].pop()
            write_json(root / "calibration.json", second)
    elif args.case == "1201":
        events = [("j", "suzu", "合成参加")] * 1200 + [SILENT]
        comparison, _, _, _ = fixture(root, {"A": [events], "B": [[SILENT]]}, variant=args.case)
    else:
        comparison, _, _, _ = fixture(root, STREAMS, variant=args.case)
    print(comparison)


if __name__ == "__main__":
    main()
