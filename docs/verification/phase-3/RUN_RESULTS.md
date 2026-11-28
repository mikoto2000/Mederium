# Phase 3 実行記録（作業中）

base: `253739c5177e4e03a9fc8340e89566688600c70d`。最初にREADME・資料索引・DESIGN_TASK・AGENTSを再確認し、後続のALPHA_TASKによる実装許可と過去の設計限定記録を区別した。実LLM/実キー/有料APIは使わず、G1/G3の未達経路は閉じる。

## Phase 2の終了確認

[PR #6](https://github.com/mikoto2000/Mederium/pull/6)をhead `356e5e7e95ddd4b6e3f33cd250110fafa3cb9516`の全check成功・未解決指摘なしで通常merge `253739c`。mainの[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46137259824)・[文書CI](https://github.com/mikoto2000/Mederium/actions/runs/46137259849)も成功。local mainでRust64 PASS/3 ignored、UI7 tests/build/format、Rust format、文書87/境界検査PASS。PR headのGUI-feature66 PASS/3 ignored、Clippy/native build、実S3 4caseと連続mock実UIの範囲は[Phase 2記録](../phase-2/RUN_RESULTS.md)を参照。

専用worktreeの絶対path・branch・clean・merge済みを確認し、通常のgit worktree remove/branch -dで削除。Git登録とdirectory消失を照合した。remote branchは保持。privateな旧LAN補完journalとbuild cacheはrootのignored作業領域へ保持し、アプリ設定/turn5の履歴/モック残95・92を保全。アプリは通常終了済み。適用済みmigration1〜6は両treeで同一bytes/LFと確認し、以後も編集しない。

## 現在の判定

テストリストを作成し、まず純粋な残量/元気・補充・期間更新をTDDで実装する。新しい実LLM試験の許可はまだ取得していない。Playable Alpha/Memory Alphaの完成、G1/G3全達成、Paid providerの実互換性を主張しない。

## 残量計算の最初のTDD

`budget::Balance`未実装のimportエラーE0432をRedとして確認後、固定容量BとG/C/H/D・債務吸収/返金を分けた不変値を追加した。補充、容量変更、期間更新、負残量、整数上限の5 testsがGreen。従来の元気関数も同じ計算に委譲し、domain/engine全24 tests・Clippy（警告拒否）・format・境界検査・文書89 filesがPASS。依存追加なし。cacheのhard-link不可警告はcopy fallbackであり、製品の警告/失敗ではない。

セキュリティ自己レビュー: この変更は純粋計算のみ。通信・秘密・IPC・migrationに変更なし。負残量を保持し、加算overflowはエラー、元気のみ0〜100へ丸める。期間更新は未解決holdだけを繰越し、未吸収債務の配賦・期間一意性・永続化は後続工程で検証する。この段階で実LLMゲートを開かない。

## 過去期間の債務計算

`CarriedDebt`未実装のE0432をRedとして確認後、旧予約の超過target・吸収allocation・未吸収を分離。仕様の2→一回控除、25→10/10/5/0、減額時の未吸収優先・最新allocation逆順refundを3 testsでGreen。根拠revisionの再適用はrefund0、同revision別値/古いrevision/期間巻戻りはConflict、負値を拒否、i64最大値も確認。domain/engine全27 tests・ClippyがPASS。

この値は閉じたoriginの横断調整専用であり、同一originへの適用を拒否する。請求実績はactual、残量調整はabsorption/refundで区別し、同一期間のCを再控除する用途には使わない。台帳との原子commit、複数債務のFIFO、period一意性はまだ未接続。依存/IPC/実送信の変更なし。

## 全scopeの送信計画

未実装importのE0432をRed確認後、本人とapp/world日月の5口座を必須とする純粋な計画を追加。金銭（USD 10^-9整数）/token/回数、全体各scope不足、重複・欠落・単位不整合、context、period/revision、無料0上限、元気0/負残量/未吸収債務/guard、見積りoverflowを6 testsでGreen。domain/engine全33 tests・ClippyがPASS。hard-link警告回避には小さい純粋crate用targetだけincrementalを無効化した。

token単価型の課金上界と固定回数料金の上界を区別し、後者はtoken上界がなくても金銭の有限予約を許す。厳格token方式はどちらでも上界が必要。価格欠落を無料へ変換せず、VerifiedNoChargeだけ料金情報なしの金銭0計画を許す。未保証token推定による無課金回数方式はcontext見積りの制限を残す。計画は口座period/revisionを固定するが、DBでの再検査・全口座atomic予約は次工程。従来mock経路の置換・ゲート解放はまだ行っていない。

## IANA calendar adapter

native module/RefillKind/Jiffの未実装import E0432/E0433をRed確認後、UTC半開区間とnative calendar変換を追加。NYの23/25時間日、東京の現地0時、うるう月/月替り/年替り、São Pauloの深夜gap、Apiaの欠落日、未知zone/固定offset/不正timestamp/manualの自動補充拒否を4 testsでGreen。workspace全82 PASS/3 ignored、全target通常featureのClippy・format・文書89/境界検査PASS。GUI-feature全体の再検証はP3統合後に行う。

直接依存は既存lockのJiff1.0.3のみ追加し、package集合/版の差分なし。必要性・MIT選択・MSRV・既定featureは[依存方針](../../development/DEPENDENCY_POLICY.md)へ記録。OSV照会はsandbox内DNS失敗後、公開名/版4件だけの許可済み外部照会で完了し、既知指摘0。LLM・LAN・実キーへの接続ではない。calendar変換は設定timezoneを読み、OS設定を変更せず、clockや補充承認を自動取得しない。period一意性とclock変更判定は次工程であり、この4 testsだけで完了扱いしない。

## Q06の期間内coverage

期間内のCと横断債務の二重控除になる未規定ケースを具体例付きでOPEN_ISSUESへ提示し、利用者が「期間内で賄えた分は再控除せず、不足分だけ繰り越す」を採用した。会計正本へ反映。未実装E0599/E0432のRed後、origin coverageを引いた旧債務target、期間内補充時のcoverage、既存H/Dを借りないFIFO funding、訂正時の旧Cと将来吸収refundの分離を新規7 testsでGreen。domain/engine全40 tests・Clippy・format・文書/境界検査PASS。

coverage計算はCに既に含まれる実績を再控除しない。元の負残量も保持する。coveredはUI入力から受けず、台帳を根拠に渡す必要がある。DBへの永続化・同時精算・全体口座の統合は未完了で、これらの純粋テストをゲート達成と混同しない。この採用は実APIの新たな利用許可ではない。
