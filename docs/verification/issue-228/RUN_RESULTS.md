# #228 実装と検証の記録

## #250 統合と AC2 復旧一覧の所有世界 2026-12-25 JST

基点は #220 PR #250 を取り込んだ `b9d254ecd5f7146c304572846fcc3bb4bb4dc87c`。#220 の R45／AC132〜136 を維持し、#228 の Issue AC1〜4 を製品の R46／AC137〜140 に対応させた。#249 の schema 53 の blob は `05fffcf4cac4f653352315131a9d04f75250be23` を維持した。

| 条件 | 検証内容 |
| --- | --- |
| AC1／AC137 | 画面・トレイとも選択した世界と場の現在値を使う。同世界の別の場の旧ターン、再試行 Unknown と一時停止チケットを切替先に引き継がない。通知からの復帰リクエストを一度だけ消費し、宛先と現在の世界・場・世代が一致しない場合は箱庭に開く。 |
| AC2／AC138 | 実行時に保存された世界 ID と現在読める世界名を復旧一覧、Unknown 確認、既知未精算の操作に表示する。同じ接続・モデルで各世界に両状態を作り、B 選択中に A の Unknown 13 と既知11を精算して A の消費だけが24増え、B の消費・未精算・Unknown は維持された。精算の入口は従来どおり実行 ID またはその確認票。画面から世界 ID を指定して会計先を変える経路は追加していない。対象限定の世界削除も再検証する。 |
| AC3／AC139 | 場移動後の再招待、明示移住の一括確定、独立した複製と出典保全を維持する。#229 ファイル取込では元の住人を維持する。 |
| AC4／AC140 | 版52／53からの合成移行、ロールバック、#216 の通常観察再試行での Unknown と Fresh の再試行区別、#220 トレイの停止・復旧との接続を確認する。 |

単体 UI の Red は `.workflow-state/accounting-ui-red.log`。既知未精算と Unknown の2件で所有世界の描画を欠くことを確認した。Green は `.workflow-state/accounting-ui-green.log` の59件。Playwright の画面62件と場切替・レイアウト20画面は `.workflow-state/accounting-playwright.log` と `.workflow-state/post-250-layout.log`。#229 合成の UI 単体62件、製品ビルド、Playwright 63件は合成 worktree の `.workflow-state/post-250-ui.log` と `.workflow-state/post-250-playwright.log`。

- #228 の製品・全体回帰の対象は `93946b0a1cb688729ff6524ebeb766b9849370d6`、tree `7aeb1f5346aea5ceb04cd5ded98fb6e4859d1e3e`。全 workspace 642件成功、28既定 ignored。追記 `6acdb050e220c387c684409b0d9db22e26758d22` は Windows 試験コードの復帰リクエスト連番を合わせた。証跡は `.workflow-state/post-250-workspace.log`。
- #229 合成の最終検証対象は `c329603c1595c7f2e65af3b0023c5d14e9553db1`、tree `5d0b3a6695cc9e30e2fcec313831b14dd99ad784`。Windows app-shell の Native 重点120件成功、3既定 ignored。ファイル IPC の fixture とトレイ fixture の初期化を共存させた。Rust の証跡は合成 worktree の `.workflow-state/post-250-native-final.log`。
- UI の世界名と世界 ID は元実行に対応する読み取り専用の投影。接続確認は世界予算外と表示する。観察の通知・トレイと会計の表示で、資格情報・非公開記憶・モデル応答を追加公開しない。製品構成・資料参照・整形が成功。利用者 DB、実 LLM、Windows 実トレイ・実通知・ファイルダイアログの操作は未検証。独立再レビューの判定と push・PR 作成・マージは後続。


## #249 を含む独立再レビュー指摘の修正 2026-12-25 JST

基点は `65db3c315b6086524daafbc0bc800659d48858da`。#249 の schema 53 は Git blob `05fffcf4cac4f653352315131a9d04f75250be23` と一致し、#228 は版54〜64を追加する。以前の記録の版53〜62は #249 を取り込む前の試験用番号。合成した #229 ファイル固有の37ファイルの差分は製品のファイル入出力・受入照会・画面に限り、migration を追加しない。

