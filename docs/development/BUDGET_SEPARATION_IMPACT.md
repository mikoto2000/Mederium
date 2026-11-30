# 活動・金銭分離: 影響と実装テストリスト

正本: [依頼](BUDGET_SEPARATION_TASK.md) / [ADR0015](../adr/0015-activity-and-money-separation.md)。R22 / AC48–54 / IMP-028。作業開始main d85dce9。ここは計画であり合格証跡ではない。

|境界|現状|変更・必要な検証|
|---|---|---|
|domain plan|5口座必須、料金必須|明示上限なしの単一活動口座経路。Requests/Tokensと金銭枯渇の元気独立、既存保護不変|
|native contract/binding|Unknown価格を拒否、固定5口座|契約の形式検証と最終方針gateを分離。凍結条件/承認revisionを送信直前に再検証|
|response/evidence|全料金と5口座を要求|上限なしRequestsのusageなし成功、Unknown料金、Tokens保留とguard維持|
|storage/archive|35 migrations、旧金額活動|非破壊migration、Unknown/予約・記憶保全。ZIPは製品未実装のため形式/旧版復元の計画を改訂|
|probe|有限独立回数、短文応答|必要形式とusage/上界から方式判定。結果/適合性と最終gateは別|
|UI|金額活動選択、全体予算必須|2方式、推奨Requests、独立した任意上限/説明/承認、設定不足の具体的導線|
|料金表示|既知金額の実績|取得根拠と既知分/不明件数、過去単価凍結|
|DEV|独立ビルドの記憶検査|予算・料金・試験の必要診断を同ビルドへ。通常観察には内部値を出さない|
|defaults/tutorial|一部計画のみ|2方式と互換性/非reset、費用選択→承認付き試験→方式推奨へ更新。全体先行実装なし|

## Red→Greenの順序

1. 単一活動口座はUnknown料金でもRequestsのみ安全に予約。Tokens上界なし/旧Money活動を拒否。保護5口座の厳格規則は維持。
2. 新Money活動設定を拒否、既存Money口座/保留は読める。方針未設定/移行保護/明示承認/revision失効/guardをfixture検証。
3. native予約・送信意図・精算・late evidence。usage欠落Requests成功と料金Unknown、TokensのUnknown保留、再送禁止。
4. probe方式判定・結果保存/失効・独立回数予算・実出力形式検証。
5. schema35→36と旧データ保全。ZIPは未実装のため形式・旧版変換/復元の計画を改訂。上限再有効化の当期既知/不明利用。
6. UIの選択肢/説明/承認/互換性/初期設定、normal/DEV情報境界。架空データGUIとスクロール回帰。
7. docs/traceability、security review、clean HEADローカルCI、PR/レビュー/通常merge、main回帰、worktree片付け。

## 証跡

個別fixture検証は[実行記録](../verification/budget-separation/RUN_RESULTS.md)、[安全性レビュー](../verification/budget-separation/SECURITY_REVIEW.md)へ記録。最終CI/マージ/回帰/清掃は[PR #20](https://github.com/mikoto2000/Mederium/pull/20)で対象SHA付きの結果を追跡する。
