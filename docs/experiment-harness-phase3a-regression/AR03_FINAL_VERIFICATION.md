# AR-03 残存指摘の修正と最終受入準備

2026-12-12。対象は PR #137 の独立再レビュー済み 32b7875bc282b1ac6c66f1b71f0e6a9dcb95cf6d。main は取り込み済みの #135 マージ点 a3a488153c78b207c810fa5dc9679b9a0a1484bd。独立再レビュー原本は専用ブランチの 2453657、前回の独立レビュー原本は c7ee570。

## AR-03・R-A05 の Red と Green

Red 3a84922 を旧実 worker で確認。評価版を削除した定期観測の SHA と対応するコピー上の操作 receipt を更新すると、report は materialsComplete を true とした。旧観測版2は当時の現行観測の版でもあり、評価版欠落との組み合わせを弾く手がかりがなかった。切替前後の片方から評価版を削った旧検査では、観測の意味検査を通った後、前後状態の比較で失敗した。保存した Red は5サブケースの失敗を再現する。

Green 2c5af0c で DEV 観測を v3 とし、初期化・復元の Native receipt と checkpoint にある同一 receipt から期待する観測契約を確認する。3799bf8 は不正な型の checkpoint ビルド識別子も完全判定しない。report は評価版欠落および旧観測版への書換えを再封印後も RequiredObservationMissing と判定した。コピー上の生成元 receipt から観測契約を外し、checkpoint manifest の互換印と外側の操作 receipt を旧版へ書き換えた場合は、checkpoint DB の Native receipt と照合できないため ObservationContractUnknown となった。評価版の既存 v1/v2、容量表 v1、製品定義 mederium-resident-memory-v2 は維持した。

