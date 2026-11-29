# DEV-turns — Turn Inspector（旧O03移管案）

- 区分: DEV
- 位置付け: ユーザー決定のDEV限定方針。旧O03移管先IDは提案
- PNG: [screenshots/DEV-turns.png](../screenshots/DEV-turns.png)
- HTML: [screens/DEV-turns.html](../screens/DEV-turns.html)

## 目的
発話意思・抽選・処理結果の診断。

## レイアウトと表示内容
ターンID、候補表、重み、選択結果、架空理由、phase trace。

## 操作と遷移
ターン選択、関連LLM・記憶記録へ。

## 状態・検証
未実行/落選/失敗/予算不足/沈黙等を区別。

## 情報境界・実装上の制約
通常版には移管前の内部詳細を残さない。追加乱数消費禁止。

## 関連画面
DEV-agents / DEV-llm
