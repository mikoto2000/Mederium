# Phase 4-B2 案Bの Native 直接比較

2026-12-22（JST）。限定検証の継続推奨は **HOLD**。同じ判断・発話出力を使い、沈黙と発話をそれぞれ2回確定できた。履歴の表現と順序、生成リクエスト、乱数位置、容量境界に差が残る。案Bの正式採用、B2残作業、4-C以降は利用者判断待ち。比較元は[試作報告](PROTOTYPE_REPORT.md)と[境界設計](BOUNDARY_DESIGN.md)。

## V0 現行コードとの差分

| 対象 | 参照点 |
| --- | --- |
| 設計調査 PR #174 | `55b47aed6eeb268f7db58a3c0155c80dd3bdb969` |
| 試作 PR #205 | `f1c38de36d270a5e67ad7951e965380a891a91e9` |
| 比較した公開 main | `cac7fd3e2bb0b4c692e12e3677066f0812f7944a` |
| 比較用ブランチの親ツリー | ローカル結合コミット `82d42076375ddd1024a318bb55a90ed3f94d9f51`、tree `7d01982ff223cd17bcccedb0a9b2cb92a612a405`。第1親が試作、第2親が比較対象 main。 |

#190 の発話消費（1文字435→218）、#199・#200 の空間前提を含む会話プロンプト、#206 の Native の契約検証・修正応答経路、#207 のワイヤ順序・版を確認した。#191・#201 の既定値・起動準備は実験の固定プロファイルから分け、#203 の Windows テストスタック対策を継承した。古いハッシュや発話消費値に合わせる調整は不要だった。Native の履歴投影・確定、H1 の DB 判定・計数・保存は現行の経路のまま。直接比較に追加した Rust 差分はテストモジュールと `cfg(test)` の補助入口のみ。

## V1 開始状態と観測

1住人の合成世界を正規の登録・初期評価で起動した。Native は `ResourceDriver::start_offline` と `tick_offline` で実際に SQLite に確定し、`prototype_native_scene` で実効入力を確定前後に読み、execution と回復 receipt を照合した。試作は世界・場・住人・SOUL を同じ合成定義から作り、能力値を研究割当、記憶を空として ResearchSeed v1 を正規の B1 導入処理で検証した。receipt の読み返しと `executable=false` を照合した。Native に架空の評価・整理・会計実績を書き込んだ件数は0。

両側は判断・発言が可能で、開始元気100,000、同じ合成判断、発話時は同じ本文を使用した。Native の在席イベントは最初の Scene に既に入る。B1 v1 の座標0に同イベントを入れられず、両側の初期履歴には差がある。Native は注入時計を1,000 msずつ進め、発話時に固定の乱数源を既存の棄却サンプラーへ渡す。研究側は有効な抽選位置0を渡す。候補が1住人なので勝者を比較できる一方、抽選位置・乱数消費・時計と状態の対応は保証外。研究のエネルギー予約1,000および合成 hold は試作内の制約。製品の予約根拠・実行・精算の代わりには使用していない。

## V2・V3 直接比較

以下の `P` は公開、`S` は本人向けに投影された経験。SHA は Native の `resource_executions.identity.payloadSha256` と試作の `FrozenResourcePayload::payload_sha256` を比較した先頭8桁。判断、発話の順。本文の断片を含む `context_signature` には、この SHA の保証を持たせていない。SHA の差は送信入力が一致しない証拠で、差のすべてを履歴だけに帰属させることはできない。

| ケース | 確定結果 | 次の Scene の経験 Native / 研究 | 元気 Native / 研究（修正後） | 生成リクエスト SHA Native / 研究 |
| --- | --- | --- | --- | --- |
| 沈黙1 | 両側 silent | PSP / S | 両側 100,000→100,000 | `60bd4284` / `89247d3c` |
| 沈黙2 | 両側 silent | PSPSP / SS | 両側 100,000→100,000 | `921f79c7` / `b2faadd1` |
| 発話1 | 両側 spoken | PPSSP / SP | 両側 100,000→98,256 | `917d3de5,30f5d77b` / `b5b21a80,9aca0e99` |
| 発話2 | 両側 spoken | PPSSPSSP / SSPP | 両側 98,256→96,512 | `220cfdf0,d09f9674` / `a6a6e2b9,dcd2b015` |

両側で前ターンの経験・元気・行動を読み直し、確定後の行動は比較内で一致した。Native の乱数源呼出しは沈黙0回、発話1回／ターン。研究側の位置はケースを問わず1、2と進む。Native に4ターンを通して整理 job は発生しなかった。研究側の H1 判定は個別の純粋処理試験で検証したため、同じ Scene から両側の整理要否が一致したと判定する資料には含めない。沈黙↔発話の混在、複数住人での同じ可視範囲、長期記憶だけを変える実験は今回の対照外。

