# 基本設計 外部レビュー対応記録（2026-11-28）

レビュー対象/作業base/最新origin main: `324d98f2bd9c590fafa0cb67d1e402104a7c1632`。開始時fetchで後続変更なし、既存未commit変更なし。対象は企画/シミュレーション/基本設計/UI/受け入れ/試験/開発・P0計画。今回も設計修正だけ、P0 probe/実API/製品コード/ひな形/migration実装なし。PNG再生成なし。

## 判定と総合結果

14件を現行資料と照合し全件Accepted、設計/計画上対応14・未対応0・現時点の追加人間判断0。H-06は確定式を変えず、旧手動補充分母加算が提案だったことを確認して基本容量へ具体化した。既存合意との矛盾が後で提示された場合はQ31をDecision Requiredへ戻す。

「Accepted」は指摘の妥当性と修正方針の採用であり、アプリ/OS/APIの実測成功ではない。H-01のキー付きLAN HTTPは別明示承認を伴う限定例外を採用、M-07の具体timerとH-04の分割上限は検証後確定する。機械的に安全制約を解除せず、同ID自動再送/任意URL/無制限予算/実績削除は引続き禁止。

## 全指摘の妥当性・対応表

ファイル名はdocs配下。試験Cxx/Vxxは計画で全件未実施、今回の結果は文書整合/境界事例の机上検査のみ。

