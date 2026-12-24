# #211 住人登録時の評価と #212 起動状態の検証

Windows x64、Rust 1.99.1。実装基点は #212 を統合した main `f6f553492e34faff01efeb0c326a94a1d49bfcd8`。独立設計は `d81eed24d22efca557e4acf1def75825f5fd2b4d`。実装コミットは `0001f7c0af032bb019097d3bb24cea1b5d90ec27`、製品とテストの tree は `7509cbd752d60b4cece8854a0c5d84bd38b90461`。Issue 本文を照合し、着手時のコメントは0件。IMP-017 全体の採否は保留、対応状況は検証中。

## 採用した実装範囲

- 新規登録の持続力は基点と同じ既定OFF。記憶特性は明示選択。合計0〜2件を表示し、選択時は接続先・モデル・本人SOULの送信と利用量・料金を別の確認画面で提示する。
- Native 確認は読み取り専用。確認版は操作世代・入力・選択・住人と世界・モデル/接続/経路・認証の版・世界予算設定にひも付く。初回登録の commit 後だけ、持続力から記憶特性の順で既存の評価を試す。
- 先行評価の用途固有の失敗では、既知使用量と必要な精算が確定し、共通条件が引き続き成立する場合だけ後続評価へ進む。既存受領の再照会は登録の確認に使う。再起動や後日の設定変更から送信を開始しない。
- #212 の `Stopped` を登録時記憶特性の条件に使う。登録自体と持続力の停止中条件には従来の `Paused` も含む。操作世代が古い登録要求は確定前に拒否する。招待と既存住人のカードからの明示評価は独立した操作。

## RED と受け入れ条件

- UI の `new resident registration offers both initial evaluations independently and defaults to zero` は、基点で記憶特性のチェック欄がなく失敗。
- Native の `startup_lifecycle_registration_memory_assessment_sends_only_once` は、基点で `review_resident_registration not allowed. Command not found` を返して失敗。

| #211 | 確認内容 | テスト |
| --- | --- | --- |
| AC1 | 4選択、未選択の送信0、各最大1、両方は持続力→記憶特性。短期・長期は一実行 | `startup_lifecycle_registration_choices_limit_generation_and_order`、`startup_lifecycle_registration_memory_assessment_sends_only_once`、Chrome の登録ダイアログ |
| AC2 | 同一IDの再照会、選択が異なる同一ID、住人IDが同じ別ID、再起動での追加送信とターン増分0 | 上記の Native 合成ケース、`registration_is_pending_and_replay_never_becomes_a_later_assessment_trigger`、`G2 service reads and saves without implicit assessment, inference, or legacy budget calls` |
| AC3 | 準備不足、確認後の送信先・モデル・SOUL変更、逐次処理中の予算設定変更、Known/Unknown、精算失敗、個別失敗の結果 | `startup_lifecycle_registration_validates_shared_conditions_and_keeps_partial_results` |
| AC4 | 既存明示評価、招待の独立性、容量両軸・世界口座精算、停止中の送信条件 | `startup_lifecycle_explicit_memory_assessment_sends_only_once`、`registration_and_samples_wait_for_an_explicit_invitation`、既存住人の明示再評価UI回帰 |
| #212 結合 | 空DBと正常停止を保存した直後の再起動から、手動停止なしで登録時の記憶特性評価を1回実行。再起動の追加HTTPは0 | `startup_lifecycle_registration_memory_assessment_sends_only_once`、`startup_lifecycle_first_snapshot_is_stopped_on_fresh_and_clean_reopen` |

関連契約は R08/R09/R13/R17/R23/R29/R30/NFR02 と AC46・AC55・AC80・AC82・AC83・AC95〜100・AC123。既存の応答確認 AC111/112 は回帰対象。#211 の合成検証結果から各既存要求全体の判定は変更しない。

## 合成結果

- 生成数は「評価なし」0、「持続力のみ」1、「記憶特性のみ」1、「両方」2。2件の予約と claim は持続力→記憶特性。評価後の招待は未実行のまま。
- 送信先・モデル・SOULの変更とモデル未選択では登録のみ。持続力送信後の予算設定変更と先行評価の Unknown・精算失敗では、記憶特性の予約と送信は0。既知精算済みの持続力結果が不正な場合は記憶特性を確定でき、記憶特性の応答が不正な場合は確定済みの持続力と精算を保持した。
- 互換Chatの正常な本文で使用量が省略された場合は既存仕様で推定精算される。Unknown の結合試験では利用量のない拒否応答を使用した。有効な持続力結果と Unknown の同時保持は既存の `local_resource_tls_registration_assesses_once_even_when_valid_usage_is_unknown_or_overrun` を固定ループバックTLSで別途確認した。
- 空DBと正常停止後の再起動はいずれも `Stopped`。手動停止なしで登録時記憶特性を1件送信し、短期容量14,000・長期容量5,000と世界トークン11を確定。再起動後、評価結果と実行IDを保持し、追加予約・claim・HTTPは0。

## セキュリティとデータ