| 受入条件 | 最新 main に対する再検証 |
| --- | --- |
| AC1・D1 選択と運転状態 | 正しい明示スコープの場を画面選択と独立して準備する。別の場の休眠更新は選択中の lifecycle を変更しない。停止・再選択・再起動を隔離 fixture で照合する。 |
| AC2・D2 帰属と削除 | 場を作る前に適用したテーマを最初の場が引き取る。A 削除で A の公開待ち・再試行リンクだけが消え、B のテーマ・会計・接続隔離証拠は残る。元の使用量と Unknown は元の実行に留まる。 |
| AC3・D3 住人の移動、移住、複製 | 元の住人 ID で再招待できる。同じストアの記憶付き移住は元の退役と一括確定し、複製・ファイル取込は元の住人を維持する。 |
| AC4・D4 旧版互換と通常経路 | schema 52 / 53 の確定履歴・本人記憶を移行し、矛盾時は開始版に戻す。通常観察の再試行は A の新実行 ID を使い、運転世代・停止・切替・再起動を越えて送信できないことを照合する。Fresh は汎用生成再試行を行わない。 |

### 検証の証跡

- #228 の製品・試験対象は `a1281543f5c218ca3b159ca4dbb1e4726d1f663a`、tree `ff836fb4a90ce2c17782522e2d7b3b062bc3949f`。全 workspace 630件成功、28既定 ignored。UI単体59件、製品ビルド、製品構成・資料参照・Rust整形、Fake IPC の Playwright 20画面が成功。仮想時間ハーネスでは reasoning シーンで結果が返らず、同じ画面を実時間の隔離 Playwright で再実行した。
- #229 合成の対象は `27f90917357f10805eefb7bbdd24e056d702c497`、tree `e9057da176c413b7f5d2ab892329fb3cfd9f1a98`。Native 重点106件成功、2既定 ignored。UI単体62件、製品ビルド、Playwright 60画面が成功。保護付きファイル経由の本人H1、元住人保全、再取込、主要IPC、通常観察と Fresh の再試行区別を含む。
- #228 の証跡は `.workflow-state/schema-53-blobs.log`、`.workflow-state/post-249-workspace.log`、`.workflow-state/post-249-layout.log`、`.workflow-state/post-249-ui.log`。#229 合成は別 worktree の `.workflow-state/post-249-native.log`、`.workflow-state/post-249-playwright.log`、`.workflow-state/post-249-ui.log`。いずれも合成データと Fake 経路を使用。

独立再レビューの `unplaced-theme.log` で、場作成前に適用済みのテーマを含む世界削除が `Storage` になることを確認した。`schema-53-collision.log` では旧候補が版53のストアを `Conflict` で拒んでいた。利用者 DB、実 LLM、実観察、実 Windows ダイアログ・通知は対象外。初版は一度に一場の観察。push、PR 作成、マージは独立再レビューの判定待ち。

## #248 を含む main での再検証 2026-12-25 JST

検証中に `origin/main` が #248 の `469bd3e54e16d4189e0e9072773431a725723ba9` に進んだ。以下の検証済み差分を `codex/issue-228-post-248` に競合なしで適用した。製品・テスト対象は `7354cd587ed6d835f8712e9221707b058f25a5b5`、tree `85148b92a3375641d2e1c7d2bdcbd1f5a1bb62d3`。#229 固有の37ファイルの差分は別の `codex/issue-228-229-post-248` に競合なしで適用した。合成対象は `daf7704c5c256577a9f3e8ecd6a2d6dc0463cf29`、tree `221181d4c0ac8832c71aa867dec575aed07be74f`。

- #228 単体で UI 単体59件、製品ビルド、整形・製品構成・資料検査、遅延履歴と場切替を含む Fake IPC の Chrome 画面20件が成功。証跡は単体 worktree の `.workflow-state/post-248-ui.log` と `.workflow-state/post-248-browser.log`。
- #229 合成で UI 単体62件、製品ビルド、製品構成・資料検査、Fake IPC の Playwright 60件が成功。#248 のモデル形式確認、ページング、住人ファイル取込後も元の住人を保つ経路を含む。証跡は合成 worktree の `.workflow-state/post-248-ui.log` と `.workflow-state/post-248-playwright.log`。
- #228 単体の `cargo test --workspace --locked --offline -j 1` は615成功、28既定 ignored。実 LLM を使わない既存500ターンの loopback Fake、対象世界の実削除、版52の移行とロールバックを含む。単体 worktree の `.workflow-state/post-248-workspace.log` に記録。
- #229 合成の Windows Native 重点回帰は92成功、2既定 ignored。IPC 権限、#241 の停止復旧、#247 の登録・取得、#248 の形式確認、保護付きファイル経由の H1 維持を含む。合成 worktree の `.workflow-state/post-248-native.log` に記録。