| ID | 判定・理由 | 要件 | 採用修正/対象ファイル | 追加試験 | 未決/残余リスク | 今回検証 |
|---|---|---|---|---|---|---|
| H-01 | Accepted: loopback限定は自己管理LANを妨げる | R08/R09 | design/SECURITY, LLM_INTEGRATION、simulation/CONFIGURATION、ui/UI_SPECIFICATION、verification/PHASE_0_PLAN。LAN/mDNS/IP/pin/proxy/キー別承認 | C16 V10 AC16 | Q32、LAN平文/悪意端末、mDNS実機未確認 | URL/DNS/credential変更の拒否境界を照合 |
| H-02 | Accepted: 製品会計完成依存では実API実現性判断が遅い | R08/R13 | development/IMPLEMENTATION_PLAN, DESIGN_TASK、verification/PHASE_0_PLAN。隔離単発probeと製品gateway gateを分離 | C17 V02 AC13 | provider許可/専用キー/費用/出力/回数・実請求確認待ち | 今回呼出し0、許可欠如時fallbackと秘密破棄条件を照合 |
| H-03 | Accepted: metadata自動取得なしと利用不可は別 | R05/R08 | design/LLM_INTEGRATION、simulation/CONFIGURATION, BUDGET_ACCOUNTING、UI/Phase0。課金特性×方式、手動profileと確度 | C18 V02 AC17 | Q33、手動値/推定の正確性は保証外 | 無課金回数/有料価格不明/厳格tokenを比較 |
| H-04 | Accepted: event分割だけでは巨大一件/summaryで停止 | R06 | simulation/MEMORY_MANAGEMENT、design/PROMPT_SPECIFICATION, DATA_MODEL。scalar fragment/coverage/staging/有限統合/CAS | C19 V11 AC20 | Q34、固定context過大/品質/段階費用 | 巨大本文/結合文字/不縮小/最小単位過大の終端を照合 |
| H-05 | Accepted: 単一Unknownは部分精算を表せない | R05/R10 | simulation/BUDGET_ACCOUNTING, STATE_TRANSITIONS, EVENT_CATALOG、design/DATA_MODEL, LLM_INTEGRATION, ERROR_HANDLING。transport/result/usage/口座独立 | C20 V03/12 AC18 | 遅延料金と手動根拠、provider実績未検証 | 回数1確定/金銭Unknown、重複/訂正/crash/跨期間を計算 |
| H-06 | Accepted: 分母加算は補充の回復効率を下げる | R05 | simulation/BUDGET_ACCOUNTING, CONFIGURATION、design/DATA_MODEL、UI、product/GLOSSARY, OPEN_ISSUES、ADR0010。B固定/G補充 | C21 V03 AC19 | Q31、別の既存合意提示時は要承認 | B100消費100/補充100→E100、hold20→80、B0→0 |
| H-07 | Accepted: 課金照会だけでは失われた本文は戻らない | R05/R06 | simulation/MEMORY_MANAGEMENT, BUDGET_ACCOUNTING, STATE_TRANSITIONS、design/DATA_MODEL, ERROR_HANDLING、UI。旧hold+承認新ID/新予約/段階generation | C22 V11 AC21 | Q34、追加費用/予算不足、結果照会機能未確認 | 旧遅延応答は精算のみ、step/head二重commitなしの条件を照合 |
| M-01 | Accepted: Self保存と本人入力が混同される | R07 | simulation/INFORMATION_BOUNDARIES, EVENT_CATALOG, MEMORY_MANAGEMENT、design/PROMPT_SPECIFICATION。投影allowlist、技術eventは管理用 | C23 V11 AC22 | LLMが技術理由を出力する場合は採用しない | 全用途のsentinel対象・感情捏造禁止を確認 |
| M-02 | Accepted: global revisionは無関係操作も競合 | R01/R04 | design/DATA_MODEL, ARCHITECTURE、simulation/STATE_TRANSITIONS、UI。対象別accepted/applied、FIFO、依存失敗/再編集/冪等 | C24 V12 AC24 | multi-target/削除等の適用時再検証 | 同turn4操作、同対象先行失敗、crashを机上追跡 |
| M-03 | Accepted: 単一世界で二重の予算入力は負担 | R05/R11/NFR02 | simulation/BUDGET_ACCOUNTING, CONFIGURATION、ui/UI_SPECIFICATION, UX_GUIDELINES、OPEN_ISSUES。通常1組/内部2scope・高度分離 | C25 V09 AC25 | 独立設定時の説明/UX実測待ち | linked更新rollback/全体二倍ではない制約を確認 |
| M-04 | Accepted: Unknown一件で世界閲覧まで拒否は過剰 | R10 | design/EXPORT_FORMAT, DATA_MODEL, ERROR_HANDLING、simulation/STATE_TRANSITIONS、UI。Paused閲覧復元/会計guard/非巻戻し | C26 V12 AC23 | 別端末合算保証なし、根拠矛盾は要照合 | 同/別installation・旧receipt・Unknown保持を照合 |
| M-05 | Accepted: JSON本文だけでは直接共有しにくい | R01/R10/NFR01 | design/EXPORT_FORMAT, DATA_MODEL、ADR0011、PROPOSAL、UI。独立.md+metadata、revision/head/manifest、定義新規取込 | C27 V12 AC23 | Q35、entry上限/大規模/形式実装は未検証 | full/definitions/単独.md/MEMORYを区別し参照を確認 |
| M-06 | Accepted: 同snapshot予約不一致は整合性障害の可能性 | R05 | simulation/BUDGET_ACCOUNTING, SIMULATION_RULES, STATE_TRANSITIONS、design/ARCHITECTURE, ERROR_HANDLING。全製品会計actor入口、revision条件付き予約 | C28 V03 AC26 | 時刻/価格/別テスト等の正当な変化 | Stale/事前不足/Invariant/Storageを分け、全件再抽選なし |
| M-07 | Accepted: 全体120/最大600の固定はlocal向けに未検証 | R02/R08 | design/LLM_INTEGRATION、simulation/CONFIGURATION、UI/Phase0。connect/headers/read/total/cancel/終了の責務 | C29 V02/10 AC17 | Q33、600/1800/7200は候補で実測待ち | 180秒超の排他と打切り後hold、timer開始点を照合 |

## 採用設計と不変条件の再レビュー

