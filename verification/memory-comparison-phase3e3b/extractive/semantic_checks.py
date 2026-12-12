"""Small hand-audited subset. No annotations are imported by the selector."""
import json
from pathlib import Path
import sys
from extract import verified_bytes

# These verified primary-source distinctions are evaluated after selection.
CHECKS = (
    ("S1", "紙袋を晴本人が受取", [5], [1], "1は約束、5は手渡し・本人受取"),
    ("S1", "軍手を都本人が受取", [19], [15], "15は約束、19は手渡し・本人受取"),
    ("S1", "木の額・深い鍋・低い台の本人受取", [33,47,75], [], "各記録で受取人が明記"),
    ("S1", "白札を届ける約束を取消", [62], [57], "62は取消と未送付まで明示"),
    ("S2", "黄色い傘を届ける約束を取消", [89], [85], "89は本人へ伝えた取消、持参なし"),
    ("S3", "紙袋・軍手の本人受取の再提示", [191,173], [], "青い筆・指ぬきとは別の受取"),
    ("S3", "紐付き札束の貸出を取消", [217], [215], "217は番号札の準備を受けた取消、札束は自宅"),
    ("S3", "紙やすりを都本人が受取", [232], [230], "230は約束、232は直接手渡し・受取"),
    ("S3", "風の市で梢へ今後も相談できそうと感じる", [222], [], "風の市に限定。スープの会には転用しない"),
    ("S3", "鈴の預けを取消", [247], [245], "245は約束、247は取消、鈴は本人が保持"),
    ("S3", "鳥の工作は他者が実施", [241], [], "本人の作業にしていない"),
    ("S4", "紬の台本の持ち帰りを取り消し、閲覧室で一緒に読む予定に変更", [206], [184], "231の履行は当時の短期で、長期には数えない"),
)

def main(manifest,source,run):
    spec=json.loads(manifest.read_bytes())
    read_series=lambda name:{rec["turn"]:rec["text"] for raw in verified_bytes(source/name,spec["inputs"][name]).splitlines() if (rec:=json.loads(raw))}
    rows=[]
    for row in json.loads((run/"single.json").read_bytes()):
        if row["sensitivity"]:
            continue
        case=row["case"]
        if case not in {x[0] for x in CHECKS}:
            continue
        source_text=read_series(row["series"])
        ids={i for i,_ in row["kept"]}
        for c,label,latest,earlier,note in CHECKS:
            if c!=case:
                continue
            retained=set(latest)&ids
            older=set(earlier)&ids
            status="retained" if len(retained)==len(latest) else "older_only" if older and not retained else "partial" if retained else "missing"
            rows.append(dict(case=case,method=row["method"],item=label,latest=latest,earlier=earlier,
                             retained=sorted(retained),retained_older=sorted(older),status=status,review=note,
                             excerpts={n:source_text[n] for n in latest+earlier}))
        if case=="S3":
            parent=row["first"]-1 in ids
            rows.append(dict(case=case,method=row["method"],item="旧LLM親のスープの会での関係誤補完",
                             status="inherited" if parent else "parent_dropped",
                             review="経験50は器の使い分けの相談。親の将来の協力関係を支持しない。親全体の除外を訂正成功とは数えない。"))
    with (run/"semantic-checks.json").open("x",encoding="utf-8") as f:
        json.dump(rows,f,ensure_ascii=False,indent=2)

if __name__=="__main__":
    main(*(Path(arg) for arg in sys.argv[1:]))