| 独立レビュー指摘 | 再現と対応 | 残存差 |
| --- | --- | --- |
| 本人経験と順序 | 1住人でも上表の差を再現。Native の `normal_commit_in` は在席者・本人を対象とするイベントを種別別に順序付きで確定する。ResearchSeed v1 の経験は基本的にターンと本文で、試作は本人分の要素を圧縮し全公開経験を末尾へ連結する。 | 研究状態へ発生順と受け手を格納し、共通の投影で読むための設計判断が必要。複数住人で直接対照した証拠は今回なし。 |
| 沈黙時の回復 | Native は各回で自己回復5,000を要求し、元気上限のため適用0。Red の研究側は回復レコードなし。共通 `plan_recovery` を発話・沈黙の正常結果に適用して一致した。エネルギーの保持分を残高として保存する問題も、研究側では raw を保存するように修正。 | 上限未満の回復、他者回復、多人数、異常時フェンス、精算はこの直接比較の対象外。 |
| 容量不足時の代替本文 | 残り4単位で `tN` に置換して確定することを研究側で再現。置換を削除し `MemoryCapacityExceeded` で座標・本文・合成予算を保全する。 | Native の DB 経路では圧迫整理と対象の再評価を行う。H1 の DB 回帰で整形不能時の prospective head のロールバックを別途確認。ここで同じ不足状態を並べた対照は未実施。 |

同じ状態から準備した2件のうち1件を確定した後、古い2件目が受理されることを再現した。試作は準備時の状態／合成予算／進捗を照合し、`Conflict` と無変更を確認した。Native の `normal_commit_in` はトランザクション内で静的 fingerprint、保留公開、送信根拠と精算、発話者を再確認する。DB側で同じ時点に更新を挿入した対照試験は今回未実施。

## V4 共有境界

- 既存関数で共有できた処理は `participation`、`resource_turn::Turn`、判断検証、`FrozenResourcePayload`、発話消費、`plan_recovery`。比較は実際の Native 側がこれらを使用する箇所と照合した。
- 小規模抽出の候補は確定予定イベントの型と構築順。公開対象、本人ID、活動変更、沈黙、発話、覚えている範囲を保った順序を、同じ意味的関数で生成する。その結果を両側の格納先で適用する。B1 v1 を変更せずに受け手と順序をどこへ保存するかは未決。
- `apply_confirmed` はメモリ上の研究状態に活動・元気・圧縮経験・時刻等を反映する。Native は同じ部分に複数の製品上の規則と DB フェンスを持つ。活動・元気・公開／本人イベントの作り方の再記述は、永続化の違いとは別の重複。研究固有の時計・進捗・由来と、共有する意味的な結果を分離する必要がある。
- 研究側の合成 hold、座標の増分、再読取りを比較できた。Native の再検証・正規記録・DB取引・確定・復旧や、H1 の計数と pressure 後のワイヤ再評価へこの試作を直結するには広範囲の変更が要る。方式の決定が必要になったため、共有処理の追加実装を停止した。

| 保証 | 実証範囲 |
| --- | --- |
| 1 意味的処理の共有 | 部分成立。既存の純粋処理を共有。履歴投影・適用の意味規則に試作独自処理が残る。 |
| 2 1ターン等価 | 確定結果の種別、行動、元気・回復は今回の合成範囲で一致。履歴と入力の SHA は異なる。ターン全体の等価性は未成立。 |
| 3 複数ターン等価 | 確定済み状態を読み直して各2ターン進行。履歴・入力・乱数位置の差が続き、等価性は未成立。 |
| 4 Native 全経路 | 対象外。研究側で承認、予約、精算、復旧の等価性を検証していない。 |
| 5 実環境 | 対象外。実LLM、有料API、実計数、モデル一覧、実推論サービスへの送信は全0件。 |

## 技術的受入、検証範囲、継続

| ID | 判定 | 証拠・残件 |
| --- | --- | --- |
| V-01 | PASS | 比較元 SHA、製品規則と試験境界を固定。 |
| V-02 | PASS | 実 Native Fake を起動し、確定した SQLite を観測。 |
| V-03 | PASS | 沈黙・発話の初回比較を実行。 |
| V-04 | PASS | それぞれ確定直後の状態から第2ターン。 |
| V-05 | PARTIAL | 履歴・回復の差と試作の容量不足を再現。多人数の対照と同条件の Native 容量不足は未実施。 |
| V-06 | PASS | 生成 SHA、回復 receipt、確定種別・行動・元気・履歴順を記録。 |
| V-07 | PASS | 解消できた差と、二重管理や新しい設計判断が必要な境界を特定。共有境界全体は未成立。 |
| V-08 | PASS | 検証済み B1 の導入・再読取りと既存の隔離・拒否回帰。 |
| V-09 | PASS | 下記の実行範囲に限定。 |
| V-10 | PASS | 保守性、未検証条件、工数、停止条件を記録。 |

