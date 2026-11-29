# DEV-agents — Agent Inspector（旧O04移管案）

- 区分: DEV
- 位置付け: 確定方針を反映する参考モック
- PNG: [screenshots/DEV-agents.png](../screenshots/DEV-agents.png)
- HTML: [screens/DEV-agents.html](../screens/DEV-agents.html)

## 目的
個別人格・有効設定・記憶・動的状態の診断。

## レイアウトと表示内容
対象セレクタ、状態、予算/元気、LLM設定、要約と生記憶。

## 操作と遷移
対象切替、Memoryへ。編集なし。

## 状態・検証
開始後MEMORYはDEVのみ。通常版に画面/専用IPC/収集コードなし。

## 情報境界・実装上の制約
DEV-memory / DEV-turns

## 関連画面
ユーザー決定のDEV限定方針。旧O04の移管先IDは提案