## 独立レビュー指摘の再検証 2026-12-25 JST

起点は `origin/main` の `dd19a5081eb5f734605c798c167b779d788e67b6`（#247）。`codex/issue-228-rereview` にレビュー対象 `74751651` の差分を適用し、11ファイルの競合を解消した。#241 の製品起動時の停止状態、#245 の観察ログのページングと導線、#247 のモデル取得・料金確認・登録同意の契約を保持した。最初の検証対象は `4bec6f47239993cef858773a46ead45c162ba1d2`、tree `4cdf0eba1e5e82215851f92d99cb002300deec42`。Native IPC 回帰を受け、場が未作成の選択世界では既存どおり住人の在席状態を返す修正を `b678404df4196e232b21947bb352d733daf122bf`、tree `6b67ec742dea8274ea2898109fdffb2eb7ae4a8c` に追加した。

| 受入条件 | レビュー指摘に対する差分と隔離検証 |
|---|---|
| AC1・D1 選択、停止・復旧 | 一度一場の実行権を coordinator が管理する。Native の観察サイクルの宛先を世界・場に束縛し、場別の停止理由・実行世代・復旧ターンを保存する。合成 A/B で切替制限、再起動後の選択と元の checkpoint、割り込まれたターンの帰属を検証する。 |
| AC2・D2 帰属、会計、公開、削除 | 履歴とページカーソルを場に絞る。A1→B2→A3 の履歴を A の 1→2 の順で読む。Fake の遅延 A 応答を元の会計に一度だけ精算し、B の公開履歴に載せない。Fake IPC 画面でも A 履歴を保留して B に切替後に応答を解放する。対象世界の削除後も B の住人・出来事・本人経験・予算と保留・checkpoint、移住／複製先の記憶を保持する。 |
| AC3・D3 移動、移住、複製 | 同じ住人IDで移動し、元の退席と管理投影を同一トランザクションで更新する。通常の招待から移動・切替・再招待を合成ストアで検証した。異世界移住は受入と元の退役を一括確定し、失敗時は両方を戻す。複製元の在席、先の新ID・未参加、確定元気、評価、本人記憶と出典を区別する。 |
| AC4・D4 旧版互換と通常経路 | schema 52 の合成DBから、帰属が一意の公開履歴と旧 `compacted_through`・H1 の出典ターン／場／イベントを再起動後に読める。帰属が矛盾する場合と生存する場を特定できない場合は、全 migration を戻して版と旧データを維持する。 |

#229 の合成検証では、`1006f82d708fb8c24cd9b361373da2cb8a370d2d` から `f0ea8c5c4b7cdcf5ef8ceeca5f2fda921c4de8ad` までのファイル差分を同じ修正版に載せた。製品構成検査、UI 型の再公開、Fake IPC fixture の3ファイルの競合を両方の契約を保つ形で解消した。共有捕捉・受入型と schema を再利用する。#229 の受入結果の照会と宛先表示名は合成側の追加。#241 の起動 IPC fixture ではファイル操作を無効にし、合成時にその初期化を補った。 完了済みの別ストアを開き直した場合も元の明示停止を維持するよう、#229 の旧 fixture の期待値を #241 に合わせた。合成対象は `b4fa4049fbcac32480946f9f0091f17924bb5ef5`、tree `a6d1e7abf3ccc5dc24220f8789c1fa707fe810bb`。ファイル取込後も元の住人の所属・参加を維持する。元が退役するのは #228 の同一ストア内の明示移住。


### 検証コマンドと証跡