- IPC の確認応答は送信先表示値と不透明な確認版。既存の route・資格情報・送信許可・隔離・時計・実行ID・予約・claim・会計を再利用する。
- 評価 payload は本人SOULと既存の固定指示。合成 HTTP で、別WORLD本文と認証ヘッダーの混入がないことを確認する。確認版や資格情報を登録受領に永続化しない。既存の登録受領は持続力のみと未選択の指紋形式で照会できる。
- スキーマ、エクスポート、依存関係とライセンスの変更なし。実API・実LLM・利用者DB・費用を使わず、IPv4 ループバックと一時SQLiteで検証する。

## 回帰結果

| 検証 | 結果 |
| --- | --- |
| `cargo +1.99.1 test --offline --locked -j 2 -p mederium-desktop --lib --features app-shell,tauri/test -- --test-threads=2` | 341件成功、失敗0、既定の無視27。新規登録4選択・部分結果と会計・#212との結合および既存の500ターン合成を含む |
| `cargo +1.99.1 test --offline --locked -j 2 -p mederium-desktop --test resource_registration --test generation2_recovery -- --test-threads=2` | 登録・招待2件、起動復旧5件成功。既存の隔離プロセス強制終了、Unknown保持、口座別精算の回帰を含む |
| `local_resource_tls_registration_assesses_once_even_when_valid_usage_is_unknown_or_overrun` を `--exact --ignored` で実行 | 1件成功。合成TLSのみ |
| `npm test`、`npm run build` | TypeScript 57件成功。通常画面をビルド |
| `npm run test:resources-e2e -- --workers=2` | Chrome 55件成功。登録を500px・1182pxで確認 |
| `python -B scripts/check_product.py`、`python -B scripts/check_docs.py`、`python -B scripts/test_tauri_startup.py` | 製品境界・資料・起動4項目が成功 |
| `git diff --check`、`cargo fmt --all -- --check`、変更ファイルの Prettier | 成功 |

Windows Native の試験環境は `RUST_MIN_STACK=16777216`、Chrome は `MEDERIUM_PLAYWRIGHT_CHANNEL=chrome`。Cargo と npm は隔離 worktree で実行した。

## 独立レビューと #218 統合後の回帰

候補 `997aa3e545cdca4b7feda687468ff9e4776fceb6` の独立レビュー（`01a2a86d-3f55-7762-9cdd-d6bc00341981`）で、#211 の受け入れ条件4件が合成検証で通過した。レビュー中に #218 が PR #245 で main に統合され、競合2件が統合の保留理由になった。

`0967aad73336342f6c6f68fa74c2dbb2a0bfef79`（tree `c8befffb809b2ea3c9c10e8886c726574c71862b`）を取り込んだ製品候補は `bde1beb4aa2c8d3a22766a9d1c9e7ce07c7f0ea0`（tree `2bf5002a104fdbd3468d20bae8f41e4c8d686bf1`）。`scripts/check_product.py` は履歴照会と登録時評価確認の両IPCを許可リストに残し、`ui/src/resourceApplication.ts` は両経路の型を残した。共通fixtureとアダプターは自動マージ後の回帰で確認した。IMP-017の採否は保留、対応状況は検証中。

| 統合候補での検証 | 結果 |
| --- | --- |
| Native `startup_lifecycle`、`actual_registry`、記憶特性の承認・精算・登録境界 | 17件成功、失敗0。#211の4選択・部分確定・#212との結合7件と、#218を含むIPC登録2件を含む |
| ヘッドレス `resource_player`、`resource_registration`、`generation2_recovery` | 公開履歴ページング4件、登録・招待2件、隔離DB起動・復旧5件が成功 |
| 既存ループバックTLS | `local_resource_tls_registration_assesses_once_even_when_valid_usage_is_unknown_or_overrun` 1件成功 |
| UI | TypeScript 58件、通常ビルド、Chrome全62件が成功。#218のページ取得・遅延応答・リサイズ7件、#211の500px・1182px登録を含む |
| 登録応答の消失 | 別ポートのChrome合成1件成功。住人は1人、明示的な再試行は同じ住人IDとcommand IDで既存受領を照会 |
| 3地点の強制終了 | 登録確定後の送信前、最初のHTTPの応答待ち、持続力精算後に強制終了。再起動後の追加予約・HTTPは各0件。1件の登録、送信済みUnknownと精算済み持続力を対応するケースで保持 |
| 静的・構成 | `check_product.py`、`check_docs.py`、台帳12件、Tauri起動構成4件、Rust・変更UIの整形が成功 |

強制終了は独立レビューの手順から復元した一時スクリプトを使用し、IPC応答の消失は独立レビューと同じ操作を隔離Chromeで再実行した。どちらも統合候補の製品コードや既存の合成fixtureへ変更を加えていない。合成SQLiteとIPv4ループバックを使用し、実推論API、実鍵、利用者DB、費用の使用は0件。

## 残作業

統合差分の独立再レビュー待ち。PR・マージ・マージ後の回帰と worktree 削除は後続工程。統合候補では全Rustワークスペースの回帰、実サービス、実鍵を使う認証、macOS・Linux、WebView2 実画面からの登録は未検証。
