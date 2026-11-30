# Phase 4 実行記録（途中経過を含む）

2026-11-30棚卸しで最終結果を再照合: [PR #12](https://github.com/mikoto2000/Mederium/pull/12)のhead `7aa7b8730f08217b35e939c5a9414477c9904954` は全36 local CI合格後、`5e1286f0bb7534b6ad7fd8d81f973fa1ccf7badc` へ通常マージ済み。PRにmainのRust396/UI40・両frontend・文書/構造/起動回帰とworktree削除を記録。以下の「未完了」は途中結果として保持する。後続PR13で正常時カード撤去/復旧UI、PR20で活動・金銭分離を更新した。全DEV/trace・実LLM品質・他OSの完成には読み替えない。[全件棚卸し](../../quality/IMPROVEMENT_BACKLOG_AUDIT_2026-11-30.md)。

base main f3c28b3。依頼者の2026-11-29の後続依頼により、最新仕様を反映したPhase 4の実装・レビュー・ローカルCI・通常マージまでを進める。実API許可は別で、Phase 3の全枠は終了している。Actions停止とローカルCI代替は継続する。

## 現時点で確認した実装

- 純粋domain: floorによる圧縮対象数、99/100/101/104/105と設定変更・大幅超過・token起因、Unicode scalar分割/coverage、深さ16/生成段階128の有限上限、厳密なtoken進捗、turn→event→fragmentの候補選択。
- SQLite: 既存migration1〜29を維持し、30〜32で本人のimmutable source snapshot、active head、job/step/generation、attempt、中間要約、受信候補を保存する。
- 元経験/公開履歴は削除せず、active headが確定した範囲を通常の本人入力から除く。保存Selfの技術値をそのまま主観記憶にせず、世界内の短い自己投影へ変換する。
- 範囲DAGの欠落/重複/順序/hashとhead revisionを確認し、head+確定範囲+job終了を同一transactionで更新。最後の書込失敗でも旧headと成功済みstagingを保持する。
- 送信後に本文が不明なら明示的新ID/新予約のみ。旧応答は新generationに採用せず、旧/新費用を保持する。受信済み候補は出力token計測より先に保存し、再起動後は送信権限を持たない後処理だけのleaseで検証できる。

TDD: module/method未実装、Preparedのままの再起動状態をRed確認後にGreen。memory_rules4、memory_storage9、domain/engine既存回帰が合格。保存試験は100ターン・不完全/逆順範囲・段階統合・旧遅延応答・同一command replay・再起動・最後の更新失敗のrollbackを含む。通常metadataに記憶本文/hashは返さない。

## 残る工程

モデル別のtoken計測と厳密文脈確認、durableな分割/統合frontier、本人Summaryの会計/通信、ターン進行への結合、設定/通常復旧UI、専用DEV read-only観測と通常ビルド除外、全体scenario/GUI、最終レビュー/ローカルCI/通常マージ/マージ後回帰/清掃は未完了。現時点をMemory Alpha完成/G4達成とは扱わない。

実APIは0回。実接続が必要になった場合は、実装とモック検証を整えてから宛先・model・本文・回数・最大出力・費用・期限を具体的に提示する。品質の人間評価は機能合格と分ける。

## 実行器の境界検証

migration33で永続frontierと段階別出力上限を追加。モデル依存の計測・文脈確認・生成をportに分離した実行器を実装し、分割→段階要約→統合→head CASをモックで確認した。人格変更前のjobは計測前に拒否し、本文のない中断ターンは生成なしでcursorを進める。受信済み候補の計数待ちは本文と既精算を保持し、再開時に生成しない。生成段階上限は再実行しても更新しない。

TDD Red: 人格変更後に計測1回、空区間InvariantViolation、計数待ち候補が再開不可を確認し修正。memory_storage全16項目合格。domain/engineのモデル・時計・乱数非依存を維持。実API0回。製品Driver/native/UI/DEV結合と最終CIは引き続き未完了。

## Native / Driver 結合の途中結果

migration34はモデル束縛された計測intentと成功計数を保存する。1job/generationで最大1024件、同一入力の成功計数は再利用する。送信済み計数に対して自動で別IDを作らず、予約/計数intentが一度もないと証明できる未使用IDのみ予算補充後に継続する。計測専用IDは生成へ転用できない。Summaryの実行ID・本人・段階・本文・出力上限をnative admissionとclaimで照合する。

Driverは記憶整理を抽選前に実行し、本人Summaryの精算後に予算とactive inputを再読込する。保存frontier/headの採用直前はSQLite書込み境界内で元のlifecycle/network fenceも確認する。Mockは明示的fixtureのままで、Nativeからのfallbackはない。

進捗/目標量は同一モデル・同一frameで本文と空本文を計測した差分を使う。tokenizerの境界効果があるため、これは本文の厳密token上界や予算認可ではない。全Summary生成のcontext/max_output/費用予約には従来の完全bodyに束縛された計数証拠を別途使い、UnverifiedUtf8Bytesは従来同様に厳密Tokens/従量token料金へ使用しない。

検証: Driver100turn→Summary→Decision（圧縮済みraw除外/公開履歴保持/本人2回精算）PASS。memory_storage17 PASS。native計数2項目PASS（最後の活動枠後でも補助計測可、生成転用拒否、改変本文拒否、計測再送拒否、成功計数cache）。Rust libは141 PASS/12 ignoredを一度確認後、復旧テストを追加した。隔離localhost:443 TLS試験はNative SummaryのRequests/Tokens/Money各方式でPASS、外部通信/実APIキー0。

未完了: token起因の早期圧縮と最終Decision文脈確認の結合、設定変更/有限上限継続の明示復旧、M07/D10 UI、専用DEV viewer、GUIと受入scenario、最終レビュー/CI/マージ。今回の途中結果をG4達成とはしない。

## 早期圧縮 / 運用表示（途中）

TDD: 99turnの長い本文が圧縮なしでDecisionへ進むRed→分割/再統合後に文脈確認してDecisionへ進むGreen。Nativeも抽選前に完全なDecision bodyを準備し、成功した計数証拠を保持する。同じ本文を他住人の整理後に再計数しない。最後の補助計数枠を使った後にも、保持済み証拠の生成を許可できる（新たな計数の枠確認は実際の計数準備が担当）。抽選時と実行時に最新口座を再確認する。

価格だけの更新は、prompt/adapter/計測条件/接続revisionを除く価格非依存fingerprintで互換性を確認し、成功stagingを維持する。計測条件やPLACE本文の変更は旧jobを拒否する。圧縮できる経験がなく背景だけで容量を超える場合も、生成0でConfigurationBlockedを保存し、通常画面から原因を確認できる。

M07運用情報を予算画面に追加。通常IPCは件数/状態/固定原因のみ。未知原因や追加の秘密本文を表示しないUI試験を追加しnpm test全38PASS。MemoryReviewRequiredから予算画面を案内する。復旧操作/DEVの実装は未完了。

Driver回帰36PASS/4ignored（早期圧縮追加時点）、最後の補助枠テストPASS、料金更新互換性テストPASS。memory_storageはPLACE変更含む18PASS後、背景のみブロック試験を追加。Windows localhost明示試験は接続/3人PASS、従来の容量不足理由がMemoryReviewRequiredへ変わったため1人試験の期待を更新し、原因metadata確認を追加した。再検証待ち。実API0回。

## 有限継続と確認画面（途中）

migration35（適用済み・以後変更禁止）は段階/試行のjob generationと、immutableな世代移行・承認receiptを追加する。生成上限1/8/32/128を明示選択し、深さ16/計測1024の新しい有限世代で続行する。成功済みstagingを保持して深さの基点を新世代に移し、coverage DAGは世代・深さ・ordinalの単調性を検証する。旧世代の送信権限・採用権限は無効。保存済み候補を含む場合は後処理だけを引き継ぎ、再生成しない。

通常M07/D10の確認は5分・power stamp・設定/口座/経路/credential metadata revisionに束縛したnative handle。旧予約/Unknownを単位別に保持し、追加活動量・生成/計数上限・安全側の費用上限を別表示する。Nativeの追加費用上限は完全context/output capから算出し、料金更新で承認済み上限を超える新送信を拒否する。確定後も自動開始せず、明示的な世界再開が必要。設定が変わった場合の再評価は送信0で旧jobを終了し、元経験・確定head・auditを残す。

検証: memory_storage24PASS、Native承認後の値上げ拒否PASS、Driverのpre-sleep review拒否/receipt replayで上限二重更新なしPASS。npm test40PASS/buildPASS、通常Tauri registry2PASS、構造境界checkPASS。frontendDist未生成で一度Tauri compileが止まり、frontend build後に再検証合格。実API0回。DEV viewer、100turn製品scenario、GUI、最終レビュー/全CI/マージは未完了。

## 製品結合・GUI・最終レビュー

この節が上記の途中結果を更新する。純粋domain → SQLite snapshot/候補/frontier/head → model別meter/native Summary → 抽選前Driver → M07/D10確認付き復旧 → 独立DEV最小検査まで実装した。通常版から記憶本文を返さず、元経験/公開履歴/旧費用/Unknownを保持する。migration1〜35は適用済み・変更禁止。

| 検証 | 結果 / 根拠 |
|---|---|
| memory_storage | 25 PASS。有限継続、保存候補の後処理のみ、旧Unknown、遅延旧応答、head CAS/rollback、資源超過の事前拒否とmetadata再評価を含む |
| 100ターン製品Driver | 3人格・実ターン100、退出10turnの経験除外、再参加、人格/モデル設定変更、失敗/承認付き新世代/new-ID lineage、確定記憶/公開履歴/Unknownの再起動保持がPASS。試験のmemory_turns40はfixtureであり製品default100を変えない |
| BudgetWaiting | 全員が予算だけで停止した場合のrun_intent保持、補充で新しいpermitだけを発行、古いpermit無効、再開deadlineを同一interval設定が上書きしない回帰PASS |
| Native金融/計数 | 完全bodyに束縛したSummary、計測専用IDの生成転用/同一ID再送拒否、最後の本人活動枠後の補助計数、契約変更拒否、価格だけの変更時staging保持、承認後値上げの新送信拒否を検証。localhost counted TLSはRequests/Tokens/Moneyを分離 |
| frontend | 40 PASS、通常/DEV build、format PASS。通常本文sentinel/未知failure反映拒否、確認checkboxと正確な整数金額、platform command境界 |
| DEV collector | read-only接続のUPDATE/DELETE拒否と既存データ読取PASS。collector/DTO/handler/frontend/ACLは通常buildから除外 |
| Windows GUI | 分離した架空・Mock-only DBで通常観察/予算M07/D10とDEV記憶検査を操作。対象8経験turn/追加生成1/旧Unknown1 requests、未確認時確定不可、確認後generation2を保存してもturn57/Paused/run_intent0を保持。再評価は説明を確認してEscape取消。DEVで要約/生経験/実入力/旧attempt/単位付きUnknownを閲覧し、DB SHA-256前後一致 |
| build境界 | 通常/DEVの別identifier/store/資格情報namespace、3 read IPCのみのDEV registry、通常からDEV IPC拒否を実Tauri mockで確認。Debug/Releaseの4構成をビルドするlocal CIへ追加 |

GUIの検証コピーは起動前にDB未存在を確認したworktree別rootへ配置し、所有markerを付けた。既存データ・実キーは使用しない。検証アプリは通常終了した。スクリーンショットと最終SHA別CIログはリポジトリ外扱いの `.workflow-state` に保持する。復旧保存後の明示再開案内と、取消/確定後のopener focus復帰を製品へ追加した。

Clippyのtest module位置に関する2件を修正し、通常/DEVそれぞれ `-D warnings` を通した。資源読込の上限は過大な保存sourceを先に読み込めたRedを確認後、SQL集計で拒否するGreenへ変更した。新しい依存version追加なし。unicode-segmentationは既存lockのMIT/Apache2版をadapterで直接使用し、ドメインへ追加しない。

最終clean HEADには `scripts/local_ci.ps1` を実行し、通常回帰・明示localhost試験・通常/DEV Debug+Release・両Clippy・文書/構造/隔離安全試験をまとめて確認する。対象SHA別の成功/失敗、通常マージとマージ後回帰・専用worktree清掃は[PR #12](https://github.com/mikoto2000/Mederium/pull/12)と作業記録へ記録する。途中の単体合格を最終CI合格へ流用しない。Actionsは停止を維持する。

実API0回、実LLMの記憶品質/面白さは未検証。[対応範囲と評価手順](LIMITATIONS.md)、[DEV手順](DEVELOPER_INSPECTOR.md)、[安全性レビュー](SECURITY_REVIEW.md)。

## 補助計数予算の待機に関する追加レビュー修正

最初のclean HEAD `2b00703`でローカルCI全36項目合格後、補助計数予算が枯渇した本人を直ちに再dispatchできてしまうreadinessをRedで確認した。記憶jobが入力計数の予算待ちと記録された場合に限り、補助の5口座で無課金1要求の可能性を確認し、補充までBudgetWaitingを保つ。既に完全body計数を保持する通常生成は、最後の補助枠後でも利用できる既存規則を維持する。実際に送信したcounterの不正/取得失敗は技術障害として区別し、自動再要求しない。修正後の最終SHAへ全CIを再実行する。