- 最初の #228 統合版の `cargo test --workspace --locked --offline -j 1` は605成功、28既定 ignored。Windows のテストプロセスが既存設定の8 MiBで強制終了したため、`RUST_MIN_STACK=33554432` で再実行した。実 LLM を使わない500ターンの既存 loopback Fake も成功した。証跡は `.workflow-state/rereview-workspace-stack32.log`。 場を作る前の登録を修正した `b678404` でも同じ全ワークスペースを再実行し、605成功、28既定 ignored。証跡は `.workflow-state/rereview-workspace-final.log`。後続の `5cd5ff7` は削除のテスト強化のみ。
- `5cd5ff7584a3f19d84ed936d4a7cf486ae4bf14a`、tree `de985b112093b2ba36396d6179fac6a6726f8f0d` では、無効化を拒否した時点と削除を実際に確定した後の両方で、同じストアの B の住人・履歴・本人経験・予算・保留・checkpoint が同一であることを照合した。追加の削除テスト1件、`memory-inspector` の読み取り専用回帰2件が成功。証跡は `.workflow-state/rereview-committed-purge.log`。#229 の合成パッチはこのテスト追加後の対象にも `git apply --check` が成功した。
- #228 の `npm test` 59件、`npm run build`、`cargo fmt --all --check`、`python scripts/check_product.py`、`python scripts/check_docs.py` が成功。Fake IPC の Chrome 画面は20件成功。標準ハーネスの既定10秒で reasoning シーンの結果が返らなかったため、仮想時間40秒の一時ハーネスで再実行した。遅延履歴と場切替は標準枠の1182px・500pxでも成功した。証跡は `.workflow-state/rereview-ui.log`、`.workflow-state/rereview-browser.log`、`.workflow-state/rereview-browser-40s.log`、`.workflow-state/rereview-scoped-stop.log`。
- #229 合成の `npm test` 62件、製品ビルド、製品構成・資料検査、Playwright の53件が成功。ファイル取込時の明示確認・元住人保持・再取込、履歴の遅延応答、最新のモデル登録を含む。合成 worktree の `.workflow-state/rereview-ui.log`、`.workflow-state/rereview-playwright.log` に記録。
- 同じ合成対象で `cargo test --locked --offline -j 1 -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib --no-run` から Native テストを選択し、83成功、2既定 ignored。起動・登録・IPC 権限、場別停止と復旧、対象限定削除、保護付きファイルから保存→再開後の本人 H1→元世界削除の回帰を含む。Windows の部分ファイル中断を子プロセスで検証した。証跡は合成 worktree の `.workflow-state/rereview-native-focus-final-b4fa404.log`。

Windows の OS 停止通知の実表示・クリック、実 LLM、利用者 DB、実観察は未検証。並行観察は将来の実行形態とし、この版で実行する場は一度に一つ。#228 の差分に依存追加はなく、通常 IPC の既存オリジン・権限と私的記憶の Native 境界を維持した。push、PR 作成、マージは独立再レビュー後の工程。

## 2026-12-24 の実装・検証履歴

2026-12-24 JST。着手時に取得した `origin/main` は `6369824d93156600164c077032c711d660f8d9ea`。専用ブランチは `codex/issue-228-multiple-worlds`。[共有実装契約](../../design/RESIDENT_TRANSFER_IMPLEMENTATION.md) が #229 との分担、ファイル取込時に元住人を維持する方針、担当する永続境界を定める。

## 実差分

