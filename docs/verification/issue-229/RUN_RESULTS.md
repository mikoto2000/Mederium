# #229 住人ファイルの実装・検証記録

## #228 マージ後の結合候補 2026-12-25 JST

PR #251 マージ後の `main a60a65949027d326ba57d23e56fa9fb135cb2c17` を基点に `codex/issue-229-post-251` を作成した。基点の tree `6730bd4df30f35f7f608bb528fcc2811e7e2d9e0` は #228 の独立レビュー対象 `897373f24b987abfbabffeaa45982945474a0788` と一致する。提供された `issue-229-post-250.patch` は合成候補 `c329603c1595c7f2e65af3b0023c5d14e9553db1` と共有 `6acdb050e220c387c684409b0d9db22e26758d22` の Git 差分とバイト単位で一致する。同パッチの38ファイルだけを移し、製品・試験コードは合成候補と一致した。製品・試験 HEAD `cbb437a5fc9e3176f2abe9781aaa6b5cf7944aed`、tree `84d48968443e48631aa1e9266c068e0e42697d13`。

前回の #229 独立再レビューは `f0ea8c5c4b7cdcf5ef8ceeca5f2fda921c4de8ad` の4条件 GO で、最終結合を保留していた。#228 は `897373f` で独立4条件 GO。基点に入った R46／AC137〜140、schema、共有検証記録を使う。[R46](../../product/REQUIREMENTS.md#r46) · [AC137〜140](../../quality/ACCEPTANCE_CRITERIA.md#ac137-140) · [#228 の検証原本](../issue-228/RUN_RESULTS.md)

| #229 の条件 | 結合候補での照合 |
| --- | --- |
| AC1 定義コピー・再取込 | 名前・SOUL・アイコンのファイル往復、新 ID・未参加・モデル未設定、応答喪失から再起動・再取込。初回登録先と追加先を区別し、初回結果の読取りで行は増えない。明示追加だけが別 ID を作る。停止・場切替・古い確認の拒否を AC137 と同じ共有入口で確認した。 |
| AC2 記憶付きコピー | 元の所属を保って別ストアに新 ID で取り込み、先で準備・招待、Fake 正常ターン、通常・臨時 H1、停止・再起動を実行した。A 削除後も B の本人本文・本人位置・出典を照合し、AC139 の同一ストア内明示移住と区別した。 |
| AC3 不正・競合・中断 | 不正な版・破損・合言葉相違、期限・取消、保存競合を拒否した。隔離 Windows 子プロセスの強制終了後に確定名・既存ファイルを保全し、再試行した。AC140 の旧 schema 移行・復旧回帰も確認した。 |
| AC4 原本・非公開・会計 | 本人の判断・発話・H1 整理の入力を別住人から隔離した。取込の消費は0、B の新規実行は B、A の遅延精算は A。AC138 の復旧一覧には元の所有世界が表示される。 |

- 合成候補の Native 123件と同じ集合を再実行し、120件成功、3件既定除外。UI 単体62件と製品ビルド、全 Playwright 73件、変更 UI の Prettier、Rust 整形が成功した。Playwright の初回はブラウザーの名前解決制限がループバックにも適用されたため、試験用のループバックを許可した設定で全件を再実行した。Rust 全ワークスペースは660件成功、29件既定除外。Tauri 起動設定4件、製品構成、文書リンク検査も成功した。Rust は `--locked --offline`、ビルドジョブ2、試験スレッド2、`RUST_MIN_STACK=8388608`。
- ローカル原本は `.workflow-state/issue-229-post-251-native.log`、`.workflow-state/issue-229-post-251-native-cases.txt`、`.workflow-state/issue-229-post-251-ui.log`、`.workflow-state/issue-229-post-251-playwright-final.log`、`.workflow-state/issue-229-post-251-workspace.log`。最終差分は `.workflow-state/issue-229-post-251-review.patch`。
- schema 53 の blob は `05fffcf4cac4f653352315131a9d04f75250be23`。残る実機範囲は Windows の保存・開く・合言葉ダイアログ、実トレイと通知、電源断。既定の隔離試験では OS ウィンドウ操作を行わない。実利用 DB、実 LLM、push、PR 作成、マージは行っていない。今回の結合 HEAD の独立再レビューと本人のローカル受入は別に扱う。

