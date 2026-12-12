# Phase 3a-R 修正後の検証

以下は観測 v2 の修正時点の証跡。後続の観測 v3 の worker、旧資料の読取、新しい短区間試験は [AR-03 の最終受入準備](AR03_FINAL_VERIFICATION.md) に記録した。

## 固定ソースと worker

| 項目 | 検証対象 |
| --- | --- |
| Rust・Python の機能修正を含むコミット | 1d147a1795bf2a83ff0588a0dbb4699be8096b3e |
| ソース tree（全体 / crates / scripts） | 63d9462c274c1acf438ea823290c694a865f9d9b / 32542e9cd681fa13f27ffdc4e432a5cf5c89e144 / 2aa92e41152937241f0efb8f2a23210f985861a9 |
| main 取り込み点 | a3a488153c78b207c810fa5dc9679b9a0a1484bd |
| Cargo.lock SHA-256 | fe54827d94db35a4505ca165150f2e17acebc44a4ed2750a7ef079a2b9b28606 |
| 実行環境 | Windows x64、Rust 1.99.1、Python 3.12.10、x86_64-pc-windows-msvc |
| ビルド | cargo build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev |
| compatibleBuild | e86d29a7dbbeb6fc9a2178e9f0c8fa86e92f50efe94eea7b8171ea664663507c |
| worker exe SHA-256 | dd6c203b495a9aaafbce530fbb398c09493aafa04e242f8ec6edffc71fd46f88 |
| 実ビルド入力 ZIP の SHA-256 | 3022c277d5afb0cb5e8f2fcbbc83a2d111fd693b63142867541ebef9bf7274ce |

実行した exe と前後の照合記録は %USERPROFILE%/.codex/mederium-review-evidence/phase3a-r-ar-20261212 に保存した。Windows ACL を現在のユーザーに制限した。Rust ビルド入力244ファイルのハッシュを再計算し、Git blob との相違が experiment/offline.rs と resource_driver/native.rs の改行だけであることを確認した。実バイト列を ZIP に保全し、同じ互換フィンガープリントを再現した。機能修正後の差分は回帰テスト・CI・文書。実行入力とユーザー向け機能のソースに後続差分はない。

## 回帰と反例

| 試験 | 結果 |
| --- | --- |
| 通常 Rust | 494成功、23既定 ignore。#135 の評価版と固定資料の契約試験5件を含む |
| DEV library | 33成功、0失敗（低レベル fixture 修正後） |
| Native 外部パイプ | 15成功。実 worker パイプ・異種ビルドと破損 checkpoint の拒否 |
| Python 通常 | 54成功、長時間2件を既定 skip。元の14失敗・2エラーに対応する各テストも成功 |
| 共通定義・独立38ケース | 正常3・異常31を Python と実 initialize で検証。追加38ケースで入口が一致。許容原文を保存 DB で照合 |
| 直接 JSONL と CLI | 旧形式・版・定義 SHA・plan SHA・approvalRef・別試行・別フェーズ・改変後の条件を実 worker が拒否。拒否系の外部台帳・受信数は差分0。正規承認・再生・再起動・送信は成功 |
| 旧形式の承認と調停 | 新規合成試行で旧 Native 承認を作成してから修正版で起動。旧承認を使う preflight は拒否、既存精算3件は読み出し可能。usage 欠落と調停は Python 既存回帰も確認 |
| 最終予約とプロセス喪失 | 3成功。証拠なしでは wire 直前で拒否し、予約後・送信後・応答後のプロセス喪失で保留を保持 |
| 記憶力評価、停止、復旧 | 合成TLSの独立5試験と用途・予算不足・unknown・pause/stop の個別条件。usageなしでは保留1、容量なし、再送なし。容量確定後に喪失した試行でも確定値を保持 |
| 観測 | 独立11ケースを含む19境界値、Rust 容量表 parity、reseal した観測を report が拒否、固定旧2試行の読取監査は成功 |
| E1〜E4・F01〜F04 | 用途別 reasoning、住人 projection、出典照合、独立発行元署名、404ページ相当の負荷、監視48h、競合停止、再開・期限・drain の回帰 |
| UI・通常版 | UI52成功、通常製品 build と worker バイナリ識別の排他確認に成功 |
| Clippy・文書・書式 | 成功。Clippy の既存4警告、DEV テストの既存 dead_code 1件を確認。文書・書式・差分は静的検査で確認 |
| GitHub CI | Product Foundation は手動無効。再開時に直接 JSONL の承認反例と容量表 parity を検査する定義を追加。GitHub 上では未実行 |

