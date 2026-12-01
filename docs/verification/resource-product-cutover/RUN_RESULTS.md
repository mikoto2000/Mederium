# Phase C3b 製品G2切替・明示有限復旧

base main1f1ffeb（C3a実装PR41・記録PR42/main回帰/専用worktree cleanup完了後）。専用codex/resource-product-cutover。R29〜31/AC78〜89・94/ADR0020/IMP-031・043。実API・有料LLMなし。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。

## 現在の境界

最初の断面はMemoryのtoken-only review/approvalだけ。Native Memory新予約・有限計数/実HTTP・Unknown限定workflow例外、再評価、単一Driver/製品IPC、登録時一回評価、公開DTO/必要UI、App/Power/読み取り専用InspectorのG2切替は未完了。C4/C5も残す。承認を実行/製品全体の完了へ読み替えない。

## 短いTDD

Memory復旧API未定義のcompile Redを確認し、保存済みresource-summary-v1 jobと現在のNativeモデル/経路/資格metadata・Source、全期間World/元気/Unknown snapshotへ結合する有限承認を追加した。最大生成数1〜128と最大計数1024+生成数、累積R上限=context limit×最大生成数を固定し、sourceはNativeで再検証する。5分の単調期限とactor session/store owner/Signalへ拘束する。

承認は元sources/確定head/既存会計を保持し、次の有限job generationとreceiptだけを作る。既知で全required account精算済みの受信candidateだけを後処理候補として保ち、Unknown candidateを既知として採用しない。同commandは同receiptで新grantなし、別commandで同reviewを再生しても世代/上限を再付与しない。新予約・metadata HTTP・生成・通常活動開始は行わない。旧会計テーブルや料金を参照しない。既存のgeneration receiptの未使用金銭列はNULLのままで、C4の旧撤去対象として区別する。

条件付き保存試験4件: 停止前のreview拒否、承認後もC/H/実行数不変・metadata0・元source hash保持、再起動session/5分期限/予算変更でactivation拒否、stale reviewではjob generation/承認receipt未作成を確認した。別のC1条件付きUnknown Summary+既知別probe fixtureではWorld H549と本人H549を維持し、承認後も通常guardはAccountingReviewRequired、head0、metadata0のまま。これは通信試験ではなく、実full-wire確認は後続の固定TLSで行う。

## 安全・未検証

新しいIPC/HTTP/OSキー利用はまだ追加していない。review DTOは有限量/IDs/接続・model名だけで、SOUL/Memory本文・理由・元気raw/capacityを返さない。grantはNative所有でClone/Debug/Deserialize不可。一般World guardは変更していない。新依存なし。Native計数/新R/一回dispatch・未知保留下の実Memory workflow・最終headの実HTTP検証は後続であり、現時点で復旧機能完成とはしない。

最新のMemory承認4件・Stamina再試行2件（固定TLS1件は通常ignored）・Native全targets Clippy・製品境界/資料218件/空白検査が成功。これは承認断面のみの局所確認で、最新全52 CIや製品切替の完了ではない。