## 独立レビュー後の再検証

レビュー対象は `f2c0e4a6ead1287bb8b8ea046e20f589ada0e555`。共有の記録 `616b629c`、世界・場の保持 `baecb0ca`、配置 `dd1799f`、停止中の選択 `13ef7f17`、受入を共有トランザクションに集約した `6bac6536`、場の lifecycle と通常登録の選択境界を修正した `1006f82d` を取り込んだ。#229 は、共有の保存・選択・観察・H1 処理をファイル境界から使う。[共有検証記録](../issue-228/RUN_RESULTS.md)

| 条件 | 再検証結果 |
| --- | --- |
| AC1 初回登録と再取込 | 同じファイルのプレビューで、初回の住人 ID・世界・場・削除済み状態と、現在の追加登録先を表示する。初回結果の確認は読取りのみ。隔離 SQLite で初回応答を捨て、再起動後に同じファイルを読み直し、Tauri の実コマンドで初回の ID・宛先が返ること、受入記録・コマンドのいずれも増えないことを確認。B で明示した追加登録だけ別 ID。共有の選択 API による世界・場の切替と、元の場に戻った場合も古い確認を拒否することを検証した。 |
| AC2 記憶付きコピーの利用 | A の本人位置 1001 の H1 と 1002 の短期を保護ファイルに保存し、別 SQLite・別世界 ID の B へ取込。B でモデルを設定し、明示的に招待・開始。Fake の正常ターンで B の初回本人位置 1003 を記録し、通常 H1 を 1003、臨時 H1 を 1004 まで確定。取込済み短期と新経験だけを新しい整理範囲に使い、元の整理済み H1 は出典を保った候補として扱う。停止・再起動と A の削除を経た B の再捕捉で、A・B 両方の出典、B の確定本文と会計を照合した。 |
| AC3 中断・破損・取消 | Windows の隔離子プロセスを staging の書込み・同期直後に強制終了。確定名に途中ファイルが現れず、既存ファイルが保たれ、同じ確定名に再試行できた。強制終了直後の一時ファイルはテスト用ディレクトリに残った。未知版、合言葉相違、破損、取消、期限切れ、同一パスの競合は既存試験で確認する。 |
| AC4 私的投影・会計 | Fake が受ける実際の生成入力を記録した。A の私的 H1・短期を B のコピー本人だけが受け取り、B の別住人の判断・発話・H1 整理と通常スナップショットに混ざらないことを検証した。取込は会計消費0。B の開始後の新規消費を B のみに記録し、B の観察後に届いた A の評価応答は A のみに40を一度記録した。元の書出しと先の登録は別ストアで、受入に元退役を接続していない。 |