| コミット | 実装と証拠 |
|---|---|
| `3f3c13e0de0334dab60e634dbef8e0eae1ac30aa` | 共有型・不変条件・受入／退役境界を文書化。設計差分を OPEN_ISSUES に記録。 |
| `88c33b00c9d151b6a8edde7ac6c053ed3b14fb43` | 定義ファイルを受け取る Native 保存境界と schema 53。新ID・未参加・評価待ち・モデル未設定、同一内容の再試行、明示追加コピー、世界削除後の受入参照。隔離 SQLite 3件で版52からの変換・再起動・失敗時ロールバックを含めて照合。 |
| `0b1161bd4a776317ba96179cdbd2c784f92f9fdd` | H1 の正準本文・本人位置・出典の Native 入力検証。既存H1の byte/sidecar 判定を再使用。空 head、経験ゼロターン、E999/E1000、破損した範囲や照合値を検証。 |
| `70ac7104f713b8ff0c7ae1c42f3d4d7af0bd0a8f` | Native ターン準備・ドラフト・確定の世界／場を固定。新規ターンの archive に場IDを保存。異なる世界／場の拒否、従来入口と同じ準備、既存の送信許可と保存後の所有を隔離fixtureで確認。 |
| `e7480a1c2e49be11e771c3b38ae56ccf931bed08` | 転送評価の Native 検証。確定元気0・負値、SOUL、評価方式と版、暫定容量と確定容量を照合。H1と評価の共有型を組み合わせた検証入口を追加。 |
| `5a8c975cc4c833682049136a91a216e871471163` | 選択世界・場の公開履歴の絞り込み。別世界・場の合成発話が混ざる Red を再現し、先の組に一意に帰属できる旧履歴を含めて Green を確認。 |
| `f4fc66e7e07d732e4d965464269bcebab5d51dfa` | 既存の旧版再現 fixture を schema 53 の巻き戻しに対応。最初の全回帰で再現した旧版の再適用失敗に対する試験コード上の修正。 |
| `a95b3e87faf10f77f877ca18bfa4272bf9875e1e` | 別の現存世界・checkpoint・帰属不明の履歴があれば単一世界用 purge を拒否。空の世界Bがある場合でも削除前の無効化処理を呼ばない。住人・本人経験・イベント・予算・checkpoint を持つ B の内容を拒否の前後で照合。 |
| `2db104fc5b04d06fe1560e08d7fa0acf5581e9e2` | schema 54 の住人別メモリカーソルと位置。H1 計画・確定・保持量・本人投影・DEV 読取りの比較を本人内位置に統一。合成 E1501 の受入済み頭部に対して、B の公開ターン2を本人内位置1502にし、再起動・再適用・ロールバック後の投影と H1 計画を照合。 |
| `126c8b73e5cf687e8028e7e680ddc90c78f20a31` | 合成ストアで選択印を A から B へ切替後、A の古いドラフトが新規送信に使えず、送信済み応答の使用量40がAだけに計上されることを Fake で照合。再精算でも一重で、B の履歴に A の結果を公開しない。製品の複数世界 UI は検証範囲外。 |
| `1eec142b3b8611ef10259fa4ab5039caf3634584` | 明示停止中の住人から出典・確定評価・元気・H1・本人の短期経験と状態照合値を Native で捕捉。元の状態や設定は変更しない。 |
| `b58459b8593f5682156d96478291b3b4c9c8f865` | schema 55 と `accept_remembered_package`。先の新ID・評価・元気・記憶・保留0・未参加・モデルなしを一括保存。取込の再試行、再起動後の本人投影、通常画面の記憶非公開を検証。ファイルの書出し・取込はコピーとして元の所属・参加を維持する。 |
| `ad2541ee01964101f66bffc86f388fee8435d6d3` | 取込済み住人の再書出しで、評価と H1・短期経験の元出典を保持。保存途中の失敗では受入記録と新住人を一括してロールバックする。明示的にモデルを選択し招待した後、次の観察準備の本人入力と H1 計画に持越し記憶が入ることを隔離fixtureで確認。 |

公開履歴と旧版 fixture 修正までの全 workspace 回帰は `f4fc66e7e07d732e4d965464269bcebab5d51dfa`、tree `5c819073da8f89d3dc3f0f430e7731dda86d6f4d` に対して584成功、28 ignored。Windows では既存CIと同じ `RUST_MIN_STACK=8388608` を使用。転送とターン準備の Red は入口／型の欠落、公開履歴の Red は別世界・別場発話の混入、世界削除の Red は空の B を見落として削除前の無効化処理に到達したこと、記憶位置の Red は専用テーブルの欠落。既存依存のみを再使用した。

schema 54 と追加の互換性検証を含む `126c8b73e5cf687e8028e7e680ddc90c78f20a31`、tree `9d0864e96361223817176a0e129fa942cbf656b7` では workspace 588成功、28 ignored。`memory-inspector` の既存読取り2件と `experiment-dev` の記憶観察2件も成功。schema 55 を含む製品・試験対象は `ad2541ee01964101f66bffc86f388fee8435d6d3`、tree `e1312e5978fb89e979eaeb2b8e6a3d118bad7709`。この対象で `cargo test --workspace --locked --offline -j 1` は590成功、28 ignored。schema 55 でも `memory-inspector` 2件、`experiment-dev` の記憶観察2件が成功。いずれも隔離した既存読取りの回帰で、取込済み短期経験の DEV 個別表示は後続範囲。

