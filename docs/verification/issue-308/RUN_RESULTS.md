# Issue #308 管理画面の共通停止ボタン撤去

GitHub の `main` を 2026-12-31 に照合。基準は #306 の PR #316 を含む
`084cb86627491620ed11044e0c0d21975eae382a`。
実装と回帰試験は `8654f2ab70660ebf763f8e016624ab3684ada4a3`。
関連は R16、AC109、[IMP-086](../../product/IMPROVEMENT_BACKLOG.md#imp-086)。
[#308](https://github.com/mikoto2000/Mederium/issues/308)

## 受け入れ結果

| 条件 | 製品コンポーネントと合成 Native サービスでの結果 |
| --- | --- |
| 観察以外に対象ボタンも不要な行も出ない | 箱庭、住人、観察仲間、利用量、設定、準備画面、観察仲間の利用実績へ画面操作で移動。待機中、ターン処理中、お手入れの応答保留中に対象ボタンが0件で、準備ボタンを表示する箱庭だけに共通行があることを確認。 |
| 観察に戻って停止できる | 設定から観察に戻り、待機中と処理中に下部の停止を操作。取消時は操作コマンド0件。確定を連打しても `Stop` は1件。成功通知、失敗時に確認ダイアログとエラーが見えること、追加の開始・送信コマンド0件を確認。処理ダイアログ内の専用停止はモデル登録・編集の既存試験で回帰確認。 |
| 準備などの既存操作を使える | 準備が必要な箱庭では 320・500・1182px でボタンが収まり、設定から準備、箱庭のツリーへの Tab 順を確認。準備画面への移動は操作コマンド0件。準備完了相当の `Active` では処理中も行なし。#306 の世界・場の切替、準備不足・予算待ち、最初の世界の登録反映待ちを回帰確認。未登録時は埋め込み案内からサンプル確認を開ける。箱庭のツリーと詳細の選択・独立スクロールも回帰確認。 |

## 実行結果

- Red は 500px の箱庭でターン処理中に旧ボタンを1件検出。修正後の Chrome Playwright は `garden-actions`、`preparation-entry`、`resource-app`、`model-onboarding`、`observation-companion` の計77件が通過。
- `npm run test:resources-ui` は Chrome の仮想時計で20条件を通過し、1182 × 1000px の `reasoning` で DOM 結果が返らず終了。同じ fixture・寸法の24条件を実時間の Chrome Playwright で再実行し、全24件通過、外部リクエスト試行0件。
- `npm test` 76件、`npm run build` の型検査と通常版ビルド、`npm run format:check`、`python -B scripts/check_product.py`、`python -B scripts/check_docs.py`、`git diff --check` が通過。
- `python -B -m unittest discover -s scripts -p test_resource_retirement.py` は35件通過、1件失敗。未参照の `ComparisonDefinitionBody.tsx` と `evaluationDefinitionSize.ts` を指摘する失敗は、基準 SHA から展開したソースと同じテストで再現。

## 製品照合とセキュリティ

通常版の入口が使う `ResourceApp` と `TauriResourceAdapter` を合成試験でも使用。
通常版バンドルで旧ボタンの文言がなく、「停止を確定する」「処理の停止を要求」「観察をはじめる準備」が含まれることを確認した。
製品差分は管理画面の共通行の描画に限定。停止条件・確認・排他、IPC と権限、接続・利用量・精算の実装差分は0件。
Issue 専用の Playwright 試験は外部リクエストを遮断し、試行0件を確認した。追加依存とライセンス変更、実 DB・実 LLM・実資格情報の使用は0件。

## 残作業

Tauri の WebView2 実機・ネイティブバイナリのビルド、実通信の中断と精算は未検証。
候補はローカルコミットで保持する。独立レビュー・CI・統合・統合後の回帰は別工程。
