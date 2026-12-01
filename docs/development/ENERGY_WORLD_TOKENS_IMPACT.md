# C0 現行調査・差分と影響

調査基点: main `e50fd350d5b367067d1f4b7a0ca5efef20640ea7`。専用codex/energy-budget-design。A PR32/33、B PR34/35は通常merge/main回帰/cleanup済み。C0は製品コード変更なし。[契約](../design/ENERGY_WORLD_TOKENS.md) / ADR0020 / R29〜32 / AC77〜94。

## 既存フェーズの証拠を再確認

POST_ALPHA_IMPACTのmain=P2/Phase4未開始は過去の調査。[PR5](https://github.com/mikoto2000/Mederium/pull/5) merge4abea33、[PR6](https://github.com/mikoto2000/Mederium/pull/6) merge253739c、[PR7](https://github.com/mikoto2000/Mederium/pull/7) mergef3c28b3、[PR12](https://github.com/mikoto2000/Mederium/pull/12) merge5e1286fのclosed/mergedを再照会し、最新mainのancestorとコード/試験を確認する。Phase1〜4のWindows Alpha実装が存在することと、全OS・全DEV・実モデル記憶品質の完成を区別する。

Bの最新main回帰477件/UI80件、通常/DEV×Debug/Releaseとnative/安全境界の48工程が現在の実行基準。後続設計を既存Fake合格から実装済みとは数えない。

## 差分の分類

| 対象・現行根拠 | 分類 | 後続で行う変更/維持理由 |
|---|---|---|
| domain lib energy、budget Balance/Requests/MoneyNanoUsd、settings | 廃止 | 固定grant比の元気をresident energyへ、世界単一token capへ。旧変換/5口座/料金型を残さない |
| domain budget pricing TokenUsage | 再利用 | input+outputとcache/reasoning内数の検証を金額型から独立させ、根拠/Unknownを加える |
| domain budget clock/period、desktop budget_calendar | 再利用 | high-water/60s乖離、IANA/DST/半開期間、重複period防止。口座の種類だけ置換 |
| engine TurnMachine::new / domain participation | 廃止 | 元気参加drawを除去。個別判断とSpeakerLotteryは維持/改訂 |
| engine AgentInput/Context energy u8、Decision | 改訂 | 精密元気は抽選用、定性的疲労だけpromptへ。decision-v4のkind/keepを追加 |
| engine gateway Request/Response account_targets、ExecutionStore | 改訂 | 正規化usage/根拠、世界/元気のaccount別結果を返す。金額targetを返さない |
| desktop Driver run_started_turn/live/preflight | 改訂 | 記憶wave→判断cohort→抽選→発話、全員元気不足witness、失敗時全員回復禁止 |
| turns commit_simulation_turn/経験/現在行動 | 再利用 | 既存atomic publication/CASにkind/energy recovery receiptを同居、正常沈黙を維持 |
| memory head/job/coverage/有限圧縮/復旧 | 維持 | 元記憶保護・成功head CAS・承認新IDは維持、予約先を世界/本人へ変更 |
| inference_binding prepare/reserve/claim/check_frozen_facts | 再利用 | payload/connection/model/credential/route revisionの凍結と一回send claimを保持 |
| transport/route policy/credentials/power/webview | 維持 | SSRF/redirect/proxy/peer pin/取消/秘密非返却/任意実行禁止。G1〜G6を未達構成で開かない |
| native_gateway/response_contract | 改訂 | 本文/通信/usageの分離とcredential echo拒否を維持。金銭解析/unsupported billingの送信条件は撤去しusage包含/上界契約へ |
| input_token_count/verified frozen payload | 再利用 | 計数数字だけを承認にしない、計数HTTP/生成要求を区別。新tokenizer全対応はしない |
| model_contract pricing/billing DTO・fee確認/期限 | 廃止 | 料金表入力/料金由来errorを削除。能力/output/context/adapter/上界の確認とfacts-scoped revisionは維持 |
| connection_methods Requests/Tokens/legacyMoney resolver | 廃止 | 統一token契約の能力判定へ。IMP-046の誤判定を新契約で回帰する |
| connection test review/lease/有限承認 | 改訂 | 世界/元気と別の有限token上界・1回claim・使用量記録。probe成功をactivity互換性の証明へ転用しない |
| budget_definitions/global/activity/money_policy/debt/overview | 廃止 | G2へ旧口座/金額/回数の永続互換層を作らない。Unknown/超過guardは新resource ledgerで維持 |
| management queue/target revision/receipts | 再利用 | care/予算/活気の安全境界とidempotency。定義不変の初回Accepted境界も維持 |
| World/Place/Agent catalog・immutable definition | 維持 | WORLD/SOUL固定、PLACE/名前/画像/モデル可変。stamina/energyはSOUL本文を更新せず別表 |
| SQLite migrations0001〜0039/既存mederium.db | 後続フェーズで対応 | C3のG2切替後C4で旧schema/旧互換コードを撤去。既存ファイルは開く/移行/削除しない |
| app_data root/lock/worktree identity/keystore | 改訂 | 世代2subdir/namespace。normal/DEV/worktree分離は維持し旧データ存在の安全案内 |
| App/BudgetPanel/ModelContract/ConnectionTestPanel | 改訂 | 既存導線と意匠を使いworld cap/活気/usageへ。料金/住人予算欄撤去、具体的修正案内維持 |
| SimulationPanel/AgentAvatar/Activity/沈黙表示 | 再利用 | gauge/care/休眠/控えめな世界残量。IMP-047の表示集約だけを維持 |
| 通知 | 改訂 | world/period/alert revision receipt。アプリ内通知のみ、同値保存や再起動で重複させない |
| normal metadata/CSV | 後続フェーズで対応 | C4のworld/period/model集計、request不変snapshot、UTF-8/quote/formula対策 |
| memory-dev Inspector | 維持 | read-only/独立bundle/詳細閲覧を保持。新しい実行診断へ不用意に統合しない |
| DIAGNOSTIC_TRACE_FORMATの全MEMORY再構築/全DEV画面 | 今回の対象外 | C5は指定の資源・判断・会計JSONLだけ。全IMP006/007を完了にしない |
| 実行診断build/型/writer | 後続フェーズで対応 | C5でdiagnostic-devを独立build、既存UI/Driver再利用、専用分析画面なし |
| profile.rs/分析script/finite Fake baseline | 改訂 | 通常版metadata-onlyは維持、廃止参加span/追加回復等の操作名とC5比較を更新 |
| ZIP codec/単独.md取込 | 今回の対象外 | 現製品未実装。G2 full保持/definitions Pending/秘密除外の版付き契約のみ更新 |
| defaults app共通LLM/予算template | 今回の対象外 | 未採用。旧住人固定予算の完成を理由に追加しない |
| Web/WASM/同期/BYOS/複数場/GM/一括判断 | 今回の対象外 | 依頼の除外範囲を維持 |
| 実LLM Alpha評価 | 後続フェーズで対応 | C5は有限評価計画まで。実行は別許可/予算、今回のFakeと区別 |

## IMP統合

IMP-026はモデル変更時の能力・計数・入出力/文脈・凍結revision・進行中hold/Unknownを維持し、元気補充/持続力再評価/世界予算reset禁止を加える。旧活動方式・金銭互換やdefault一括previewの完成は行わない。未採用共通LLMの採否を変えない。

IMP-031はIMP-043/C3へ統合し、確率的判断参加のみ廃止、精算後の元気比×desireの発言権を残す。旧E1a/E1b比較案を恒久optionにしない。IMP-030沈黙入力除外は保留。IMP-028の旧採用範囲の完了・PR/理由は履歴として保持しADR0020を後継にする。

IMP-021の住人別固定予算templateは後継仕様に存在しない対象。未決定の採否を新しい世界default設定の採用へ転用せず、追加実装しない。IMP-006/007はC5指定範囲だけ進捗を記録し、全文記憶trace/全画面の残件を残す。IMP-042/046/047の既実装の案内/沈黙表示を回帰条件へ置く。

## 切替の安全性と依存

C1/C2は新ledger/energyと隔離Fakeで検証し、旧稼働経路の安全条件をそのまま維持。C3でG2専用保存先と全native経路を同時に切替。C4で料金/旧口座/不要DTO/旧schema/互換試験を除去し恒久二重系を残さない。中間PRの状態を新製品の完成と呼ばない。

新依存は予定しない。既存SQLx/Tokio/serde_json/Jiff/UUID/sha2とAのwriterを再利用。domain無依存・engineはdomainのみ。CSV/有理数抽選/回復は整数・標準機能で実装。新tokenizerを実際に追加する必要が生じた場合は必要性/対応範囲/license/MSRVを実装前に確認し、全provider対応へ拡張しない。
