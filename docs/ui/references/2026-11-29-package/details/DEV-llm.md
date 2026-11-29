# DEV-llm — LLM Trace

- 区分: DEV
- 位置付け: 確定方針を反映する参考モック
- PNG: [screenshots/DEV-llm.png](../screenshots/DEV-llm.png)
- HTML: [screens/DEV-llm.html](../screens/DEV-llm.html)

## 目的
接続能力、入出力、処理時間、会計の追跡。

## レイアウトと表示内容
リクエスト一覧、サニタイズ済み入力/応答、使用量/費用根拠/有効revision。

## 操作と遷移
リクエスト選択、関連turn・会計へ。

## 状態・検証
Unknown/推定/報告値を区別。本文保存は設定候補。

## 情報境界・実装上の制約
認証情報・非公開推論データを収集しない。追加推論なし。

## 関連画面
DEV-turns / DEV-budget