[観測契約](DEFINITION_CONTRACT.md#住人容量観測) · [report 経由の回帰](../../scripts/tests/test_experiment_observation_contract.py)

| ID | 結果 | 試験 |
| --- | --- | --- |
| T01 | PASS | 評価版導入前の真正な v2 で完全。評価済み78行の評価版は未記録 |
| T02 | PASS | 新 worker の停止・切替・定期観測と report で完全 |
| T03 | PASS | 評価版を削除し旧 SHA のままでは ArtifactDigestMismatch |
| T04 | PASS | 評価版を削除し SHA と対応 receipt を更新しても RequiredObservationMissing |
| T05 | PASS | 観測版を2に変更し旧 SHA のままでは ArtifactDigestMismatch |
| T06 | PASS | 版を2に変更して再封印しても RequiredObservationMissing |
| T07 | PASS | 未知の文字列の評価版を拒否 |
| T08 | PASS | 配列型の評価版を拒否 |
| T09 | PASS | 実 worker のターン0、容量 null と正当な欠測理由を受理 |
| T10 | PASS | 定期観測の評価版欠落を再封印後も拒否 |
| T11 | PASS | モデル切替の前後を個別に改変し、双方で評価版欠落を拒否 |
| T12 | PASS | 生成元不明、既知旧ビルドへ外側だけ書き換えたケースとも不完全 |
| T13 | PASS | 固定旧 Baseline 2試行のコピーで読取と再集計が成功 |
| T14 | PASS | 新 checkpoint から分岐した子を再開し、正常観測、report、checkpoint 事後監査を確認 |

前回拒否した13形態はすべて再封印したコピーで拒否した。非整数・真偽値・旧観測版、表外容量、不正 origin・revision・表版・評価版、定期容量欠落、評価済みと欠測の併記、欠測理由の重複・不正な回復可能フラグ・未知理由。正当な初期観測と後続観測は実 worker が生成したものを使った。

## 実行・互換性・回帰

- 新しい二段階 Fake 試行は正常ターン1→2。初期・定期・切替前後と2本の checkpoint、初回 checkpoint からの分岐、子の再開・観測・完全な report を確認。親・子の checkpoint で同一住人 ID の容量・版、記憶 revision と job を再照合した。
- 別の短い Fake 試行を一時停止し、0ターン時点の実 worker の異常時観測を取得。artifacts の検証成功、report の materialsComplete=false を確認した。停止時点に静止性がない予算不足試行は、既存の QuiescenceRequired を記録した。
- 評価版導入前の 600 ターン3名試行 cdcc7e17-0a96-4889-b578-d00d1898525e と、前回の1名 f6feaf01-8912-4c09-abc1-cc9fb6eef053、3名 aa448d93-4295-4eb1-a090-6f5dc96290f5 はコピー上の report が完全。前回の1名と3名は評価版を持つ v2 として扱い、旧資料の評価版を補完しなかった。
- Python 通常回帰は55成功、長時間2件 skip。AR-01 の共通定義入口、AR-02 の CLI・直接 JSONL・ループバック、元の16件、観測・切替・復元を含む。
- Rust は観測と容量表 parity 2件、Native 外部パイプ15件、#135 評価版 v2 契約5件、採取・元出典3件、承認と喪失境界3件が成功。通常 app-shell build と worker のバイナリ分離検査も成功した。DEV テストの既存 dead_code 警告1件。新規依存は0。
- E2 は同一住人の観測と checkpoint、E3/F02 は観測後の採取、長いページ列、出典再計数と旧資料の欠落拒否を確認。前回の600ターンの走行と会計・出典の証跡は [前回の検証](AR_VERIFICATION.md) に記録した。

今回の未実行項目は新 worker での600ターン全面再走、Rust 通常 workspace 全体、UI 全体、Clippy、既定 ignore 全体、GitHub Actions、マージ後 main、実機配布、Phase 3b/3c。GitHub Actions は手動無効。観測契約の変更を対象に、600ターンは読み取り互換性を検証し、現行の初期化から復元・report までを短区間試行で検証した。

## 保全・ビルド

保全先は %USERPROFILE%/.codex/mederium-review-evidence/phase3a-r-ar03-final-20261212。実行 exe、exact-build-inputs.zip、source-and-worker.json、short-trial-final の journal・plan・観測・採取・checkpoint、short-trial-sha256.json、Red/Green と対象回帰ログを保存した。

| 項目 | 照合結果 |
| --- | --- |
| 実 worker SHA-256 | 8700dca4a2a36c2e39b122db5066a8be9d4b1573ceec639f4ae379bf0c13caba |
| compatibleBuild | 09b8155a75c2bbe8cd72ceb80598f8b050d99ed939f83c964ff83bbf5a586840 |
| exact-build-inputs.zip SHA-256 | 9f2d51dc2d5c17ed82c735953128f3e8428400c5dd85e987c6cd50ae651975b5 |
| 実行ソース | Rust 2c5af0c8030b682015eed1815bc11d47ad6fdd84、Python 3799bf86ddcd2433414e6652d7c31151a4dd4848 |
| 入力と条件 | Rust 244項目、Python と試験35項目。Rust 1.99.1、Python 3.12.10、x86_64-pc-windows-msvc、offline・locked・experiment-dev |
| 新合成試行 | 親 2f54d981-9355-4642-8503-7802088ebd3b、子 e3a00a82-a4a4-4f3e-8c76-9aa124b3abe2 |

ビルドは cargo build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev。指紋を実バイト列から再計算し、worker・新試行の checkpoint に照合した。旧と同じ2ファイルだけが Git blob と改行で異なる。固定旧 Baseline は作業開始・終了で保全索引41/41、証跡索引256/256、固定 worker の SHA-256 2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d、固定ソースを照合。実データへの書き込みは0件。

## 修正側の判定

| 項目 | 判定 |
| --- | --- |
| AR-01／AR-02 | CLOSED 維持／CLOSED 維持 |
| AR-03 残存指摘／R-A05 | PASS／PASS |
| 現行 main 相当の統合回帰 | PASS |
| 固定旧 Baseline の保全 | PASS |
| Phase 3a-R | PASS（修正側） |
| PR #137 の独立クローズ確認 | READY |
| Phase 3c | NOT READY |

既知の生成元を判別できる保全済み旧資料は読み取り対象。旧試行の再開は旧 worker とハーネスの組み合わせを使用する。既存の信頼済みローカル運用者と ACL の境界で、観測、journal、Native receipt、checkpoint を照合する。全証跡の任意改変に対する新しい認証は扱わない。実験での実 LLM、有料 API、実サービス接続、実計数、実モデル一覧は各0件。独立クローズ確認・マージ・マージ後回帰は今回の実行範囲外。
