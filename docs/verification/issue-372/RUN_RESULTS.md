# #372 準備からの接続先編集

2027-01-02 JST。対象は [#372](https://github.com/mikoto2000/Mederium/issues/372) と [IMP-117](../../product/IMPROVEMENT_BACKLOG.md#imp-117) の R08／AC46。関連回帰は R09／AC16 と [#209](https://github.com/mikoto2000/Mederium/issues/209)。候補は `codex/issue-372-ux`。公開 main の `e955870` で基点比較を行った。設計時の `d4c59ef` から作業中に取得した `984a697` までの公開差分は改善バックログのみだった。

## 実装と受け入れ結果

| #372 の条件 | 結果 |
| --- | --- |
| 1. 世界未登録で承認と編集を表示 | 世界が `null` の React／Fake IPC で両ボタンが有効。表示時点の操作 IPC は 0 件。接続先が0件の場合は既存の追加を開ける。世界だけが次の手順の場合は任意の接続先を選ばない。 |
| 2. アドレス解決失敗から URL 訂正、承認、モデル登録 | Fake の `ConnectionAddressUnresolved` を表示し、Esc で準備見出しへ戻る。360px 幅で編集をキーボードから開き、訂正を保存。接続先 `fixture-east` の受付版・適用版はいずれも `1` で保存1件。改訂 `2` の新 URL の経路確認、表示した経路の明示承認、一覧取得、モデル保存を利用者操作で順に実行。 |
| 3. 複数接続先と取消 | 同名の2件を並べ替えても、開いた編集中の ID を維持。閉じるボタンと Esc は各保存 0 件で、準備見出しへ復帰。並べ替え中に確定したテストでは該当する `fixture-west` だけ版が `1` から `2` に進み、`fixture-east` は版 `1` と元 URL を維持。500px 幅と CSS 125% 拡大でダイアログの横スクロールなし。 |
| 4. 旧承認と候補の失効 | 旧承認で得た一覧は旧版に限定される。更新の適用前は準備の反映待ちを表示し、モデル登録を無効化。適用後、新 URL で経路確認するまで承認ボタンの確定操作は現れず、旧候補は新承認後の登録画面にも出ない。受付後に読み込みだけ失敗した場合も保存は合計1件。再読込は表示の更新だけを行う。 |
| 5. 既存経路、処理中、競合 | 準備の処理中は承認・編集が無効。保存処理中の Esc はダイアログを閉じない。保存拒否は入力を維持し、設定からの成功時は設定に留まり元ボタンへフォーカスが戻る。先行読取中に対象が削除・改訂された2ケースは書込 IPC が各0件。遅延した読み取りの完了は利用者が離れた準備へ割り込まない。 |
| 6. 文書 | [UI仕様](../../ui/UI_SPECIFICATION.md#i02-初期設定)、[AC46](../../quality/ACCEPTANCE_CRITERIA.md)、[IMP-117](../../product/IMPROVEMENT_BACKLOG.md#imp-117) の一覧・詳細・履歴を更新した。採用／検証中。 |

実装差分は [準備画面](../../../ui/src/ResourcePreparation.tsx)、[接続先カード](../../../ui/src/ResourceConnections.tsx)、[アプリのコマンドと再読込](../../../ui/src/ResourceApp.tsx)、[接続状態の文脈](../../../ui/src/resourceModelDiscovery.ts)。テストは [Playwright](../../../ui/tests/e2e/model-onboarding.spec.mjs) と [Fake IPC](../../../ui/tests/fixtures/resource-ui.html)。準備は表示中の対象 ID を渡す。既存の保存処理が先行読取を待ってから、最新の `editingCatalog` と編集開始時の登録を照合する。新しい案内に移った場合、旧操作の完了から準備への画面遷移を適用しない。

## 実行値と基点比較

| 検証 | 基点 `e955870` | 候補 |
| --- | --- | --- |
| TDD の最初の2ケース | 編集ボタンが見つからず2件失敗 | 2件成功 |
| `npm run test` | 80成功 | 80成功 |
| Chromium／Fake IPC の `model-onboarding`、`preparation-entry`、`resource-app`、`settings-contents` | 66成功／2失敗 | 75成功／2失敗。#372 の追加9件はすべて成功 |
| `984a697` に載せ直した最終候補での `model-onboarding`、`preparation-entry`、`settings-contents` | 比較対象外 | 41成功／0失敗。載せ直し前の検証候補から UI と Native の差分0件 |
| `npm run build` と `npm run format:check` | 比較対象外 | 両方成功 |
| Native `resource_connections`、`route_consents::tests`（Rust 1.99.1、`--offline --locked`） | Rust ソース・依存定義は候補と同一 | 隔離維持1件、承認投影・受付失敗・稼働中の拒否3件が成功 |
| 文書検査 `check_docs.py` と台帳回帰 `test_backlog_contract.py` | 比較対象外 | Markdown 470件の検査と台帳回帰12件が成功 |

広めの Playwright 回帰で一致した基点からの失敗は [resource-app.spec.mjs](../../../ui/tests/e2e/resource-app.spec.mjs) の2件。モデル応答確認のテストは `承認すると` を期待する一方、実表示は `承認後`。利用量復旧のテストは IPC 列の先頭に `world_usage_chart` を期待し、実際は `review_usage`、`approve_usage`、`repair_known_usage` の順だった。対象テストと該当機能の修正は #372 の範囲外。

## 安全性の差分確認と残作業

- #372 のブラウザテストはローカル origin 以外への要求を遮断し、送信先は `.invalid` の架空 URL を使った。Fake の確認 ID は接続先・版・URL に結び付けた。編集・取消・保存と読取再試行が、承認・一覧取得・推論・評価・観察の開始や再開を行わないことを操作列で確認した。
- 認証項目は既存の方式選択を使用する。接続先編集はキーを読み出さず、失敗表示は定型文を使用する。Native、Tauri IPC の契約、停止、隔離、Unknown、会計、同一操作の再送防止に関わる差分は0件。依存の追加・削除はなく、追加ライセンス要件はない。
- 初回候補では PR、独立レビュー、CI、他 Issue との合同回帰は未実施。実製品、実ユーザー DB、実 LLM、実接続先は使用していない。Windows の実製品画面と WebView2 の拡大表示は未確認。

## #373・#376・#381 取り込み後の合同回帰

初回候補 `465a405` を、#373 の PR #385 が統合された公開 main `3a9812003ed0709b8edeb7639a8b253b63c171f7` に載せ直した。#373 の画面遷移世代、通知の操作元・対象・ダイアログの照合と同 issue の停止受付を使う。接続先編集の完了を `save-connection` として既存ダイアログに通知する。編集中の接続先が削除された場合は準備に戻って理由を表示し、次の画面へ移る際に案内を消す。#376 の観察対象の案内と #381 のモデル登録 ID に基づく表示を維持した。

`model-onboarding`、`preparation-entry`、`resident-model-display`、`resource-app`、`settings-contents`、`compact-observation` を Chromium／Fake IPC で実行した。公開基点は89件成功、候補は99件成功。共通89件と #372 の10件を確認し、双方で失敗は0件。初回候補の比較で記録した応答確認の文言と利用量復旧の IPC 列の2失敗は今回の公開基点で解消されていた。UI 単体テストは基点・候補とも82件成功。候補の UI ビルド、整形、Markdown 474ファイルの検査、台帳回帰12件も成功。

新しい停止ケースでは、接続先編集で先行読取を待つ間に停止を要求し、当該ダイアログだけに受付を表示した。読取の解放後も変更 IPC は0件。操作 IPC は明示した `simulation_control(Stop)` の1件だった。URL 訂正のケースでは解決失敗の通知が閉じたダイアログから引き継がれず、保存成功の通知が1件であることを確認した。

合同回帰では Native テストの再実行、実製品起動、実ユーザー DB、実 LLM や実接続先への送信は行っていない。Native、IPC アダプター、依存定義の差分は0件。push、PR、CI、main への統合と、平文確認・待機表示・再進入の関連変更を加えた後の回帰は残る。