- 合成試験の原本は [Native IPC](https://github.com/mikoto2000/Mederium/blob/a9efbf8e5aa59a6bbfe81e633b90a3686c25b7cf/crates/mederium-desktop/src/application/resident_files.rs)、[共有選択](../../../crates/mederium-desktop/src/resident_portability/tests.rs)、[連結 H1](../../../crates/mederium-desktop/src/memory/resource_runner/tests/resident_file_lifecycle.rs)、[Windows 中断](../../../crates/mederium-desktop/tests/support/resident_file_interruption.rs)、[Fake UI](../../../ui/tests/e2e/resource-app.spec.mjs)。
- 最終共有ベースは `1006f82d708fb8c24cd9b361373da2cb8a370d2d`。製品と試験の HEAD は `3e2db07430c79927e37066abb542090ecb02e9e9`、tree は `e9e67f08e7369261a22fb5974b2c75740a5c1edf`。レビュー対象からの製品・試験差分は65ファイル、4094行追加・382行削除。最終共有ベースからの製品・試験差分は36ファイル、6397行追加・70行削除。作成基点は `6369824d93156600164c077032c711d660f8d9ea`。
- 最終共有版で Rust 重点4件、Windows 向け Native 3件、DEV の memory-inspector 型検査、UI 61件、製品ビルド、Tauri 起動設定4件、Fake Native のファイル操作1件、複数世界 UI の 500px・1182px の2件、文書と製品構成検査が成功。既存のレイアウト全件スモークは最初の Chrome 起動がタイムアウトし、該当する複数世界シーンを標準 Playwright で再実行した。全ワークスペースは、製品コードが同一の `3dd0375` で614件成功、29件は既定の ignored。最後に広げた私的入力テストは `3e2db07` の Rust 重点回帰で成功した。
- ローカル原本は `.workflow-state/issue-229-replay-red.log`、`.workflow-state/issue-229-scope-red.log`、`.workflow-state/issue-229-review-final-workspace.log`、`.workflow-state/issue-229-review-final-privacy.log`、`.workflow-state/issue-229-review-final-native.log`、`.workflow-state/issue-229-review-final-ui.log`、`.workflow-state/issue-229-review-final-scope-ui.log`。
- `origin/main` の `0967aad` との読み取り専用比較では、`generation2/recovery.rs`、`resource_player.rs`、`resource_player/management.rs`、`check_product.py`、`ResourceApp.tsx`、`ResourceManagement.tsx`、`platform/resourceTauri.ts`、`resourceApplication.ts`、`resource-ui.html`、`resource-platform.test.mjs` の10ファイルが競合する。共有の台帳と検証記録へのリンクはこの枝で検査済み。レビュー対象からの patch は `.workflow-state/issue-229-independent-review.patch`、最終共有ベースからの patch は `.workflow-state/issue-229-final-shared-review.patch`。
- Windows OS が表示する保存先・開く・合言葉ダイアログの実操作は未確認。既存の隔離 proof 起動では住人ファイルは無効。Native コマンド試験は隔離 DB とファイルを使い、OS のダイアログで選択した後に相当する状態から実行した。OS の電源断は未実施。利用者 DB、実 LLM、有料 API、外部送信、push、PR 作成、マージは行っていない。

## 2026-12-24 JST 本人確認後の初回実装・検証

住人ファイルによる操作は、定義のみと記憶付きの両方をコピーとする。書出しと取込で元の住人・記憶・参加を変更しない。先には別 ID の住人を未参加・モデル未選択で登録する。同じファイルの再試行は保存済み結果へ戻り、明示的な追加コピーは別 ID を作る。利用者が持ち帰る受入票と元の退役操作をファイル経路から外した。同一ストア内で明示する移住は #228 の別経路。[共有実装契約](../../design/RESIDENT_TRANSFER_IMPLEMENTATION.md)

- 共有の捕捉 `1eec142`、永続受入 `b58459b`、再書出し時の来歴維持 `ad2541e` を再利用した。書出しは読取済みの共有スナップショットをファイルに変換する。先の SQLite には schema 55 の共有書込みを使い、#229 の SQLite 書込み実装を追加していない。既存結果の確認は受入処理と同一の指紋計算を使う。
- 記憶ファイルの v1 manifest は `scope=memory`、`intent=copy`、`snapshotVersion=1`。旧試作の移住指定、未知版・未知 intent、改変を拒否する。共有捕捉の状態照合値は説明用の元メタデータで、元の操作許可やロックには使わない。age v1 の合言葉方式と有限上限を維持し、合言葉・選択パス・私的記憶を通常 IPC に返さない。
- 定義のみコピーは従来の ZIP v1 と未評価登録を維持。記憶付きコピーは評価由来、確定元気、本人位置、H1 本文と出典、本人が保持する短期経験を保存する。元の会計・実行権限・旧公開イベントは持ち越さない。受入側の既存の準備・招待・観察開始は利用者の明示操作。

### 初回実装の受入条件

| 条件 | 合成データで確認した結果 |
| --- | --- |
| AC1 定義コピー | Unicode・CRLF・アイコンの往復と検査、隔離 SQLite に別 ID・未参加・未評価・モデル未設定で保存。同一ファイルは登録済み結果を返す。 |
| AC2 記憶付きコピー | 停止中の A から確定評価・負の元気・本人の H1 と短期経験を捕捉し、保護したファイルを別 SQLite の B に登録。再起動後の H1・本人位置・出典を照合した。明示した追加コピーは別 ID。B からの再書出しでも A の評価参照と本人経験の出典を保持した。共有の合成テストは元の H1 境界が 1501、先の公開ターンが 2 の場合の本人位置 1502、再取り込み防止とコピーごとの独立も確認した。 |
| AC3 確認・取消・再試行・破損 | 旧移住指定や未知版、破損、合言葉相違、照合値の不一致を拒否。保存の競合は同一パスに一件だけ確定。プレビューは期限付きで取消でき、確認前の書込みは0件。応答喪失後の同じ操作と同じファイルは既存結果を再利用する。Fake UI で明示登録、取消、追加コピーと元のカードの維持を確認した。 |
| AC4 原本・非公開・会計 | 元の参加・捕捉状態・既存実行を維持し、先の旧実行・旧予算期間・旧公開イベントは0件。通常 IPC の選択パス、合言葉、私的記憶の入力を拒否。別ストア A を削除しても B の住人・記憶・イベント・予算・checkpoint を保持。同一 SQLite の複数世界では全体削除を安全に拒否。選択を B に変えた後の遅延結果は A の会計に一度だけ記録し、B に混ぜない。 |

### 初回実装の検証結果と差分

- 製品コードと回帰テストの HEAD は `bc54e819f4f6732b9d2ee2c7fea07381971f5451`、tree は `5aa0bbb5d181b26807baa7cd238ce834caf78cc5`。共有 `ad2541ee01964101f66bffc86f388fee8435d6d3` を基準に、検証記録を除く製品・テスト差分は31ファイル、5042行追加・53行削除。レビュー用 patch は `.workflow-state/issue-229-copy-review.patch`。
- Rust の全ワークスペースは605件成功、28件は既定の ignored。Windows app-shell の Tauri モック登録テスト1件、DEV の memory-inspector 型検査、Rust 整形、製品構成、起動設定4件、UI 59件、製品ビルド、Fake Native の Playwright 1件が成功した。ローカル証跡は `.workflow-state/issue-229-copy-workspace-final.log`、`.workflow-state/issue-229-copy-shell-final.log`、`.workflow-state/issue-229-copy-ui-final.log`、`.workflow-state/playwright-results/.last-run.json`。
- セキュリティ確認では Native がパスと合言葉を扱い、上限付きの復号・検証後も記憶付きスナップショットを Native に保持する。IPC のプレビューは定義と登録確認用の状態だけを返す。既存ファイルを置換せず、受入の一括保存は共有トランザクションを使う。現行方針への変更で追加した依存パッケージは0件。既存 UUID の serde feature を有効化した。ライセンス確認の詳細と未確認の配布条件は下の履歴に記録した。
- Windows 実機の保存・開く・合言葉ダイアログを通す手動往復、保存中の OS 強制終了、進行した main との統合後回帰は未実施。main `15321ea` との読み取り専用の差分比較で `docs/product/OPEN_ISSUES.md` に競合を確認した。利用者 DB、実 LLM、実観察、外部送信、push、PR 作成、main への統合は実施していない。

- 初回実装時の文書リンク1件の保留は、共有検証記録 `616b629c` の取込みで解消した。

## 方針変更前の検証記録

2026-12-24 JST。対象は個人が管理するローカルストア。実装基点は `origin/main` の `6369824d93156600164c077032c711d660f8d9ea`。定義ファイルの製品入口と記憶付きファイルの合成検証まで進めた。記憶付きの製品入口は共有の捕捉・永続受入・退役が揃うまで閉じる。製品コードと回帰テストの HEAD は `63380724b5491454647f15c1c146625ae6f7fd47`、tree は `904161ba5adb76796feccff4c664b498bca5384f`。[共有実装契約](../../design/RESIDENT_TRANSFER_IMPLEMENTATION.md)

## 実差分と仕様判断

製品コードの #229 差分は共有 `126c8b7` 基準で32ファイル、4933行追加・33行削除。共有依存を含む `6369824` 基準では61ファイル、7006行追加・136行削除。レビュー用 patch は `.workflow-state/issue-229-review.patch`。

- 定義 ZIP v1、保存ダイアログ、5分の Native プレビュー、停止・世界・場・版の再照合、登録・既存結果の取得を追加した。SQLite の受入は #228 `88c33b0` のトランザクションを使う。#229 はプレビューと応答喪失時の既存結果に必要な読取入口を追加した。定義 ZIP に来歴照合用の不透明な元ストア・世界・任意の場・住人 ID を加えた。共有の重複判定が元ストアと packageId の組を使うため。
- 記憶付きファイルは age v1 の合言葉方式とし、ZIP・manifest・JSONL を有限に読み込む。評価と H1 は #228 の `0b1161b`、`e7480a1` の型と検証を使う。確定した持続力、元気、評価由来を照合し、既知の暫定容量は共有契約に従って暫定のまま保持する。元の実行 ID はファイル用の安定した不透明参照に変換し、再書出しで保持する。
- 受入票は #228 の簡素案に合わせて一枚とした。先での新規登録は未参加で、元の退役前にも先の明示操作で準備・招待・開始できる。元の退役は先の住人を利用者が確認してから確定する。票は package key・内容・受入先ストア・受入 ID の照合用。第三者の本人性やストア間の同時稼働排他は保証対象外。
- 追加の互換性確認では、#229 の別ストア境界を試験した。同一 SQLite の多世界削除、本人位置を採番する永続処理、世界切替中の複数実行の帰属は共有側の実務範囲。

## 受入条件

| 条件 | 確認した範囲 | 残作業 |
| --- | --- | --- |
| AC1 定義の往復 | Unicode・CRLF、アイコンの画素とメタデータ除去、隔離 SQLite への新 ID・未参加・未評価・モデル未設定での登録。同一ファイルの再取込と既存操作結果の読取。 | Windows の実ダイアログを経由した手動往復。 |
| AC2 記憶付き複製・移住 | 合成ファイルで元気の負値、本人位置、H1 本文・範囲・出典、ゼロ件の正常ターン、本人の一人称投影を照合。A の整理済み境界 1009 を保ったまま、B のローカルターン 3 と区別した本人位置 1010 の経験だけを再書出しできることを検証。 | #228 による捕捉・永続受入・元退役・本人位置採番への結線。共有の位置採番 fixture は有り。実際にファイルを登録した住人の通常／臨時 H1 と、稼働・再起動を通した複製／移住の成立。 |
| AC3 破損・競合・中断 | 未知版・未知項目・件数不一致・UTF-8 不正・暗号文破損・合言葉不一致・照合値違いを拒否。既存ファイルを上書きせず同一パスの競合は一件だけ成功。期限・取消・単回使用と Fake UI の明示登録・受入票・元退役操作を検証。 | 共有の保存準備・再発行・元の状態変更・取消／退役競合と、中断を挟む実 DB での復旧。 |
| AC4 非公開・原本・会計 | 合言葉は Native 入力だけ。通常 IPC のパス・合言葉・記憶の混入と外部オリジンを拒否。別 SQLite ストア A の世界削除後、再起動した B で住人・イベント・本人経験・予算・checkpoint・定義受入 receipt を保持。 | 同一 SQLite 内の対象限定削除と記憶付きの会計・公開面・他者投影のエンドツーエンド判定。 |

関連要件は R01/R02/R05/R06/R07/R09/R10/R14/R23/R26/R29/R30/R32/R35/R36/R41/R42、NFR01。正式な新規 R/AC/IMP 番号の割当ては共有レビューで行う。

## 追加互換性確認

- `purge_world.sql` は現役一世界のテーブル全体を対象にする。現行 schema 52 の `worlds.singleton UNIQUE CHECK(singleton=1)` により、同じ隔離 SQLite への第2現役世界は一意制約で拒否した。共有の `a95b3e8` を適用し、別世界の現役行・checkpoint・ターンや住人等がある場合は purge 前に拒否する。共有の合成 A/B 試験は同一 DB の拒否と B の保全を確認する。#229 の独立ストア試験では A を削除でき、B の状態は削除直後に一致した。B の再起動では既存仕様どおり Paused・実行意図0となった。
- 共有の `2db104f` により、`memory/h1.rs`、`memory/commit.rs`、本人投影・DEV 検査が受入者ごとの位置で読む。合成の既存 H1 境界 1501 に対して、B の公開ターン 2 の本人経験を位置 1502 に一度だけ割り当てる。再処理、ロールバック、再起動、複製先の独立、公開番号2の維持を共有 fixture で検証する。ファイルから検証済み H1 と評価を永続受入し、このカーソルを作る共有入口は未接続。
- 共有 `70ac710` は世界・場を `TurnPreparation` と archive に持たせ、準備とドラフトの再照合に使う。#229 はプレビュー時の宛先を確認 ID に保持し、登録時に現在の画面選択から引き直さない。共有枝の `5a8c975` は公開履歴の世界・場による読取を追加している。共有 `126c8b7` の隔離試験では、選択を B へ変更した後の A の遅延結果について、A の消費40を一度だけ記録し、B の会計と公開履歴を維持した。試験は合成の選択マーカー変更によるもので、多世界の観察 UI は対象外。

## 検証と依存

- `1447a2b` までの Rust 全ワークスペースは596成功、28既定 ignored。既存 CI の `RUST_MIN_STACK=8388608`、`CARGO_BUILD_JOBS=2`、`--locked --offline`。最初の既定スタック試行では既知の互換 Responses 試験が `STATUS_STACK_OVERFLOW`。次の試行では schema 53 適用後の旧版 fixture を巻き戻さず失敗し、#228 `f4fc66e` を適用後に全件通過した。
- 追加の互換性2件は個別に成功。B の初期 fixture は既存サンプルと同じ ID だったため、別 ID の現地定義で組み直した。B の checkpoint は削除直後の完全一致と、再起動に伴う既存の Paused への遷移を別に照合した。
- 通常 Windows app-shell 型検査成功。Tauri モックの許可リストと不正入力拒否は1件成功。UI は59件成功、製品ビルド・Prettier 成功、隔離 Chrome の Fake Native 操作1件成功。製品構造・起動設定4件・資料リンクも成功。
- 共有削除ガード適用後にファイル・互換性15件、削除5件、定義6件、会計／保存41件が成功。本人位置切替後の DEV 本人検査の型検査と通常 IPC モック1件が成功。共有のスコープ・遅延結果・公開履歴3件は最新コードで成功。"059e00b" では本人位置切替と schema 54 を含む全ワークスペース 601成功、28既定 ignored、起動設定4件成功。後続の "6338072" では選択・遅延結果3件に加え、公開面とターン確定の既存回帰11件が成功。ローカルログは `.workflow-state/issue-229-rust-final.log`、`.workflow-state/issue-229-native-registry.log`、`.workflow-state/issue-229-compatibility.log`、`.workflow-state/issue-229-combined-compatibility.log`、`.workflow-state/issue-229-rust-with-shared-cursor.log`、`.workflow-state/issue-229-shell-and-inspector-final.log`、`.workflow-state/issue-229-late-result.log`、`.workflow-state/issue-229-public-history-regression.log`。
- age 0.13.0 と zip 9.10.1 は既定 feature を無効化。合言葉方式以外の age 受入と、Stored 以外の ZIP を拒否。アーカイブを展開せず Native で処理し、age の計算費用上限を制限した。tempfile 3.27.0 は既存 lock 版を使用し、同ディレクトリに staging を作成して既存ファイルを置換せず確定する。Windows の合言葉入力は既存 windows-sys 0.61.2 の CredUI を使用し、保存しない指定を渡す。
- Rust lock は84パッケージ追加、既存版の削除・更新0。追加分の Windows 到達は82件、取得した宣言 MSRV の最大は1.89。直接使用する age・tempfile・windows-sys は MIT OR Apache-2.0、zip は MIT。RustSec キャッシュ `55e1c3df`（2026-11-21）で追加・直接使用版を照合。既知の影響範囲に一致する脆弱性は見つからず、`basic-toml` の保守終了通知は age のローカライズ用 proc macro に到達する。キャッシュ以降と配布 NOTICE の確認は残る。一部の推移クレートはパッケージにライセンス本文のファイルを含まないため、配布前に配布元を追加照合する。[age v0.13.0 MIT](https://github.com/str4d/rage/blob/v0.13.0/LICENSE-MIT) · [保守終了通知](https://rustsec.org/advisories/RUSTSEC-2026-0374.html)
- 利用者 DB、実 LLM、有料 API、実観察での確認は対象外。転送内容の外部送信、push、PR 作成、main への統合は行っていない。共有コミットは #229 専用ブランチのローカル依存として取り込んだ。