HTTPS の低レベル transport fixture は、旧形式の grant のみを仕込んでいたため初回実行で2件が拒否された。証拠なしの拒否を検査してから、合成の承認証拠を付けて送信とクラッシュ後の保持を確認するよう試験を更新した。DEV worker は Windows の既定 Tokio スタックでの不安定さを取り除くため専用バイナリに8 MiBのタスク実行スレッドを指定した。通常製品の起動設定は変更していない。

## 合成600ターン

| 試行 | 正常ターン | 観測 | 確定 job | 要求 | トークン | 保留／超過 | 解放 |
| --- | ---: | ---: | ---: | ---: | ---: | --- | ---: |
| 1名 500→600 | 600 | 26 | 7 | 952 | 38,080 | 0／0 | 2 |
| 3名 250→500→600 | 600 | 27 | 24 | 2,330 | 93,200 | 0／0 | 2 |

- 1名試行 f6feaf01-8912-4c09-abc1-cc9fb6eef053、plan digest 164caaadf21ce153e8626248ffa75ffac335816ba52f98657e3027ca5f7515d4、definitions digest f2feb601d19e109267a191a77b50aae464b860e583d3113605d144d0eb1d7fbc。
  CP500 f0c2b0835fd5b9144edca718ab50c12e2029c5fd53c672443fe280646b65cf2d、CP600 aad89b3cacc34f345a55b489c34754afcb3e13c76c4d8db0e452c3e7d1e9a13e。
- 3名試行 aa448d93-4295-4eb1-a090-6f5dc96290f5、plan digest 310a10010a63eb8337d39f87f78dc0890ffd3ff175c7f6e1d2dcdf6f7c6845f5、definitions digest e3191ab1f1a51ba594d000c308ed24655b25cf05609bcec29cde77226da904e6。
  CP500 86dd65c00e248b500d301d828e022fa75d261a60c348b6778307986c87bde1d4、CP600 e1dedfe6210b0457d4c2afa4515398d15c56827d6969b1ff7ac8d32c7a8d3990。

3名試行は公開 606 行、出典 manifest 24 件、差分を含む 53 ページ。元 Experience を削って再封印した試料は FrozenMemorySourceMismatch で拒否された。両試行とも G2 と外部台帳を実行ID・利用量ごとに照合し、全容量が評価版 resident-memory-traits-v2、変換表 resident-memory-capacity-v1、revision 1 のまま CP500 と CP600 で一致した。3名の CP500 分岐 a773fee0-a87a-4d15-8b8e-b57ac8f03151 は元の 18 出典 manifest と住人別容量を引き継いだ。子の外部予約は0件、親の外部台帳に変化なし。異種ビルド・破損 checkpoint は Native 外部パイプ回帰で拒否した。

保存された合成試行は試行別の journal・定義・観測・採取ページ・checkpoint・照合要約を証跡ディレクトリにまとめた。共有台帳からは当該試行分の execution ID と精算量だけを抽出した。修正前の3名試行と比べると、Experience は4,592件から4,602件。確定済み境界が住人で511→515、記録係で513→514、園芸係で513のままだった。DB の事象種別を照合すると差分は沈黙5件と発話意思5件で、公開行・確定job・外部要求・トークン数は一致した。

実計数、実モデル一覧、実LLM、有料API、実サービス接続は各0件。ループバックと Fake の利用実績は合成値。固定旧 Baseline の旧600ターンは回さず、両索引と固定 worker の前後照合、旧2試行コピーの report で確認した。実機配布、既定 ignore 全体、GitHub Actions、マージ後 main、実環境の Phase 3b/3c は未実行。