- 構造: Tauri/Rust/React/TS/3Crate/actor/ApplicationService/SQLite/OS store/set-only/BYOKを維持。新しい汎用plugin/分散lock/同期/任意agent toolは追加しない。
- 会計: 全scope予約は一括。transport/result/usageとreservationsを分離し、重複evidenceと口座revisionを比較、差分消費/残holdだけ解放。旧期間holdと新期間Dは一回、実績超過債務の振替は請求総額に二重集計しない。
- 分割: 原文hash/半開byte範囲は保存参照のみ、LLMには本人内容/継続labelだけ。source進捗またはtoken縮小がなければ停止。固定入力過大は設定問題へ、深さ/回数capで自動無限化しない。
- 復旧: 同ID自動再送禁止は維持し、新ID承認と新予約で本文だけ失われた段階を復旧。旧応答は費用を消さず、step generationで二重headを防ぐ。結果照会は能力がある場合だけ、存在を仮定しない。
- revision: accepted/appliedを対象別に分離し、先行失敗で同target後続だけ依存失敗。修正commandで最後の有効applied値を新baseにでき、pendingが永久封鎖しない。
- 復元: full Unknownでも閲覧可能、送信許可は別guard。旧台帳/hold非巻戻しと別installation grant=0を維持し、認証/予算/会計照合前に再開しない。
- 情報: Selfは入力許可を意味せず、技術理由を経験に投影/物語化しない。本文fragment/中間要約にも同じallowlist。
- UI: 通常全体予算1組、内部app/world制約維持。容量変更と補充を分け、エラー/費用/平文/Unknownは高度設定の裏に隠さない。既存26画面内、PNGは旧版参考。

机上の再レビューで未修正の設計指摘はCritical 0 / High 0 / Medium 0 / Low 0。受容した残余リスクはMedium 1群（明示例外LAN HTTPの盗聴/改ざん）、Low 3群（手動profile/候補数値の実測前、provider遅延根拠、Markdown/巨大archiveの実装前整合）。これらは隠した未対応指摘ではなく、SECURITY/Q32〜35/V02〜12へ検証/運用条件を割り当てたもの。外部レビュアーによる再承認は未取得。

## 検証結果・未実施・Phase 0移行

今回実行するのは`python scripts/check_docs.py`、`git diff --check`、旧R/AC行の不変確認、PNG/製品ファイル追加なし、リンク/表/IDの横断検査と上記境界計算。実行後の結果とGit状態はDESIGN_REVIEW/最終報告/作業記録を参照。C16〜29/V01〜12のアプリ/実機試験を実施済みと扱わない。

設計上はPhase 0を次の明示依頼で開始可能。現在の依頼では開始しない。有料probeはその開始許可とは別にprovider/モデル/用途/回数/出力/費用/期限の許可が必要、なければmock/localで実施し有料互換性未検証と記録。P0結果に安全性blockingがあればP1移行を止め、代替案/仕様判断を提示する。現時点で追加の人間によるプロダクト仕様判断を待つ項目は0、技術数値/互換性はP0で決定する。

変更文書一覧はこのPRのfilesと[資料索引](../../README.md)。追加ADR0010/0011、追加AC16〜26（既存ID不変）、追加C16〜29/V10〜12、Q31〜35。既存R01〜R13/AC01〜15は削除・再採番しない。Git baseは冒頭、PR/CI/merge/清掃の実結果は最終報告と共通Git作業記録を正本にする。

## 再レビュー時に追加で整合させた事項

- queue失敗後にtargetが永久に閉塞しないよう、最新accepted番号を維持した新baseの再編集経路を追加。
- secret登録の冪等性は本文/hashの永続保存をせず、同IDは保存済みstatusだけ返す例外とした。
- raw Evidence行のaccount=nullを含む一意性をSQL NULL任せにしないと明記。
- Denied/Unavailableを架空の落選へ変換せず、技術失敗を本人入力へ投影しない。
- .md編集は通常full検証を迂回せず、新規定義取込に限定。archiveの未認証originで既存hold/消費を減らさない。

## 文書検証の実測結果

`python scripts/check_docs.py`: PASS（59 Markdown、26要求/AC対応、26画面/PNG、Q01〜35、V01〜12/F01〜06、22成果物、全14指摘/C16〜29、リンク/表/コードフェンス/コピー/実装なしの検査）。`git diff --check`: PASS。mainのR01〜R13/NFR01〜02の15既存行とAC01〜15の15既存行は不変、PNGバイナリ不変。これらは設計文書の検査であり、アプリ/API/OS/分割品質の実測結果ではない。
