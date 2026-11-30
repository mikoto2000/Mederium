"""Small offline regression checks for the Markdown ledger contract."""
import unittest

from backlog_contract import validate_backlog


VALID = """# 改善バックログ
| IMP ID | タイトル | 分類 | 発生元 | 優先度 | 採否 | 対応状況 | 対応フェーズ | 要求 | AC |
|---|---|---|---|---|---|---|---|---|---|
| IMP-001 | Example | UX | User | P1 | 採用 | 一部実装済み | 5 | R16 | AC39 |

## IMP-001 Example
- 採否: 採用
- 対応状況: 一部実装済み
### 背景・問題
Problem.
### 改善案
Proposal.
### 採否・判断根拠
Explicit request.
### 現在の実装状況
Partial implementation.
### 実装・検証の根拠
Code and tests.
### 残作業・未検証事項
Remaining acceptance criteria.
### 更新履歴
2026-11-30: audited.
"""


class BacklogContractTests(unittest.TestCase):
    def assert_invalid(self, text, diagnostic):
        self.assertTrue(any(diagnostic in e for e in validate_backlog(text)))

    def test_valid(self):
        self.assertEqual(validate_backlog(VALID), [])

    def test_duplicate_row(self):
        row = next(x for x in VALID.splitlines() if x.startswith("| IMP-001"))
        self.assert_invalid(VALID.replace(row, row + "\n" + row), "duplicate table ID")

    def test_duplicate_detail(self):
        self.assert_invalid(VALID + VALID[VALID.index("## IMP-001"):], "duplicate detail ID")

    def test_missing_row(self):
        self.assert_invalid(VALID.replace("| IMP-001", "| IMP-002"), "table/detail IDs differ")

    def test_missing_status_column(self):
        self.assert_invalid(VALID.replace(" | 対応状況", ""), "header")

    def test_split_table(self):
        row = next(x for x in VALID.splitlines() if x.startswith("| IMP-001"))
        self.assert_invalid(VALID.replace(row, "\n" + row), "contiguous")

    def test_invalid_decision(self):
        self.assert_invalid(VALID.replace("採用", "提案"), "invalid decision")

    def test_invalid_status(self):
        self.assert_invalid(VALID.replace("一部実装済み", "途中"), "invalid status")

    def test_mismatched_values(self):
        self.assert_invalid(VALID.replace("- 対応状況: 一部実装済み", "- 対応状況: 完了"), "status mismatch")

    def test_dangling_reference(self):
        self.assert_invalid(VALID + "Related: IMP-099\n", "unknown IMP reference")

    def test_missing_evidence(self):
        self.assert_invalid(VALID.replace("Code and tests.\n", ""), "empty section")

    def test_confirmation_needs_reason(self):
        text = VALID.replace("一部実装済み", "要確認")
        self.assert_invalid(text, "要確認理由")
        text += "\n- 要確認理由: historical evidence absent\n- 追加確認: acceptance run\n"
        self.assertEqual(validate_backlog(text), [])


if __name__ == "__main__":
    unittest.main()
