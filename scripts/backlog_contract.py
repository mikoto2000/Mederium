"""Validate the current Markdown ledger, without a second source of statuses."""
from collections import Counter
import re

DECISIONS = {"未決定", "試験採用", "採用", "保留", "不採用"}
STATUSES = {"未着手", "調査中", "設計中", "設計済み", "実装中", "一部実装済み",
            "実装済み", "検証中", "完了", "対応不要", "要確認"}
HEADER = ["IMP ID", "タイトル", "分類", "発生元", "優先度", "採否", "対応状況", "対応フェーズ", "要求", "AC"]
SECTIONS = ["背景・問題", "改善案", "採否・判断根拠", "現在の実装状況",
            "実装・検証の根拠", "残作業・未検証事項", "更新履歴"]


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def validate_backlog(text):
    errors = []
    lines = text.splitlines()
    headers = [i for i, line in enumerate(lines) if line.startswith("| IMP ID |")]
    if len(headers) != 1 or cells(lines[headers[0]]) != HEADER:
        return ["backlog header must define the ten current columns"]
    start = headers[0]
    rows = [(i, cells(line)) for i, line in enumerate(lines)
            if re.match(r"^\| IMP-\d{3} \|", line)]
    if not rows or [i for i, _ in rows] != list(range(start + 2, start + 2 + len(rows))):
        errors.append("backlog table must be contiguous")
    if not re.fullmatch(r"\|(?:\s*:?-{3,}:?\s*\|){10}", lines[start + 1] if start + 1 < len(lines) else ""):
        errors.append("backlog header separator must have ten columns")
    table = {}
    for _, row in rows:
        if len(row) != 10 or not all(row):
            errors.append("backlog row must have ten nonempty columns")
            continue
        key, title, _, _, _, decision, status, *_ = row
        if key in table:
            errors.append(f"duplicate table ID {key}")
        table[key] = (title, decision, status)
        if decision not in DECISIONS:
            errors.append(f"{key}: invalid decision {decision}")
        if status not in STATUSES:
            errors.append(f"{key}: invalid status {status}")
    matches = list(re.finditer(r"^## (IMP-\d{3}) (.+)$", text, re.M))
    ids = [m[1] for m in matches]
    for key, count in Counter(ids).items():
        if count > 1:
            errors.append(f"duplicate detail ID {key}")
    if set(ids) != set(table):
        errors.append("table/detail IDs differ")
    for index, match in enumerate(matches):
        key = match[1]
        body = text[match.end():matches[index + 1].start() if index + 1 < len(matches) else len(text)]
        if key not in table:
            continue
        title, decision, status = table[key]
        if title != match[2]:
            errors.append(f"{key}: title mismatch")
        for label, value in [("採否", decision), ("対応状況", status)]:
            if re.findall(rf"^- {label}: (.+)$", body, re.M) != [value]:
                errors.append(f"{key}: {'decision' if label == '採否' else 'status'} mismatch")
        for section in SECTIONS:
            found = re.search(rf"^### {section}\n(.*?)(?=^### |\Z)", body, re.M | re.S)
            if not found or not found[1].strip():
                errors.append(f"{key}: empty section {section}")
        if status == "要確認" and not all(label in body for label in ["要確認理由:", "追加確認:"]):
            errors.append(f"{key}: 要確認理由 and 追加確認 are required")
    for key in sorted(set(re.findall(r"\bIMP-\d{3}\b", text)) - set(table)):
        errors.append(f"unknown IMP reference {key}")
    return errors
