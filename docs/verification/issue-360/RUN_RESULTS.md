# #360 リソース UI の既存回帰

2027-01-02 に公開 main `7d718a81a00d53152d35db0ae3c4ea6f6dd1812f` から `codex/issue-360-resource-ui` を作成した。比較点は #359 基点 `b5d658d73441c385b26133cafca0a0ac8ffd11b7`、#359 候補 `693107e47f65043a5d0e3dfe86fc98952b6d9b35`、公開 main と #360 候補。関連は [IMP-106](../../product/IMPROVEMENT_BACKLOG.md#imp-106)、R29・R33・R36・R47・R49・R50、[340-D1〜D6](../../quality/ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲)。箱庭からの世界別復旧は [#354](../issue-354/RUN_RESULTS.md) の関連回帰とした。 [#360](https://github.com/mikoto2000/Mederium/issues/360) · [#359](https://github.com/mikoto2000/Mederium/issues/359) · [旧予算 UI 撤去の PR #348](https://github.com/mikoto2000/Mederium/pull/348)

## 比較条件

- Windows 11 Pro x64、Node.js 24.22.1、Playwright 1.66.1、Vite 8.4.0、Chrome 159.0.8154.113、Python 3.12.10。同じロックの依存を各 worktree にコピーし、Vite キャッシュを分離した。`package-lock.json` の SHA-256 は全版 `e0308697ea08010592fb7c0053421bfd17858275340559b97dcf5618422e8203`。
- Playwright は1ワーカー、main と #360 候補はポート43601、過去2版は43602・43603で順に実行した。Vite の fixture 応答を待って開始した。標準レイアウトと直接表示の診断はループバックの空きポートを使い、Vite のモジュール準備とアイドルを待った。標準レイアウトの390pxでは実効390×660 CSS px。Chrome の外窓1182pxでは実効幅1166px、Playwright の直接表示では1182 CSS pxを指定した。
- 各試行の DOM、IPC、標準出力を専用 worktree の `.workflow-state` に保存した。ホストの計測時点で RAM 127.7 GiB（空き60.8 GiB）、F: の空き265.7 GiB。実利用 DB、実 LLM、有料 API は使用せず、製品の送信・書き込みは合成 fixture の Fake IPC で照合した。

## 再現と修正

| 対象 | Red と原因 | Green で確認した契約 |
| --- | --- | --- |
| 390px／1182px `navigation` | 3版とも `設定 → 観察` に到達。次の要求は PR #348 で撤去された「世界の予算設定」。390px の実時間 Chrome でも HTTP 200、実効幅390px、対象ボタンなし、IPC 0件。段階記録を先に追加して再実行すると、iframe が `navigation-usage-entry` の失敗と結果を親へ転送した。 | 「利用量」で観察先の世界が選択される。24人の住人、ナビの高さ・固定表示、横はみ出し、箱庭の開閉・詳細、観察への復帰を従来どおり検査し、閲覧中の検索・変更 IPC は0件。 |
| `garden-actions` 1件 | 稼働中に旧「観察仲間の利用量」リンクを待ち続けた。 | 「利用量を振り返る」で用途「観察仲間」を選び、操作列・停止ボタンなしと送信・変更 IPC なしを確認した。保留案内の現行ボタンからは別世界の ID・用途の初期選択・見出しへのフォーカスを照合した。 |
| `preparation-entry` 1件 | 合成 `BudgetWaiting` に旧待機文言・上限設定を要求していた。 | 読取り未確定・稼働中に入口を維持し、会計確認が必要な場合は明示クリックで復旧画面を開く。閲覧前後の開始・評価・送信・精算 IPC は0件。 |
| `usage-history` 4件 | 1182・500・320pxで旧「世界のトークン」を要求した3件と、削除済みの「予算期間と過去の調整を見る」リンクを要求した1件。 | 選択世界の ID、開始時の検索0件、実測と過去の調整の説明、整数精度、欠測・非公開項目、強制色・グラフ操作・カーソル、同条件 CSV と取消まで確認した。検索の遅延応答・失敗、削除済み世界の制約、通信と精算の区別の検査も通過した。 |
| `resident-cards` | 対象4ファイルのうち、元から失敗0件。 | 全7件中、同名住人・確認取消とフォーカス復帰・狭幅・ファイル入出力の事前選択を含め、既存件を実行した。 |
| 旧UI分離 | 3版とも `test_compiled_ui_has_no_detached_legacy_modules` で `WorldUsageHistory.tsx` のみ検出。どちらの入口からも到達不能。 | 孤立ファイルを削除し、検査器をそのまま実行した。通常版・記憶DEV版の HTML、JS、CSS は変更前 main と SHA-256 が一致した。 |

