# #253 評価専用再試行の実装検証と #254 引渡し

2026-12-25 JST。対象は [#253](https://github.com/mikoto2000/Mederium/issues/253) と [確定設計](EVALUATION_RETRY_DESIGN.md)。基点は `21a5e2340a25aaa7f292416f4b6096ed3b239a4a`、設計は `7f4dbc2d659ce38570e7be8a61a9fc58c892d433`（tree `ffa567ab70ca712d0e8dd9dbf641ff30cad91f15`）。[#254 設計](https://github.com/mikoto2000/Mederium/issues/254) はローカル設計 `a53b97cdb46a0e5d16e2345f228c92ed38a459fb` を照合した。

旧要約の容量補正時点の製品差分は `559827424e916f9046f4b7d507c07aa5583d91cf`（tree `760b4c55bf7ae23bd27ae24cf4d2bdc835d8e6a3`）。旧要約の容量補正の直前は `eaa3314cd05c42f08c0cf26f8a6715a183993beb`。ブランチは `codex/issue-253-evaluation-retry-implementation`、専用 worktree は `C:/Users/mikoto/.codex/worktrees/issue-253-evaluation-retry-implementation/mederium`。実装差分は設計から `git diff 7f4dbc2..5598274`、今回の容量補正は `git diff eaa3314..5598274` で追える。独立レビュー、CI、マージ後回帰、worktree の整理は統合時の作業として残す。

## AC 別の証拠

| 条件 | この枝で確認した証拠 | 残る確認 |
| --- | --- | --- |
| AC-1 正常継続・枯渇 | 単一の判断は実時間10秒を待ち、同じ素材で再試行して正常2ターン。発話は注入した時計で第2・3回目の復帰と全4回失敗を確認。持続力・記憶特性は両方が第3回目で復帰し、各正常確定は1回。比較の3人の判断で既存の固定出力補正を通し、通常・圧縮の H1 記憶整理では対象の step だけ再試行して3人のヘッドを各1回昇格した。旧要約の合成ジョブでは形式違反・容量超過・形式違反・成功が1本の鎖に入り、補正時だけ目標サイズが変わる。補正後の再超過と4実行目の容量超過では追加要求を出さず、元の記憶を保持した。 | 各用途と各試行種別を直積にした全成功回・全枯渇回の検証。Fresh の通常・圧縮は H1 を生成するため、旧要約は隔離 DB に合成ジョブを用意して確認した。 |
| AC-2 上限・期限・送信境界 | 送信前にタイムアウトし `NotDispatched` と解放が揃った実行を、同じ鎖の新 ID で回復。送信が不明な切断、未報告 usage、既知未精算は後続送信や比較の引渡しを止める。受付後・claim 前後の Stop／Suspend／終了の証拠を閉じた DB から再読取。注入時計で10／30／60秒の待機、Stop と満了の同時条件、期限と次の待機が等しい条件を検証。旧要約の容量補正は、報告 usage がない場合、容量超過を確定した後に停止した場合、次の待機が期限に収まらない場合に送信しない。成功ケースの Summary 受付は一次3・累計6。 | 電源断や別プロセスの強制終了を全書込み点に入れる組合せ、各待機での素材・モデル変更の全組合せ、#254 の再開経路との合同確認。 |
| AC-3 成果物・通常回帰 | 単一・比較の初回 v4、旧単一 v1/v2・旧比較集合 v1／子 v3・固定 Garden、独立 reader、評価器。比較2×2、公開イベント1,201件、Native 番号欠番、DB 解放と A → B の引渡しを確認。100正常ターンは1試行2,136要求、2試行4,272要求、4試行8,544要求。通常観察の再試行・記憶・復旧と UI の関連合成回帰。公開 v4 に Summary の固定分類 `capacityExceeded` が入り、4実行目の容量超過は `retryExhausted` で読める。reader は誤用途、二度目の補正、終端・精算が未確定の直前実行、待機不足の鎖を拒否する。 | 独立レビューと受入、通常 WebView2 の操作、全 OS、#254 が所有する再開後の公開世代。 |

既存要件との追跡は R08・R09・R10・R14、R33、R37〜40、R42、R44、AC95〜100・AC115〜118・AC123・AC128〜131 と、#221・#224・#230 の評価受入項目。通常観察の IMP-099 と体験評価の IMP-067 は、この差分の採否・完了判定の対象に含まれない。依存追加とライセンス変更は0件。

### テスト原本とコマンド

- [単一評価の Rust fixture](../../crates/mederium-desktop/src/local_evaluation/selected_tests.rs)、[比較・記憶の Rust fixture](../../crates/mederium-desktop/tests/support/multi_fresh.rs)、[時計と受付枠](../../crates/mederium-desktop/src/local_evaluation/selected_plan.rs)、[通常観察の再試行回帰](../../crates/mederium-desktop/src/generation2/turns/retry/tests.rs)。形式違反、一次上限、未報告 usage、耐久受付、Native 番号欠番、初回期限、送信前タイムアウトは実装前の Red を確認した。
- 容量補正の Red では再試行行が別々の根に `Empty`・連番1・10秒として出た。Green では同じ根の連番1〜3が `Empty`、`MemoryLongCapacityExceeded`、`Empty` になり、待機は10・30・60秒。原本は比較・記憶の Rust fixture 内の `selected_capacity_correction_*`。
- [単一 reader の旧形式・v4 負例](../../scripts/tests/test_selected_evaluation_result.py)、[比較 reader の形式・順序](../../scripts/tests/test_comparison_evaluation_result.py)、[体験評価器の fixture](../../scripts/tests/test_experience_evaluation.py)。チェックサムの外側でも、用途上限、同じ鎖の前の実行、待機、会計集計、公開の型を照合する。
- Windows x64／Rust 1.99.1、`RUST_MIN_STACK=16777216`。 `cargo test --offline --locked -j 2 -p mederium-desktop --lib --no-run` で準備した実行体に `local_evaluation memory::resource_runner::tests generation2::turns::retry::tests --test-threads=2 --skip local_resource_tls --skip phase3_live` を渡し、82成功・失敗0件・既定で除外2件。元出力は専用 worktree の `target/issue-253-capacity-native.log`。
- `python -B -m unittest scripts.tests.test_selected_evaluation_result scripts.tests.test_comparison_evaluation_result scripts.tests.test_experience_evaluation scripts.tests.test_local_evaluation_result` は27成功。原本は `target/issue-253-capacity-python.log`。 `npm test` は62成功。原本は `target/issue-253-capacity-ui.log`。 `npm run build`、`npm run format:check`、`python -B scripts/check_docs.py`、`python -B scripts/check_product.py`、`git diff --check` が成功。
- 通常 Windows ビルドは `cargo check --offline --locked -j 2 -p mederium-desktop --features app-shell,custom-protocol` が対象 SHA で成功。原本は `target/issue-253-capacity-app-shell.log`。実 LLM、ネットワーク接続試験、実資格情報、既存製品 DB、有料 API、707e、#243 の比較実行は今回の検証範囲外。

## 独立レビュー後の修正

独立レビューが `49c76a2e3510b6625cb14b5d1d57e685554cd5e5` を NO-GO とした3件を対象とする。修正コードは `fcf69b3dd44ac31c5dee29a880e8b41ebb44c7fd`（tree `e35b7f17dff2d1e2fcb7770804aa49a7e201826f`、差分 `git diff 49c76a2..fcf69b3`）。修正版の独立レビュー判定は未取得。

| 条件 | 修正と合成検証 |
| --- | --- |
| AC-2 送信直前の設定整合 | 受付時に加え、raw I/O の初回 poll の直前に元の登録 DB を SQLite の書込み排他下で再照合する。排他は初回 poll で解放する。設定変更または失効が先に確定した場合は送信を開始せず、claim 済みの実行も既存の未送信証拠で解放する。単一の定義変更と生成タイムアウト変更、比較の接続変更を、claim 後に Fake を止めて正規の保存処理から実行した。単一の定義変更は修正前の Red で送信到達を再現した。 |
| AC-3 正常完了と引渡し | Native の commit、受付、通信・報告 usage・精算を同じ DB スナップショットで読み、正常ターンに紐付く判断・発話の初回所有を検証する。v4 の鎖の `normalTurn` は確定済み正常序数だけを公開する。単一・比較の reader は正常ターンごとの判断と発話、準備の成功数、claim と受付・決着の整合を検査する。証拠が空の正常完了は修正前の Red で受理を再現した。比較では出力した JSONL を子結果の再読取時にも照合し、同じ長さの改変で A → B が止まることを確認した。 |
| AC-1 / AC-3 枯渇理由 | 再試行可能が耐久記録で確定した未送信を v4 の `retryableUnsent`、取消などの未送信を `unsent` として出す。4実行がすべて送信前タイムアウトで終わった合成試験で、10・30・60秒の鎖、新規送信0、受付4、Unknown 0、`retryExhausted` を確認した。独立 reader は根拠のある枯渇を照合し、既存UIは枯渇を使用枠・期限や停止操作と区別して表示する。 |

- Native の設定更新・未送信枯渇は [単一評価 fixture](../../crates/mederium-desktop/src/local_evaluation/selected_tests.rs)、比較引渡しは [比較 fixture](../../crates/mederium-desktop/tests/support/multi_fresh.rs)。
- 完了証拠を削除・移動した負例と旧形式は [単一 reader](../../scripts/tests/test_selected_evaluation_result.py) と [比較 reader](../../scripts/tests/test_comparison_evaluation_result.py)。停止文言は [UI fixture](../../ui/tests/resource-management.test.mjs)。
- Native 回帰は87成功、失敗0、既定の除外2。`RUST_MIN_STACK=16777216`、Rust 1.99.1、`cargo test --offline --locked -j 2 -p mederium-desktop --lib --no-run` 後に、テスト実行体へ `local_evaluation memory::resource_runner::tests generation2::turns::retry::tests dispatch_order_covers_first_transport_poll --test-threads=2 --skip local_resource_tls --skip phase3_live` を渡した。元出力は `target/issue-253-rereview-native.log`、重点5件は `target/issue-253-rereview-focused.log`。設定変更の Red は `target/issue-253-rereview-origin-red.log`。
- Python reader／評価器の回帰は30成功、`npm test` は63成功。元出力は `target/issue-253-rereview-python.log`、`target/issue-253-rereview-ui.log`。Windows 製品向け `cargo check --offline --locked -j 2 -p mederium-desktop --features app-shell,custom-protocol`、`npm run format:check`、文書・製品境界・差分検査も成功。型検査の元出力は `target/issue-253-rereview-app-shell.log`。
- ランタイムの設定照合は登録元 DB にだけ排他を取り、隔離 DB の受付、原始 usage、必須口座精算、絶対期限の永続構造は既存のまま使用する。独立した WebView2 操作、全 OS、再起動をまたぐ #254 合同試験は残る。

## 終端と会計の再レビュー対応

`780419e3d92b18ed60572adf9c66f683ddbd30a9` の同独立再レビューで、前回の3件は解消、AC-1・AC-2 は合格と判定された。独立 Native 14 件と Python 30 件が成功し、AC-3 の残り2件をこの差分で修正した。修正コードは `c633f0531c0d5e30b014ddc3916d785cff4217f4`（tree `040cc7a7fc132adc7966418ae2164f012e214f1d`、差分 `git diff 780419e..c633f05`）。

| AC-3 の条件 | 修正と回帰 |
| --- | --- |
| 終端拒否と正常完了 | 単一・比較の writer と共通 v4 reader は、全ての鎖が精算済みの有効結果または claim 前の未送信解放で終わった場合に正常完了を認める。末尾に拒否や回復していない失敗がある試行は中断等の結果を保存し、比較は後続試行を開始しない。再計算したチェックサム付きの比較で、精算済み拒否の正常完了が修正前に受理されることを再現した。 |
| 通信終端と報告使用量 | claim、完全な終端応答、原始の報告 usage、実効トークン数を同じ実行で確認した値を公開 `knownTokens` に集計する。完全な拒否応答の使用量と未精算の報告値も保持する。ヘッダーのみ、中断、通信終端未確認の値は Unknown として、公開のトークン数は null。公表値と集計を共通の述語で作り、reader は `unconfirmed` に報告トークンを付けた証拠を拒否する。 |

- [単一の Native 合成台帳](../../crates/mederium-desktop/src/local_evaluation/selected_tests.rs)、[比較の Fake 拒否応答](../../crates/mederium-desktop/tests/support/multi_fresh.rs)、[単一 reader](../../scripts/tests/test_selected_evaluation_result.py)、[比較 reader](../../scripts/tests/test_comparison_evaluation_result.py) に原本がある。修正前の失敗原本は `target/issue-253-terminal-review-red.log`。
- 最終 Native 回帰は89成功、失敗0、既定の除外2。対象は選択評価、通常観察の再試行、記憶と復旧、送信順序。成功・中断・停止・再試行枯渇を含む。Rust 1.99.1／Windows x64 の試験原本は `target/issue-253-terminal-review-final-native.log`。
- Python の単一・比較・固定・体験評価 reader は32成功、UI 既存回帰は63成功。原本は `target/issue-253-terminal-review-python.log` と `target/issue-253-terminal-review-ui.log`。製品向けオフライン型検査、文書・製品境界・差分検査も成功。型検査の原本は `target/issue-253-terminal-review-app-shell.log`。
- #254 は同じ終端・報告・精算の考え方で累積台帳と前世代の結果を照合する。新セグメントで先行セグメントの停止や拒否を成功に書き換えず、セグメントごとの完了証拠と試行全体の累積使用量をそれぞれ引き継ぐ。DB schema と公開 v4 のキーは既存の契約を使用する。

## 安全性の自己点検

受付・新規予約・送信 intent・claim・通信終端・結果・原始 usage・口座別精算を別に保持する。終端証明のない通信や推定値だけの使用量がある間は新規 claim を拒否する。未送信の一過性通信失敗の例外は隔離 DB の同一鎖に限定し、後続の有効応答と精算を確認するまで別の鎖を受付できない。HTTP 拒否や安全違反は既存の隔離経路を使う。待機はトランザクションと通信スロットの外で行い、期限・停止、送信時の設定と所有、前要求の証拠を再照合する。旧要約の容量補正は既存の `memory_capacity_retries` によるジョブごとの一回制約を使う。補正用の新規予約と再試行の鎖は同一トランザクションに保存し、同じ step・job 世代、所有者、モデル、期間と設定版、報告 usage と精算を再確認する。

v4 の再試行証拠は試行内の不透明な番号、用途、待機、固定分類、受付と usage の状態に限る。実行 ID の原本、生成本文、資格情報、判定理由、記憶本文、ローカル DB パスは隔離領域に残す。既存計画の送信先は承認時に表示される登録設定の範囲。比較の引渡しに公開ファイルの再読取と DB・journal 解放確認を含める。独立レビューの判定は未取得。

## #254 の接続点

- 隔離 DB の `selected_evaluation_initial_window` は試行 ID、承認済み計画 SHA、開始原本 SHA、開始 UTC・絶対期限を固定する。比較集合と子の開始原本・`initial-deadline.json` にも範囲がある。子期限の上限は集合期限。再起動後の残り時間はこの期限と既存時計ガードから求める。
- `selected_evaluation_intake` の execution ID・用途・一次／再試行の分類を、`selected_evaluation_retries` の根・直前・連番、既存の予約・intent・claim・通信・結果・原始 usage・各口座の精算と照合する。容量補正の永続分類は `MemoryLongCapacityExceeded` で、`memory_capacity_retries` の元・補正実行を共通鎖の直前・新規実行に結ぶ。再開側は初回からの用途別受付を数え、補正済みの受付と結果をそのまま使う。準備された補正の記録だけがあり予約と共通鎖がない場合は、受付・送信の根拠に使えない。停止後の待機・送信権を復元する API は提供していない。
- Native の正常コミットは `simulation_turns.terminal_result` と `simulation_events` にある。v4 の `normalBoundary` は turn ID・Native 番号・正常序数、`retryEvidence` は用途別の受付・再試行の機械的証拠。v4 の `capacityExceeded` は Summary の終端のみで、次の実行がある場合は使用量報告・精算・同じ鎖の待機と、一回の容量補正制約を検証する。v4 の各鎖の `normalTurn` は確定済み正常序数を参照し、準備・記憶整理・中断ターンでは null。`retryableUnsent` は既存の未送信解放と一過性通信失敗の照合結果で、一般の `unsent` に後続の送信権はない。v4 reader は初回セグメント／公開世代を検証する。公開済みの親子原本を保全したまま世代を進める writer・reader と明示再開は #254 の担当。
- 比較の次の Fresh 試行を許可する根拠は、正しい順序、全口座の精算、報告欠測0、DB 解放、公開 SHA の再読取。合同検証では、A1 の途中停止後に B1 が作られないことと、B1 の再開で A1 の原本に変更がないことを確かめる。
