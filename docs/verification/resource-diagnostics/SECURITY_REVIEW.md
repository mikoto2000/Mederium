# C5自己レビュー

レビュー種別は実装者による自己レビュー。独立第三者レビューではない。コードの性能正本は118369b、以後のCI/文書/分析gateの差分も対象とする。実API/有料LLMを使わず、現時点で未解決の重大な実装指摘はない。最終65項目の実行・PR最新head確認・main回帰を終える前に統合済みとは扱わない。

以下の表は統合CI前に行った自己レビューの記録。実行後の現在値は末尾の65CI/main回帰/cleanup結果を優先する。

| 境界 | 確認した実装・証拠 | 判定 |
|---|---|---|
| 通常版の情報公開 | libのfeature境界、通常と同じIPC/CSP/permissions/frontend、診断に新規commandなし。normalはwriter/型/解放変数をコンパイルしない | 構造/registry局所合格、実binary Debug/Releaseは最終CIで確認 |
| 保存/キー | fixed dev.mederium.simulation、Debug worktree分離、Release固定root、Simulation Generation2 namespace。旧ファイル/他版キーをcopy/migrate/deleteしない | 実Tauri context/namespace局所合格、Release gateを追加 |
| 秘密/自由文 | UUID/閉じたenum/数値を原則とし、generic JSON/message writerなし。例外の持続力理由は現在のcredential echo/構造/level照合後だけ。unsafe理由全体を省略し、過去理由を再取得しない | 短い所有ダミーキーの実Native echo除外・Known費用40保持・Pending/null理由・所有キー削除に合格 |
| 会計と原子性 | 業務commit後の任意読み取り、try_get失敗は欠損だけ。通信/結果/usageとWorld/E/ConnectionTestのreceipt・版を独立保持。Unknown/nullを0化しない | 実Native失敗/Unknownで回復0、既知raw99960/H0・Unknown raw100000/H549、追加RNG0 |
| 回復とモデル/期間 | 凍結参加者の開始/終了E、実terminal commit後のimmutable回復/careを観測。回復計算/SQL本文は一致、既存確定updateを借用。モデル変更でE/持続力/Worldをresetしない | 500正常/1500回復/50care・全員不足から再開、実Nativeモデル変更/能力再確認/休眠/更新/明示停止に合格 |
| logger障害 | process-global sinkなし、storeの弱参照、try_send queue256、record16KiB/file8MiB×4。producerでfile writeしない。開始失敗/書込失敗の警告は静的かつstderr失敗を無視 | 満杯/rotation/record制限/既存file保全/別store非組立/弱参照終了、閉じたstderrに合格 |
| 完全性/分析 | worker書込順sequence、drop counter、開始/終了。prefix消失/不正UTF8/部分末尾/重複/欠番を不完全とし、原文理由/入力を再出力しない。stage反復を別費用にしない | 分析11件・2run欠損0の500正常照合。最終CIは成果物gateでfiltered0を拒否 |
| 不変性 | 観測の追加推論/乱数/ゲーム時計読取りなし。値は既存結果/純getter/確定receiptから取得し、logger障害を業務Resultへ戻さない | 実Native36turn×OFF/ON/worker障害で公開履歴・E/World/usage/Memory/行動/Clock/RNG一致。最終CIでReleaseも実行 |
| 性能ログ | Record/emitのmetadata-only契約を保ち、共有はsealed recordのfile/rotation処理だけ。回復/元気精算/原子commit/実Native予約の固定operation/ID/Instantのみ | 実Native span/秘密field非混入・Debug/Release有限測定に合格。親子合計と実経過を混同しない |
| 通信保護 | cfg(test) RawWireだけをSource/route/credential authorization後に差し替える。共通response/echo/usageの抽出本文を一致確認し、実peer/redirect/timeout/取消/有限probe/新ID/Memory保全を維持 | 差替え時の実固定TLS12件とClippy合格。最終CIで通常/診断のTLSを再確認 |
| 依存/永続化 | Cargo.lock/依存宣言の追加0。Cargo.tomlの差分はfeature/binだけ。新schema0、旧DB互換/移行0。現行G2の自己永続化/再起動回復を維持 | 新規ライセンス対象なし、既存境界/退役33/台帳12/ambient4の回帰合格 |

## 修正した指摘

開始元気/正常回復の未観測、worker sequence逆転、観測組立失敗の偽complete、失敗ターンの終了E欠落、休眠再開理由の未識別、現行回復/元気精算/commitと実Native予約の計測点不足を、実際のRuntime Redまたは決定的故障テストから修正した。Fixtureのrevision/接続所属の誤指定は製品がConflictで拒否し、保護を弱めずFixtureを直した。回復抽出時の既存update入力渡し漏れと証拠抽出スクリプトの位置誤りも修正・再検証した。

[実行記録](RUN_RESULTS.md)、[形式](../../design/DIAGNOSTIC_TRACE_FORMAT.md)、[性能正本](PERFORMANCE.md)、[統合レポート](../PERFORMANCE_ENERGY_REPORT.md)。source/response/回復/予約の本文一致の証拠とrawログは共有workflow領域に保持し、最終CI manifestでhashを保全する。

## 残る確認

固定HEAD a8bbd28の最終65項目は全て成功した。[CI manifest](CI_RESULTS.json)。通常/診断のDebug・Release実binary、診断Release不変性と通常/診断TLS各12を実行済み。表内の「最終CIで確認」はレビュー途中の計画であり、実行済みの現在値は本段落と実行記録を優先する。「既存file保全」は診断ディレクトリとして指定した場所に既存ファイルがある故障試験のことで、有限ringの旧slotを無期限保持する意味ではない。

PR58の最新head e532563・review/thread/comment0・workflow停止/run0を確認し、通常merge60af83e、同コードmain回帰と専用worktree/branch通常cleanupを完了した。65CIと93保存成果物・main7ログのhashは[manifest](CI_RESULTS.json)を参照。重大な未解決実装指摘なし。実LLM品質/実モデル提供状況・metadata料金/全OS/配布GUIは未検証。有限Alpha計画は実行許可ではない。今回の限定DEV出力でIMP-006/007全体を完了にせず、IMP-043の製品機械検証とAlpha生成品質を分ける。