検証中にローカルの `origin/main` は `55508ab66ab0ebd468590785628230d58b7742b2` に進んだ。#209／#213／#222 などの取込み後の差分と読取り比較し、OPEN_ISSUES の加筆位置を調整した。統合後の tree に対する回帰はレビュー工程に残る。

## 製品経路の追加差分

| コミット | 実装 |
|---|---|
| `baecb0c` | schema 56。現存世界と削除済みのIDを区別し、複数の世界と場、世界ごとの場選択、場ごとの checkpoint を保存する。 |
| `dd1799f` | schema 57。配置、公開待ち、過去ターンの場帰属を永続化する。単一の未完了ターン制約を場単位の制約に変更する。 |
| `13ef7f1` | 停止中に世界と場を追加・選択する Native と画面。切替前の操作コンテキストを無効化し、選択した場の状態を現在の運転に投影する。 |
| `6bac653` | schema 58。記憶付き複製・移住と同一世界の場移動を共通受入に結線する。移住元の退役、退席、先の受入を一括保存し、操作 ID で再試行する。 |
| `1006f82` | schema 59。場の lifecycle 遷移と再起動で中断したターンの所在を保持する。場切替前の登録を拒否し、同じ場での停止後の未評価登録は保つ。 |
| `c0d1de0` | 未完了・発話準備・訂正の根拠をターンの所属する場から照合する。別場に合成の未完了ターンを置いても場内の準備には混ざらず、自場の未完了で止まる。 |
| `4f93e00` | 切替元が明示停止に達してから切替を許可する。既存の一時停止はそのまま維持し、明示停止と切替を別操作にする。 |
| `4c4e5a1` | 選択世界を評価準備で再照合し、移住済み住人を新しい記憶特性評価や定義訂正から除外する。 |

Red では第2世界の登録競合、別世界の住人が表示に混入すること、切替と同一ストア転送の Native 入口の欠落、場別の lifecycle 記録が無いことを確認した。初回の全回帰では Stop 後に同じ場へ未評価登録できる既存契約も確認した。登録は同じ選択範囲の Stop をまたげる一方、場切替前の登録コンテキストを拒否する。

## 受入条件別

| #228 の条件 | 確認内容 | 残る確認 |
|---|---|---|
| AC1 複数保持・選択・再起動 | 同じ隔離ストアに2世界・3場を保存。停止境界で切り替え、再起動後に選択した場と元の場の checkpoint・テーマを照合。処理中と管理操作が未適用の切替を拒否。 | main との統合後回帰。 |
| AC2 帰属・情報境界 | 住人、公開待ち、公開履歴を場選択に照合。場追加後も既存の発話を元の場に保持。遅延した A の応答の使用量40は A の会計だけに一度記録し、B に公開しない。別世界の存在時には旧削除を拒否して B の住人・記憶・イベント・予算・checkpoint を保全。 | 対象世界だけを削除する経路、場別の停止理由の画面復元と OS 通知の場指定。遅延 A の会計試験は合成の選択マーカーと Fake 応答を使用。 |
| AC3 配置変更・記憶付き移住と複製 | 同世界移動は同じ住人 ID と本人経験を保持し、先では未参加。異世界移住は元の退役と先の新 ID を一括保存。先の追加後に元退役を故意に失敗させて両方の書込みが戻ることを確認。複製元の参加、先の元気と本人記憶、整理済み境界、評価・H1・短期の出典、再試行を区別した。 | 実際の利用データを用いる観察確認は今回の試験対象外。 |
| AC4 旧DB・通常経路 | 旧 schema 52 の隔離ストアを移行し、元の識別子と受入記録を再起動して比較。古いターンの所在を移行時に保存し、場の追加後も元の場に表示する。 | main の起動状態変更を取り込んだ tree の回帰。 |

関連 R01/R02/R04/R07/R11/R14/R21/R29〜34/R41〜43、NFR01/NFR02 と共通設計 D1〜D4。仕様・採否と製品で確認できた結果は上表で区別した。