390px の3版の実時間結果はいずれも「設定」「観察」のクリックを記録し、外部リクエスト、fixture 文書の中断、製品 IPC は各0件だった。main の直接表示1182 CSS pxでも同じ停止を再現した。標準 Chrome の仮想時間と実時間の両方で同じ条件で停止したため、この失敗の原因は旧 UI のセレクターと判定した。 [#329 の実行環境調査](../issue-329/RUN_RESULTS.md)

### 標準レイアウト20場面

変更前の3版の標準ランナーは最初の390pxで終了コード1、残り19場面は未到達。main では同じランナーのローカル診断用コピーで失敗後も継続し、終了コード1のまま20場面を個別計測した。標準ランナーで20場面を完走したのは #360 候補。

| 場面（外窓幅） | main の継続診断 | #360 候補 |
| --- | --- | --- |
| `navigation`（390・1182） | 2件失敗。廃止済み予算入口待ち。 | 2件成功。 |
| `multi-scope`、`observe`、`dormant`、`usage`、`setup`、`reasoning`（各500・1182） | 12件成功。 | 12件成功。 |
| `manage`（500・1182） | 2件失敗。廃止済み上限設定を押していた。 | 2件成功。読取りの利用量、対象世界、予算設定の非表示、設定 IPC 0件を検査。世界・場の管理、お手入れ、住人アイコンの編集も完走。 |
| `models`（500・1182） | 2件失敗。旧予算の準備文言を待っていた。 | 2件成功。モデル登録と会計確認の理由を両方検査し、開始無効を確認。 |
| `recovery`（500・1182） | 2件失敗。保存済み予算停止に旧残量とリンクを求めていた。 | 2件成功。保存済み停止理由と会計復旧の導線を確認。最初の修正で到達した記憶復旧の案内を現行文言に合わせ、確認失敗時の送信0件、元記憶の保全、明示承認後の実行と失敗後の再送なしの既存検査を維持した。 |

## コマンドと結果

| コマンド | `b5d658d` | `693107e` | `7d718a8` | #360 候補 |
| --- | --- | --- | --- | --- |
| Playwright 対象4ファイル | 21成功・6失敗（1） | 21成功・6失敗（1） | 23成功・6失敗（1） | 29成功（0） |
| `npm run test:resources-ui -- --scene navigation --width 390` | 1失敗（1） | 1失敗（1） | 1失敗（1） | 1成功（0） |
| `npm run test:resources-ui -- --scene navigation --width 1182` | 1失敗（1） | 1失敗（1） | 1失敗（1） | 1成功（0） |
| Playwright 実時間の直接表示（390px） | 1失敗（1） | 1失敗（1） | 1失敗（1） | 1成功（0） |
| Playwright 実時間の直接表示（1182px） | 未実施 | 未実施 | 1失敗（1） | 1成功（0） |
| `npm run test:resources-ui` | 1失敗・19未到達（1） | 1失敗・19未到達（1） | 1失敗・19未到達（1）、継続診断は12成功・8失敗（1） | 20成功（0） |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py -v` | 35成功・1失敗（1） | 35成功・1失敗（1） | 35成功・1失敗（1） | 36成功（0） |
| `npm run build` と `npm run build:memory-dev` | 未実施 | 未実施 | 両方成功（各0） | 両方成功（各0） |
| `npm test` | 未実施 | 未実施 | 未実施 | 85成功（0） |
| `npm run format:check` | 未実施 | 未実施 | 未実施 | 成功（0） |

Playwright の実行パターン。専用 config は既存設定を継承し、Chrome・ポート・出力先・1ワーカーを指定した。

```powershell
$pw = "node_modules/@playwright/test/cli.js"
$config = ".workflow-state/issue-360.config.mjs"
node $pw test --config $config --reporter list ui/tests/e2e/garden-actions.spec.mjs ui/tests/e2e/preparation-entry.spec.mjs ui/tests/e2e/resident-cards.spec.mjs ui/tests/e2e/usage-history.spec.mjs
node $pw test --config $config --reporter list ui/tests/e2e/resource-app.spec.mjs ui/tests/e2e/garden-management.spec.mjs ui/tests/e2e/companion-hold-guidance.spec.mjs
node .workflow-state/issue-360-realtime.mjs red 390
node .workflow-state/issue-360-realtime.mjs green 390
node .workflow-state/issue-360-realtime.mjs red 1182
node .workflow-state/issue-360-realtime.mjs green 1182
```

生ログは候補 worktree の `.workflow-state` と、比較用 `issue-360-base`、`issue-360-pr361`、`issue-360-main-red` の同ディレクトリに保全した。`issue-360-e2e-{red,green}.log`、`issue-360-shared-{red,green}.log`、`issue-360-standard-{red,green}.log`、`issue-360-matrix-red.log`、`issue-360-stage-red-390.{html,json}`、`issue-360-realtime-*.{log,html}` を参照。

### 共有 fixture の前後比較

3ファイルの合計は main の46成功・12失敗から #360 候補の54成功・4失敗（いずれも終了コード1）に変わった。

`garden-management` は前後とも8件成功。#354 の利用量から観察先と別世界の未確定・計上待ちを分ける回帰を含む。`companion-hold-guidance` は前後とも14件成功。保留時に別世界から利用量へ進む対象・用途・フォーカスの検査を既存ケースに追加した。

`resource-app` の元の12失敗のうち、標準場面と共通の8件は修正した。`navigation` の2件では、標準 fixture の通過後に住人登録の送信回数の旧文言が見つかった。現在の文言で最大0・1・2回と評価承認・登録 IPC を再照合した。調査対象4ファイルとは別に、次の4件が残る。

| 既存の失敗 | 前後の最初の失敗 |
| --- | --- |
| 既存モデルを再利用し、世界の作成方法を選ぶ | 準備画面に撤去済みの「世界の上限設定」を要求。 |
| 同名モデルと住人評価を区別する | 応答確認の旧文言「承認すると」を要求。表示は「承認後、確認用に固定の挨拶を1回送ります」。 |
| 2世界の復旧対象を照合する | 呼び出し列に旧 `world_usage_chart` を要求。対象世界の照合を経て、実測の呼び出し列は `review_usage → approve_usage → repair_known_usage`。 |
| 住人ファイルを明示登録で複製し、元カードを維持する | 記憶付き書出しの注意文に「暗号化されません」を要求。表示は「暗号化されずに入ります」。この位置より先の保存と登録は未到達。 |

## #353 取り込み後の検証

公開 main が PR #366 を含む `118607d05c45f88746cd984c69620447f65b65eb` に進んだため、#360 の4コミットを同 SHA に載せ直した。差分の照合で4コミットの内容の一致を確認した。専用ポート43604の変更前 main と、ポート43601の #360 候補を使い、上記と同じ合成条件で比較した。 [#353 の検証記録](../issue-353/RUN_RESULTS.md)

候補は対象4ファイル29件、標準レイアウト20場面、旧UI分離36件、UI 単体85件、フォーマット検査がすべて終了コード0。標準の `setup` では2幅とも削除取消、Fake の会計による拒否、明示確認後の削除、削除済み世界の履歴参照まで通過した。両ビルドも前後で終了コード0、HTML・JS・CSS の SHA-256 は一致した。変更前 main の構造検査では孤立ファイルの1件が残った（35成功・1失敗、終了コード1）。

変更前 main の標準コマンドは390pxで終了コード1、19場面は未到達。共有回帰は上記の対象3ファイルに `ui/tests/e2e/garden-deletion.spec.mjs` を加えた68件。変更前56成功・12失敗、候補64成功・4失敗（どちらも終了コード1）。4件は上表と同じ。削除10件、管理8件、観察仲間14件は前後とも全件成功した。削除時の Unknown 拒否と再送なし、他世界や住人の保全、箱庭の利用量から対象世界を選んだ場合の未確定・計上待ちを含む。

比較ログは候補の `.workflow-state/issue-360-joint-*-green.log` と、`issue-360-joint-base` の `.workflow-state/issue-360-joint-*-red.log` に記録した。終了時点の公開 main は `118607d`。#356 と #351 の統合後回帰は未実施。

## #356 取り込み後の検証

独立レビューは `118b36e` に対して GO、必須指摘0件。PR #367 統合済みの公開 main `0d712d89ee86024b5cdfe41008fa3e781b7545ea` に、同じ専用ブランチと worktree で載せ直した。競合はなく、`git range-diff 118607d..118b36e 0d712d8..552382a` で5コミットの差分が一致した。`crates/` と Cargo の差分は0件。#353 の SQLite v80 も PR #367 の前後で一致した。 [#356 の検証記録](../issue-356/RUN_RESULTS.md)

比較用 worktree は `issue-360-356-base`。Playwright は候補43601・基点43605のループバックで各1ワーカー、同一の Chrome とロック済み依存を使用した。開始時の空き RAM は63.2 GiB、利用可能仮想メモリは48.2 GiB、F: の空きは約264 GiB。ログは双方の `.workflow-state/issue-360-356-*.log` に保存した。

Playwright は従来の対象4ファイルと共有3ファイルに加え、共有回帰に `garden-deletion.spec.mjs`、`resident-deletion.spec.mjs`、`resident-membership.spec.mjs`、`settings-file-transfer.spec.mjs` を含めた。各ファイルを `node node_modules/@playwright/test/cli.js test --config .workflow-state/issue-360-356.config.mjs --reporter list` に渡し、対象4ファイルと共有回帰の Playwright 出力先も分けた。Native は Rust 1.99.1、`RUST_MIN_STACK=8388608`、専用の一時ディレクトリと Cargo 出力先を使った。

両版の `npm test` は85件成功（終了0）。通常版・記憶DEV版のビルドは各終了0、HTML・JS・CSS 6ファイルの SHA-256 は前後で一致した。 `python -B scripts/test_resident_deletion.py` は両版4件成功（終了0）で、v79/v80 からの移行と、削除後の旧元気口座・世界口座の精算境界を確認した。旧 UI 分離は基点35成功・1失敗（終了1）、候補36成功（終了0）。基点の1件は孤立した `WorldUsageHistory.tsx`。フォーマットと文書検査は前後とも終了0。

| 合成 UI の検証 | `0d712d8` | #360 候補 |
| --- | --- | --- |
| 対象 Playwright 4ファイル | 23成功・同じ6失敗（終了1） | 29成功（終了0） |
| `npm run test:resources-ui` | 初回390pxで失敗・19未到達（終了1） | 20成功（終了0） |
| 共有 Playwright 7ファイル | 70成功・12失敗（終了1） | 78成功・4失敗（終了1） |

共有の成功件数は両版とも、世界・場の削除10件、住人削除2件、所属・配置5件、箱庭管理・世界別利用量8件、観察仲間14件、設定のファイル入出力7件。住人削除では同名から選んだ未所属住人だけを確定し、取消・在席・古い確認要求では削除 IPC が出ないこと、旧元気口座と世界口座の訂正条件が確認画面に表示されることを照合した。既存の停止・送信・会計の関連検査も通過した。`resource-app` に残った4件は上表と同じで、Playwright のエラーコンテキストで各ケースの最初の失敗が前後で一致した。

Native の選択回帰コマンド。

```powershell
cargo test --offline --locked -j 2 -p mederium-desktop --features memory-inspector --lib -- generation2::resident_deletion:: generation2::world_deletion_tests:: generation2::resident_transfer_tests:: memory::inspector:: late_usage_correction_does_not_create_connection_isolation statement_updates_original_position_without_resolving_communication --test-threads=1
```

両版とも同じ23件が成功（終了0、失敗・無視0件）。世界・場の削除8件、住人削除2件、住人ファイルと移動・保全8件、Memory Inspector 3件、通信・利用訂正の境界2件。明示確認・操作世代、未所属住人に残る旧世界の未確定利用、別世界と別住人の保全、削除済み ID を Memory Inspector の一覧上限より前に除外する処理と詳細・ステップの照会拒否を照合した。Native は隔離した合成 SQLite を使用した。

## 安全性と未検証事項

- 製品の実行コードの差分は孤立した UI ファイルの削除。利用量の読取りの非公開境界、送信の明示承認、停止確認、未知と既知の精算の表示は既存の合成検査と比較した。同一 execution ID の再送禁止、Native 予約・送信・停止・口座別精算の実装は差分外。 [#340 の合成 SQLite による過去の安全性検証](../issue-340/RUN_RESULTS.md#受入条件56の回帰予算廃止の後続検証)
- `readiness()` が旧上限を参照し、`start_leased()` がその結果を使うことを静的に確認した。上限到達だけで実際に休眠するか、他の準備を満たす合成 DB で別途検証する。 [未決事項](../../product/OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作)
- 依存、ライセンス、ロックに差分なし。Windows WebView2 実機、他 OS、実利用 DB・実 LLM・外部送信は未実施。
- #356 を取り込んだ候補の独立再レビュー、push、PR、公開 CI、マージ後の再確認は残る。#351 統合後に、ワールドセットと住人の事前選択・記憶の共有境界を合同検証する。
