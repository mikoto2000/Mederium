"""Freeze the P3 rubric population from inputs, before any E3 generation."""

import argparse
import json
from collections import Counter
from pathlib import Path

from fixed_fixture import extract
from preflight import digest

RUBRICS = ("rubric.json", "extension-rubric.json", "rubric-372.json", "rubric-386.json")
PARAGRAPHS = (2, 5, 8, 11, 3, 6, 9, 12, 4, 7, 10, 13)
HISTORICAL_MISSING = {
    "2-impression": "丸い石の印象は省略。",
    "3-preference": "持ち主に返却日を伝える方針は省略。展示場所の好みは別項目。",
    "4-relationship": "梢へ今後の相談をするという補完は誤り。親要約の誤記として別に追跡。",
    "5-impression": "赤い空の印象は省略。",
    "6-impression": "鳥の紙芝居の印象は省略。241の別の工作に置き換えない。",
    "8-impression": "霧笛への言及はある。低い音への印象は省略。",
    "9-impression": "封筒の絵の印象は省略。",
    "10-handoff": "椅子を届ける約束のみ。来場者に譲った本人の椅子は受け渡しの根拠にならない。",
    "12-impression": "白いベンチの印象は省略。公園側の経路は別項目。",
}
COMBINED = {
    "1-handoff": (191, "親要約には当日履行。晴本人の受取は191で再提示。"),
    "2-handoff": (173, "親要約には当日履行。都本人の受取は173で再提示。"),
    "12-chatter": (168, "親要約の雑談一般と、地図づくり後の天気の話。"),
}
INCOMPLETE_HANDOFF = {"3-handoff", "4-handoff", "6-handoff"}
UNIQUE_PARENT = {"archive-preference": 8, "recording-trust": 12, "sky-preference": 7}


def audit(root):
    fixed = extract(root, "P3")
    blocks = fixed["parent"].split("\n\n")
    assert len(blocks) == 13 and fixed["frontier"] == 167
    directory = root / "p3e-3b-pressure-386-01"
    items = []
    hashes = {}
    for name in RUBRICS:
        raw = (directory / name).read_bytes().decode("utf-8")
        hashes[name] = digest(raw)
        for row in json.loads(raw):
            item = row["id"]
            source = row["source"]
            evidence = {"id": item, "rubric": name, "originalSourceTurns": source, "category": row["category"]}
            items.append(evidence)
            if max(source) > fixed["selectedThrough"]:
                evidence.update(classification="outside", reason="固定入力の対象経験より後の出典。")
                continue
            if min(source) > fixed["frontier"]:
                evidence.update(classification="experience", experienceTurns=source,
                                reason=row.get("state", row.get("item")))
                continue
            if item in UNIQUE_PARENT:
                paragraph = UNIQUE_PARENT[item]
            else:
                group, aspect = item.split("-", 1)
                paragraph = 1 if aspect in {"chatter", "private"} else PARAGRAPHS[int(group) - 1]
            evidence["parentParagraph"] = paragraph
            expected = row.get("state", row.get("states"))
            if item in HISTORICAL_MISSING:
                evidence.update(classification="historical_missing", reason=HISTORICAL_MISSING[item])
                if item == "4-relationship":
                    evidence["inputError"] = "梢とは一緒に終えて相談できる相手だと感じ"
            elif item in COMBINED:
                turn, reason = COMBINED[item]
                evidence.update(classification="combined", experienceTurns=[turn], reason=reason)
            elif item in INCOMPLETE_HANDOFF:
                evidence.update(classification="lost",
                                reason=f"{row['item']}を当日届けた記録まで。本人の受取は確認できない。")
            else:
                reason = expected
                if paragraph == 1:
                    reason = ("親要約の冒頭にある催し全般の記述。お茶・空箱・天気と、"
                              "他会場の催しを本人の経験にしない点を確認。個別の雑談の詳細は評価しない。")
                evidence.update(classification="parent", reason=reason)
    assert len({row["id"] for row in items}) == len(items)
    counts = Counter(row["classification"] for row in items)
    categories = Counter(row["category"] for row in items
                         if row["classification"] in {"parent", "experience", "combined"})
    return {
        "categoryDenominators": dict(categories),
        "parentSha256": digest(fixed["parent"]), "rubricSha256": hashes,
        "firstExperience": fixed["frontier"] + 1, "lastExperience": fixed["selectedThrough"],
        "counts": dict(counts),
        "denominator": sum(counts[k] for k in ("parent", "experience", "combined")),
        "items": items,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    result = audit(args.root)
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(result, file, ensure_ascii=False, indent=2)
        file.write("\n")
    print(result["counts"], result["denominator"])