#229 の別 worktree は共有の schema 58 と製品入口を取り込み、`a925ff16ae2ce0aa9205f5dc0de75abd06fd8473` 以降の差分でファイルの登録確認とコピー動作を検証している。実ファイルの保護、OS保存、ファイル用IPCとUIの証跡は #229 専用 worktree の `docs/verification/issue-229/RUN_RESULTS.md` を参照。#229 の `3dd0375f498d3438f74bd6360d73339c8754f8e3` には #228 の検証文書と両方の製品入口が揃い、当該 worktree の `python scripts/check_docs.py` が成功した。

## 最終検証対象と統合状況

製品とテストの対象は `4c4e5a16ad32a8249f4265b97d798ab0c441665d`、tree `5591b0714ed874e0a3324d0425e634cf5ff650c9`。着手時 main `6369824d93156600164c077032c711d660f8d9ea` から79ファイル、6004行追加・247行削除。後続の検証文書だけの差分は集計外。ローカルのレビュー用 patch は `.workflow-state/issue-228-review.patch`。

- `1006f82d708fb8c24cd9b361373da2cb8a370d2d`、tree `bf3a82e82359af8259156cf4438590354a5a6f46` で Rust workspace は596成功、失敗0、既定 ignored 28。Tauri MockRuntime の通常 IPC は8成功。いずれも既存 CI と同じ `RUST_MIN_STACK=8388608`、小さな並行数、`--locked --offline`。ログは `.workflow-state/issue-228-workspace.log` と `.workflow-state/issue-228-shell.log`。
- `4f93e0083f48a6d7341338ac71a62e1abafa6dab`、tree `9c0f5d561ac55443311e5e2a7b5872ff90972501` で、明示停止での選択、場別ターン、転送、ドラフト、既存ターン・停止復旧と通常表示の重点回帰48件が成功。Tauri MockRuntime の通常 IPC 8件も同じ対象で成功。新しい IPC 3件は main ウィンドウに限定し、古い操作コンテキストを拒否した。ログは `.workflow-state/issue-228-final-*.log` と `.workflow-state/issue-228-shell-final.log`。
- 最終コード `4c4e5a16ad32a8249f4265b97d798ab0c441665d` の重点回帰は61成功、失敗0。同一ストアの転送・モデル準備・コンテキスト・場切替32件、記憶の復旧13件、通常ターン・再起動復旧・通常表示16件。移住元について退役前の評価準備が成功し、退役済みの同じ ID では準備段階で拒否することも確認した。ログは `.workflow-state/issue-228-retirement-gates.log`、`.workflow-state/issue-228-final-memory-recovery.log`、`.workflow-state/issue-228-final-product.log`。
- TypeScript と UI のユニット検証は58件成功し、Vite 製品ビルド、Prettier、Rust 整形、製品構成、文書リンク検査も成功。隔離 Chrome の全20ケースが成功し、広幅・500px の両方で場切替3回と複製1回、元の参加と先の未参加、両者の公開発話表示を照合した。既定時間枠では推論設定画面の結果が返らず、同じ fixture を40秒の仮想時間枠で再試行した。`.workflow-state/issue-228-browser-final.log`
- SQLite は導入済みの migration をソースのバイト列で照合する。#229 に共有済みの56〜58の末尾空行はそのままとし、基点からの空白差分検査では末尾空行だけを除外した。依存パッケージの追加・変更は0件。
- 進行した `origin/main` は最終読取り確認時点で `1fd78d56550e3dee5a256184400114d081297d05`。読取り専用の三者比較では9ファイルで #241 の起動状態・#245 の観察ログなどと重なり、Native の復旧・表示投影、React 画面・アダプター、製品検査、UI fixture に競合を確認した。統合後の tree と回帰は独立レビュー後の工程。

## セキュリティ確認

- 定義受入に既存の Native lease・操作コンテキスト・明示停止・宛先の確認を適用する。保存後の再試行は receipt を解決する。隔離fixtureで定義の受入による実行・予算期間・ターンが各0件、記憶付きの受入と明示準備による追加実行が0件であることを確認した。
- 受入記録に保存するのは識別子と照合値。H1と評価の来歴は Native 内部の本人用テーブルに保存し、通常IPCで本文や評価出典を返さない。元の実行を受入先で作成せず、経路承認・送信 guard と元の実行に基づく会計の帰属を維持した。
- 既存の利用者DB・実LLM・有料API・実アプリの観察は今回の検証対象外。レビュー前のローカル段階。push、PR、マージ、マージ後回帰と worktree 削除は保留。
