# 観察できる日常の実装・受け入れ計画（未着手案）

2026-12-01。[設計](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較](../quality/AMBIENT_OBSERVATION_EVALUATION.md)。今回は設計/文書/静的モックのみ。以下は製品着手許可ではない。既採用IMP-006/007も、既実装の記憶検査の許可を全turn writerへ無制限に拡張しない。

## 推奨するPR分割

| 単位 | 対象 | 前提/完了の証拠 |
|---|---|---|
| D0 今回 | 調査、設計案、モック、比較/消費計画、保留方針/台帳 | docs/候補schema/静的mock構造検査。新しい製品挙動/推論なし |
| O1 観測の最小縦切り | IMP-006/007、参加/除外/抽選/失敗/usage/料金のDEV read model | 形式/容量/実装着手を確認。追加LLM/RNGなし、通常版非混入、Fakeで観測A/A一致 |
| O2 bounded trace | 版付きmanifest/JSONL writer、rotation/Gap/不完全末尾 | writer失敗で業務commit/乱数/会計が変わらない。容量や空きdiskはDEVへ。通常版からexport/閲覧なし |
| E1 判断参加の比較 | IMP-031 | AOD-Q01の元気0/目的別予約を決定。Domain/Engineの短いTDD→driver/adapter→固定Fake比較→別承認の実LLM比較 |
| A1 行動の契約/純粋型 | IMP-032 | 4keyの新契約/Keep/Set、旧版拒否/互換を決定。通常版の現行契約を未完成状態で切り替えない |
| A2 行動の確定と保存 | IMP-032 | transaction/CAS/event/在席投影/migration/recover、旧receipt/記憶/Unknownの回帰 |
| A3 観察UI | IMP-032 | 正常な確定値だけをDTO化。A1/A2の条件が揃って採用された時だけ新契約を有効にし、画像付近へ表示 |
| S1 情景 | IMP-029 | 封筒type選択、閉じたcommand/kind、既存CHECKのmigration、公開/経験/再起動/冪等。活動機能なしでも単独可能 |
| P1 必要時のみ | IMP-039に連携する新prompt条件 | B0/E1/行動/情景の結果を見て別採否。新しい積極性の文言を勝手に重ねない |
| H 保留 | IMP-030の入力除外 | 他改善後も必要と判明し、別承認があるまでコード/切替/実験なし |

A1〜A3を小さく実装しても、全体の受け入れと採用前に通常版へ新しい行動を公開しない。実行時の隠しDEV解除を作らず、分離したテスト/専用ビルドで検証する。汎用状態エンジンや新plugin基盤は作らない。

## 影響する境界

| 層 | 既存を再利用するもの | 採用後に必要となる差分 |
|---|---|---|
| Domain/Engine | 予算/抽選/TurnSnapshot/最大一発話/固定draw | 参加政策の純粋関数、公開行動の型・staging、正常終端時の採用結果。時計/乱数/SQL依存なし |
| Native adapter | 厳格parse、用途契約、binding、入力計数/予約/精算 | body版に応じた新parse、action長/bytes/trim、旧版との拒否境界。responseの自己申告で版を選ばない |
| Storage | simulation_events/agent_experiences/turn結果/管理receipt | 行動table/revision、Place新kind、event+行動+turnのatomic commit、旧snapshot/receipt保持、publication_pending CHECKの移行 |
| Memory | 現行allowlist、原記録/coverage、50%努力目標 | 採用済みの公開行動/情景だけを本人/在席経験へ追加。沈黙sourceは削除しない。追加量で圧縮頻度を測る |
| Service/IPC/UI | ApplicationService/platform adapter、住人画像、円形封筒、通常/DEV分離 | 確定publicActivityの閉じたDTOとScene送信操作。reason/意図/private state/技術activityを通常へ返さない |
| DEV/trace | memory-inspectorのreadonly/別namespace/別build | turn read model/writerの不足部分を実装。raw入力/出力はdefault off候補、allowlistと完全性を先行 |
| ZIP | formatVersion2の計画、秘密/Unknown/非巻戻し | fullに確定公開状態と履歴、definitionsは初期unknown案。P5未実装であり今回の復元実績なし |

## 実装時のテストリスト（候補 AOD-C01〜C18）

正式R/ACへの採番/採用は後続判断とし、既存AC02〜04/09/17/39/44/55〜58の回帰を併記する。