試験コード追加、3差分の確認、回帰と文書を合わせて2〜3人日相当。5人日上限内の作業量評価で、実経過時間からの換算は行っていない。

| 案 | 追加の概算 | 得られる価値と条件 |
| --- | --- | --- |
| B | 正式B2残作業12〜24人日の暫定枠。履歴投影・表現3〜6、確定・来歴・フェンス4〜8、対照と回帰5〜10。後続 MVP はこの成果に依存し現時点で別途見積もり。 | 任意の長期記憶・定義の差を持つ比較につながる。正式受入範囲、研究形式、企画上必要な保証、保守担当の合意が前提。従来の8〜16人日は維持できる根拠が不足。 |
| C | 正規 checkpoint からの比較 MVP 4〜8人日（承認・分岐条件・固定観測・試験の既存経路再利用を仮定）。 | 正規状態からモデル・設定を比べたい場合に優先。任意の研究記憶を注入した比較は対象外。 |
| D | B1 維持と既存手順の整理に0.5〜2人日。 | 固定経験の独立ベンチマークと通常の checkpoint 比較は継続可能。研究状態起点のネイティブ連続比較を得られない。 |

**利用者判断**は、最初の研究課題に任意の研究記憶を必須とするかどうか。必須でなければCの範囲を先に確認する。案Bを続ける場合は、受け手と順序を保持する状態表現と、確定イベントを共有する境界に限定して再設計を承認する必要がある。既存B2受入条件は維持する。Phase 3b-2以降は HOLD、Phase 3c は NOT READY。


## 再現と証跡

Red `4f9e34a` は比較3件とも所定の回復・容量・状態版の条件で失敗。Green `713d1f3` は3件成功。Refactor `e08361b` は Fake 応答への補助入口をテスト限定にし、観測値と残存差を assert で固定した。変更した4 Rust ファイルの整形もこのコミットに含む。

```powershell
$env:RUST_MIN_STACK = '8388608'
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib native_comparison -- --nocapture
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib prototype
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib research_
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib '::h1_contracts::'
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib reaches_500_and_600_without_starting_an_extra_native_cycle
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --test experiment_worker
cargo +1.99.1 test --offline --locked -p mederium-desktop --test generation2_turn
cargo +1.99.1 test --offline --locked -p mederium-engine
# この実行で Cargo が生成したライブラリ試験バイナリ
python -B -X utf8 -m scripts.tests.ir06_evidence target/debug/deps/mederium_desktop-8417642ef455f6bd.exe target/native-comparison-ir06.json
python -B -X utf8 scripts/check_product.py
python -B -X utf8 scripts/check_docs.py
git diff --check
```

- 直接比較3件、`prototype` 23件（既存20件と追加3件）、worker15件、`generation2_turn` 9件、engine11件、H1 DB＋Fake契約12件が成功。`research_` は11件成功、IR-06用の無視1件を次項の計測で使用した。
- IR-06は合成正例12件で37観測点、負例18プロセスで392＋3拒否。禁止到達0。新規証跡 `target/native-comparison-ir06.json` は705,145 bytes、SHA-256 `a98965093dd57e9ff7be422f58fd11ec577263b1834cc25b231f6753ee631c2a`。正規評価・整理・execution・会計を研究側へ書いた件数は0。
- Native 500＋100 は600正常ターン、24定期観測、500・600の checkpoint、500でのモデル切替、最終 checkpoint からの復元まで成功（150.51秒）。これは Native の回帰であり、研究経路の600ターンを実証するものではない。
- 変更ファイルの rustfmt、製品境界チェック、文書・リンク、差分検査は成功。ワークスペース全体の整形は比較元に由来する `experiment/mod.rs`、`prototype.rs`、`research_seed.rs`、`research_store.rs` の差で未達。変更していない試験用TLSヘルパに未使用警告がある。Windows debug のスタック設定は[Issue #171](https://github.com/mikoto2000/Mederium/issues/171)の既存回避策を実行プロセスだけに適用した。
- Python 600ターン2系統、固定のlocalhost:443 TLS個別試験、全体CI、物理障害は今回未検証。通常製品の実行ロジックと Python 制御に今回の変更が及ばないため、関連 Native、worker、H1、隔離の回帰を優先した。実環境・本番データ・固定旧Baseline・並行研究の設定や成果物に変更なし。
