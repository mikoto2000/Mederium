# DEV-logs — Trace / Logs

- 区分: DEV
- 位置付け: 確定方針を反映する参考モック
- PNG: [screenshots/DEV-logs.png](../screenshots/DEV-logs.png)
- HTML: [screens/DEV-logs.html](../screens/DEV-logs.html)

## 目的
ターンごとのファイル出力状態を確認。

## レイアウトと表示内容
run情報、最後の記録、完全性、ファイル一覧、保存先。

## 操作と遷移
保存先確認、記録状態の確認。

## 状態・検証
末尾不完全レコード、ディスク不足、欠損を明示。

## 情報境界・実装上の制約
開発者向け版限定。JSONL構成は提案。秘密除外・容量上限・ローテーション検討。

## 関連画面
DEV-turns / DEV-memory / DEV-llm