| ID | 期待する振る舞い | 層/方法 |
|---|---|---|
| AOD-C01 | energy0/1/85/100、元気丸め0だが残高正、利用量不足/会計guard/Unknownで用途ごとの判断対象が採用政策どおり | Domain/予約/固定clock |
| AOD-C02 | 全適格者が独立判断でき、false/ゼロ重みは発言権なし、同じsnapshot・安定ID順で応答順が勝者へ影響しない | Engineの固定draw/Fake |
| AOD-C03 | 発話予約は精算後に再確認、最大一発話、生成失敗後の再抽選/同ID再送なし | gateway/Engine |
| AOD-C04 | 新版は4key必須、Keepにtext/Setに未知field/省略/null/空白/改行/長さ/bytes違反を拒否。旧3keyは旧版のみ | strict parser/body版 |
| AOD-C05 | 偽の版/入力改変/古いbinding/期限/口座期間が閉じ、正確な計数/安全上界なしでは従来gateを維持 | native契約/loopback |
| AOD-C06 | 正常なfalse/非当選/全員falseでも行動提案をstagingでき、未確定の他人案を同turn入力へ混ぜない | Engine/入力capture |
| AOD-C07 | Keep/同一正規化textは現在値継続で重複eventなし。未判断/個人失敗は旧値、turn失敗/中断は新行動を確定しない | Engine/storage |
| AOD-C08 | 行動/公開event/経験参照/turn結果を同一transaction、CAS/commit故障は全部不採用。費用/Unknownは独立に保全、観察DTOの現在値/公開ログも同じread snapshot | SQLite故障注入 |
| AOD-C09 | 同turn再commitの冪等と旧terminal receipt互換、古いrevision/遅い応答が新状態を上書きしない | storage/復旧 |
| AOD-C10 | 在席者だけが公開行動/情景を経験し、後続snapshotにのみ反映。不在者/過去期間に事後経験を追加しない | allowlist/入退出 |
| AOD-C11 | 沈黙の内部event/UI履歴/本人経験/判断/発話/圧縮/経験turn数が現行のまま | projection/Memory/coverage |
| AOD-C12 | normal DTO/DOMには公開行動だけ、reason/気分/意図/記憶/技術activity/抽選/秘密sentinelなし。主チャットに行動差分を全件流さず、保存/経験は保全 | serialization/通常×DEV build |
| AOD-C13 | 発話と睡眠等の不整合、設備/人格/世界/外面性、意味のない変更や私的内容はgolden+人間評価で検出 | 品質評価。構造検証を意味保証と呼ばない |
| AOD-C14 | 初期unknown、pause/stop/reopen/退席/復帰/別場所/予算枯渇で新しい行動や自動推論を捏造しない | lifecycle/一時DB |
| AOD-C15 | SceneとThemeを別kind、次実turnで一度だけ公開、投入LLM0、未確定receiptと公開を区別、命令や他人の行動を強制しない | 管理/HTTP呼数/投影 |
| AOD-C16 | 画像付近の長い行動が折返し、チャット/操作バー/追尾/過去閲覧が保たれ、通常UIに操作要求/余計な通知が増えない | headless UI/必要時だけ承認済み実機 |
| AOD-C17 | 観測有無でLLM/RNG/公開結果/会計/記憶が一致。trace容量/queue/drop/ディスク障害/末尾不正を完全性として扱う | A/A・bounded writer |
| AOD-C18 | full/definitionsの新旧fixtureと秘密除外、復元後Paused/非巻戻し。P5実装後だけ実績にする | ZIP（今回未実装） |

実装時は1つずつ失敗確認→最小修正→整理の短いTDDを使う。文章のみの今回に形式的な製品テストを増やさない。今回のmock/schema構造検査は先にRedを確認し、製品の行動更新が通った証拠にはしない。

## 今回の設計検証と残作業

文書links/表/採否整合、`test_ambient_design_contract.py`、既存`test_backlog_contract.py`をCI相当で実行する。製品Rust/React/DB/依存は変更しないため全製品CIの再ビルドや実機Computer Useは今回の必須検証にしない。既承認PR25の全40項目結果を新候補機能の合格へ転用しない。実LLM比較は接続先/モデル/回数/出力/費用/期限等の別承認後。

人間がAOD-Q01〜AOD-Q08の各候補を判断し、採用された範囲ごとに実装着手を依頼する。設計のmain統合と、機能採用/製品完成/実測成功を同義にしない。
