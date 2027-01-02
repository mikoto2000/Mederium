# #375 / IMP-120 準備ウィザードの待機表示

`git ls-remote` で公開 `main` を照合し、`codex/issue-375-ux` を `984a697ce671731f6f939f81f18c13ee2ac19655` から作成した。着手後に #376 が統合されたため、候補を `7700819324a69333640aa35a0376eb8cec7519dd` に載せ替えた。関連は R08・R16 と [AC46 の #375 補足](../../quality/ACCEPTANCE_CRITERIA.md#ac46-補足-準備の画面遷移と処理待ち375)。AC111/112 は承認・単回送信の既存回帰として確認した。[#375](https://github.com/mikoto2000/Mederium/issues/375) · [IMP-120](../../product/IMPROVEMENT_BACKLOG.md#imp-120)

## 対象操作

| 手順 | 待機の範囲と確認先 |
|---|---|
| 準備を開く・閉じたフォームから戻る | 既存の状態取得が進行中ならその読み取りを待つ。即時に開けるときはそのまま遷移する。箱庭・観察の入口、フォームの取消とフォーカスを `preparation-entry.spec.mjs`、`model-onboarding.spec.mjs`、`preparation-loading.spec.mjs` で確認。 |
| 接続先・APIキー・送信設定・送信先・モデル | 案内から対象の設定を開く。準備へ戻る既存の保存・承認は IPC と再取得を待つ。モデル一覧や承認内容の取得は開いている画面で完結する。`model-onboarding.spec.mjs`、`resource-app.spec.mjs`、`preparation-loading.spec.mjs` で確認。 |
| サンプル、世界・場 | サンプルの選択画面と世界・場の登録画面への遷移、対象の世界・場を開いて準備に戻る操作を対象とする。登録フォームに必要な情報は snapshot にあり、対象の箱庭詳細の背景取得はフォームの表示を待たせない。ファイルのプレビュー・選択確認・追加結果はファイル画面で完結する。`world-set-samples.spec.mjs`、`settings-file-transfer.spec.mjs`、`resource-app.spec.mjs` で確認。 |
| 住人登録・モデル選択・評価・配置・招待 | 案内から対象のフォームまたは既存の確認を開き、準備へ戻る操作では結果と再取得を待つ。初回評価の既存承認を通る。`preparation-journey.mjs` を使う `resource-app.spec.mjs`、`resident-membership.spec.mjs`、`resident-cards.spec.mjs` で確認。 |
| 復旧・観察 | 復旧カードまたは観察を開く時点の状態で遷移する。観察開始は観察画面で行い、通常ターンの進行は既存ステータスに従う。`preparation-entry.spec.mjs`、`resource-app.spec.mjs`、`compact-observation.spec.mjs` で確認。 |

## 受け入れ条件

| #375 | 合成検証の内容 |
|---|---|
| 1. 描画準備まで継続 | Edge で既存の接続先保存 IPC と後続の snapshot を別々に保留。保存結果待ちから状態取得待ちへ文言が変わり、仮想時計で3秒経過しても表示が継続し、読み込み後に最新の次の手順へ切り替わる。ウィザードから既に進行中の読み取りを待つ経路も確認。 |
| 2. 成功・失敗・離脱 | 読み取りの拒否、保存 IPC の `ConnectionTimedOut`、保存受付後の読み取り拒否と読み取り再試行、フォームの Escape、明示停止を Fake IPC で確認。再取得後の保存呼出しは合計1回。タイムアウトでは入力を保持しエラーにフォーカスする。 |
| 3. 背景操作・停止・承認 | 既存のネイティブダイアログ上に表示し、背景クリック・Tab・Enter・Space・Escape と保存のダブルクリックを確認。既存の停止がキーボードで利用でき、停止呼出しは1回。モデル導入と既存の全準備手順で Fake の承認前後の呼出しを照合。 |
| 4. 表示の範囲 | モデル一覧取得を150 ms以上保留し、局所表示のまま応答を処理することを確認。通常観察とコンパクト観察は既存回帰テストで確認。 |
| 5. 遅延結果の隔離 | 猶予中に住人タブへ離脱し、同じ準備に入り直して別の画面を選択。古い遷移先が開かず、新しい選択の待機が完了まで継続する。停止後に遅れて書き込み結果が返っても停止案内を維持する。 |
| 6. 即時完了・表示・フォーカス | 即時保存で待機ダイアログの `showModal()` は0回。遅い処理を 360×540 CSS px で確認し、中央、半透明の背景、動きの低減時の静止、`aria-busy` と `role=status`、フォーム・復旧見出し・準備見出しへのフォーカスを照合。 |
| 7. 回帰と仕様 | 上記の手順表、[UI仕様 I02](../../ui/UI_SPECIFICATION.md#i02-初期設定)、[AC46](../../quality/ACCEPTANCE_CRITERIA.md#ac46-補足-準備の画面遷移と処理待ち375)、改善台帳を更新。 |

新規の合成テストは [preparation-loading.spec.mjs](../../../ui/tests/e2e/preparation-loading.spec.mjs)。Red では IPC と snapshot の待機、タイムアウト、停止、再読込みで待機表示を検出できず失敗した。既存の即時保存対照は成功。Green では応答を制御する同じ入口で実装を検証した。実装コミットは `9eff115ed6a60b9ef7d5573f73847718c48c617a`。

## 実行結果

- Windows / Edge 159、Playwright 1.66.1 の Fake IPC 全体回帰で、基点は **216 成功・15 失敗**、候補は **226 成功・15 失敗**。追加10件は全て成功し、失敗した既存テスト名は全件一致した。観察仲間・利用量の旧表示期待と、同名モデルの応答確認にある旧文言期待を含む。#376 の観察先と世界一覧を区別するテスト、準備から観察の明示開始・停止までの試験も成功した。ローカル証跡は `issue-375-latest-main.json`、`issue-375-rebased.json`、`issue-375-comparison.json`。
- 旧基点での開発中、7 worker の走行では既存 `setup` が 500px と1182pxでタイムアウトした。載せ替え後の最終走行は4 workerで両方成功した。
- `npm test` は81件成功。通常版 `npm run build`、`npm run format:check`、`python scripts/check_docs.py`、台帳契約テスト12件、`git diff --check` は成功。

## 安全性と残作業

製品の変更範囲は React と CSS。既存の `ResourceCommandGate` とアプリケーションサービスを使い、Native、Tauri 権限、IPC 契約、実行・承認・停止・タイムアウト・再送の条件に変更はない。受理後の再試行は既存の状態取得のみ。待機表示の文言は固定で、接続情報、APIキー、操作内容や住人の本文を追加出力しない。新規依存はなく、ライセンスの差分はない。外向けリクエストを遮断した Fake IPC と合成データを使った。

#382 の観察開始前評価の進捗・対象別状態・停止／取消の表示は、実行側の状態・操作が揃った段階で合同回帰する。#373 と #378 の `ResourceApp`、`ActionDialog`、CSS の統合時は、通知と待機の重複、正しい復帰先、停止・取消からのフォーカスを照合する。

Windows の実 WebView2、OS のスクリーンリーダー、OS の表示倍率を変えた実機、および他 OS は未検証。実データ・実 LLM・外部送信は今回の検証対象外。公開 PR・CI・独立レビュー・main 統合と統合後回帰は未実施。
