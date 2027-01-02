# 改善バックログ

2026-11-30後続依頼: IMP-034（応答失敗の診断分類）とIMP-035（モデル容量の初期値）を追加。以下の33件棚卸しの対象・集計は当時の履歴。現在の一覧はIMP-001〜130。新規項目の採用範囲と実装・検証状況は個別詳細を参照。

現在の採否・対応状況の正本は本ファイル。初版登録日2026-11-29、今回棚卸し日2026-11-30。最終調査基点は再取得main `b66f5931fed124c513800340e2f89f2c62056048`。当初基点c368e5c後のIMP-018具体化/P1変更と表修正も反映した。対象はIMP-001〜033の33件。製品実装・推論試験は今回追加しない。

[今回依頼](../development/IMPROVEMENT_BACKLOG_AUDIT_TASK.md)、[棚卸し報告・集計・残作業/依存表](../quality/IMPROVEMENT_BACKLOG_AUDIT_2026-11-30.md)、[棚卸し前原文と全追補（履歴専用）](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)。過去の判断・提案・実装途中記録は履歴に保全し、現在値と混同しない。登録は採用でも実装指示でもない。優先度P0=安全/境界、P1=次期主要、P2=比較評価、P3=将来。候補の優先度は優先案。

## 採否（Decision）

| 値 | 定義 |
|---|---|
| 未決定 | 要望/提案として登録されたが正式な採否は未決定 |
| 試験採用 | 調査・試作・比較実験の実施が承認されたが製品の正式採用は未決定 |
| 採用 | プロダクトとして取り入れることが決定している |
| 保留 | 現時点の判断または採用を見送ることが決定している |
| 不採用 | プロダクトに取り入れないことが決定している |

対象範囲・条件・具体方式の未決は詳細へ記録し、独自の採否値を増やさない。機能自体が未確定なら未決定。試験採用の完了は試験完了だけを意味し、製品採用/製品完成へ自動遷移しない。

## 対応状況（Status）

| 値 | 定義 |
|---|---|
| 未着手 | 対応作業を開始していない |
| 調査中 | 原因・実現性・影響範囲を調査している |
| 設計中 | 仕様・方式を設計している（未確定の候補設計を含む） |
| 設計済み | 対象範囲の設計を完了し、製品実装は未着手。単なる提案の文章化は含まない |
| 実装中 | 製品実装または承認された試作を進めている |
| 一部実装済み | 対象範囲の一部が実装され、残作業がある |
| 実装済み | 対象範囲の実装は完了したが受け入れ検証が残る |
| 検証中 | 実装後の受け入れ検証または比較評価を実施している |
| 完了 | 対象範囲の受け入れ条件を満たし、必要な検証が完了している |
| 対応不要 | 不採用等により追加対応を必要としない |
| 要確認 | 例外。証拠不足の理由と追加確認を詳細に必ず記録する |

採否と対応状況は独立。未決定でも他項目の部分実装がある場合は一部実装済みとする。全体候補の承認を意味しない。採用/未着手、採用/設計済み、採用/実装済み、試験採用/検証中、未決定/設計済み、不採用/対応不要等を制限しない。

「完了」は詳細に示す採用範囲の判定。本棚卸しではWindows Alphaの限定機能とP6の全OS保証を分ける。複数IMPを含むAC39/40等の一部条件が通ってもAC全体・phase全体を合格へ変更しない。実LLM品質評価が要求される項目はFake合格で完了にしない。

## 運用ルール

- 登録・採否・着手許可を区別する。AI提案、好意的評価、モック、コードの存在、PR作成だけで採用へ変更しない。採用決定だけでは実装を始めない。
- 採否と対応状況を別々に更新し、判断元/日付/採用範囲/条件/未決を詳細に残す。試験採用から正式採用へ進むには別判断が必要。
- 実装の判定にはmainのコード・型/関数・UI操作・永続化/移行・試験・PR/commit・検証記録を記録する。probe/Fake/mock、バックエンドだけ、DEV限定、未マージを区別する。
- 一部実装は実装済み範囲/未実装/利用画面/制約/残AC/依存を残す。完了には対象範囲の必要な検証・安全/予算/情報境界・実機・main統合・文書を確認する。PR作成/マージ/実装完成/検証完成を同義にしない。
- 実装/検証PRは関連IMPの現在値と重要な更新履歴を更新する。一覧と詳細の現在値を一致させ、根拠のない状態更新をしない。保留/不採用も理由とともに保持する。
- IDの変更/再採番/再利用は禁止。新項目は未使用IDを採番。GitHub Issuesは実装タスク管理に使い、正本を移さない。関連Issueがなければ捏造しない。
- 文書検査は `python scripts/check_docs.py`、検査器の回帰は `python -m unittest discover -s scripts -p test_backlog_contract.py -v`。ID/一覧詳細/連続表/値/参照/必須根拠欄を検査するが、判断根拠の妥当性はレビューする。


## 2027-01-02 未起票項目の棚卸し

一覧130件と、調査時点のGitHub Issue 138件（open/closed、PRを除く）を照合。詳細・一覧のIssue番号とIssue本文・タイトルのIMP IDから明示的な参照が確認できなかった35件のうち、完了・対応不要21件は新規起票しない。保留3件・未決定1件も判断を変更しない。採用済み未完了10件を重複のない5件の棚卸しタスクへ集約した。既存PRにより実装済みの内容は再実装せず、採否・対応状況は根拠確認前には変更しない。既存の横断評価Issueには重複する作業を追加しない。

- [#402](https://github.com/mikoto2000/Mederium/issues/402): IMP-006 DEV診断。
- [#403](https://github.com/mikoto2000/Mederium/issues/403): IMP-013 意匠・アクセシビリティ。
- [#404](https://github.com/mikoto2000/Mederium/issues/404): IMP-019、IMP-032、IMP-039、IMP-045 観察品質の受入証拠。
- [#405](https://github.com/mikoto2000/Mederium/issues/405): IMP-035、IMP-042、IMP-046 モデル設定・確認の現行仕様。
- [#406](https://github.com/mikoto2000/Mederium/issues/406): IMP-037 Playwright基盤の受入範囲。

## 一覧

| IMP ID | タイトル | 分類 | 発生元 | 優先度 | 採否 | 対応状況 | 対応フェーズ | 要求 | AC |
|---|---|---|---|---|---|---|---|---|---|
| IMP-001 | 一時的な再生速度変更 | UX | ユーザー要望 | P1 | 保留 | 設計中 | 将来 | R19 | AC42 |
| IMP-002 | 現在の待機時間スキップ | UX | AI提案 | P3 | 保留 | 調査中 | 将来 | R19 | AC42 |
| IMP-003 | 内部状態の非公開化 | SPEC | ユーザー決定 | P0 | 採用 | 完了 | 4.5A | R14 | AC39 |
| IMP-004 | 開始後MEMORYの非公開化 | SPEC | ユーザー決定 | P0 | 採用 | 完了 | 4.5A | R14 | AC39 |
| IMP-005 | 開発者向け専用ビルド | FEATURE | ユーザー決定 | P0 | 採用 | 完了 | 4.5A | R15 | AC39 |
| IMP-006 | 開発者デバッグ画面 | FEATURE | ユーザー決定 / [#402](https://github.com/mikoto2000/Mederium/issues/402) / [#421](https://github.com/mikoto2000/Mederium/issues/421) | P1 | 採用 | 一部実装済み | 4.5A/C5（今回範囲） | R15/R32 | AC39/AC44/AC93 |
| IMP-007 | ターン単位ファイル出力 | FEATURE | ユーザー決定 / [#421](https://github.com/mikoto2000/Mederium/issues/421) | P1 | 採用 | 一部実装済み | 4.5A/C5（今回範囲） | R15/R32 | AC39/AC44/AC93 |
| IMP-008 | 初期MEMORY | FEATURE | 追加候補 | P2 | 不採用 | 対応不要 | 4.5C | R20 | AC43 |
| IMP-009 | 自然言語の気分・関心事・意図 | FEATURE | 追加候補 | P2 | 未決定 | 設計中 | 4.5C | R20 | AC43 |
| IMP-010 | 日常会話の記憶圧縮 | QUALITY | 改善候補 | P1 | 未決定 | 一部実装済み | 4.5C | R20 | AC43 |
| IMP-011 | 場の動的状態 | FEATURE | AI将来提案 | P3 | 保留 | 調査中 | 将来 | R01（関連候補） | 未採番（候補） |
| IMP-012 | 外部会話ログ配信 | FEATURE | AI将来提案 | P3 | 保留 | 調査中 | 将来 | R11 | 未採番（候補） |
| IMP-013 | ファンシー・ファンタジーUI | UX | ユーザー決定 / [#403](https://github.com/mikoto2000/Mederium/issues/403)・[#418](https://github.com/mikoto2000/Mederium/issues/418) | P1 | 採用 | 一部実装済み | 5 | R16 | AC39/AC46 |
| IMP-014 | 小円形封筒テーマボタン | UX | ユーザー決定 | P1 | 採用 | 完了 | 5 | R16 | AC39 |
| IMP-015 | 箱庭管理入口 | UX | 好意的評価案 | P1 | 採用 | 完了 | 5 | R16/R21 | AC46 |
| IMP-016 | 新しい住人を迎えるUI | UX | 好意的評価案 | P1 | 保留 | 一部実装済み | 4.5B/5 | R17 | AC40 |
| IMP-017 | 初期設定体験 | UX | 好意的評価案・2026-12-17ユーザー体験評価・登録依頼 | P1 | 保留 | 検証中 | Alpha設定改善・準備入口の見直し・箱庭一覧からの登録 | R08/R16/R17/R46/R48/NFR02 | AC46/AC111/AC112/AC137/AC148 |
| IMP-018 | キャラクターアイコンの任意設定 | FEATURE/UX | AI将来提案・2026-11-30ユーザー要望 | P1 | 未決定 | 設計中 | 未定 | R16 | 未採番（候補） |
| IMP-019 | WORLDの背景・一般常識契約 | SPEC | AI提案・役割明確化依頼 / [#404](https://github.com/mikoto2000/Mederium/issues/404)・[照合記録](../verification/issue-404/RUN_RESULTS.md#imp-019) / [#420](https://github.com/mikoto2000/Mederium/issues/420)・[入力案内の検証](../verification/issue-420/RUN_RESULTS.md) | P1 | 採用 | 一部実装済み | 4.5C | R01 | AC43 |
| IMP-020 | app default LLM | FEATURE | ユーザー要望 | P1 | 採用 | 検証中 | 登録体験 #279 | R17 | AC40 |
| IMP-021 | 新住人default活動予算 | FEATURE | ユーザー提案 | P1 | 未決定 | 設計中 | 4.5B | R18 | AC40 |
| IMP-022 | default利用による作成簡素化 | UX | AI提案 | P1 | 採用 | 検証中 | 登録体験 #279 | R17 | AC40 |
| IMP-023 | 実推論接続能力確認 | FEATURE | 合意方向 | P0 | 採用 | 完了 | 4.5B | R17/R22 | AC41/AC50/AC53 |
| IMP-024 | 活動予算方式判定と理由 | UX | 合意方向 | P0 | 採用 | 完了 | 4.5B | R17/R22 | AC41/AC50/AC53 |
| IMP-025 | モデル網羅Capability保守回避 | SPEC | 設計方向 | P1 | 採用 | 完了 | 4.5B | R17/R22 | AC41/AC50/AC53 |
| IMP-026 | LLM変更時の予算互換性 | FEATURE | AI提案・安全条件 | P0 | 採用 | 完了 | C1/C3/C4/C5（安全範囲） | R17/R29〜31 | AC79〜84 |
| IMP-027 | 通常版を「遊べる箱庭」に整える | UX/SPEC | ユーザー体験評価 | P1（案） | 採用 | 完了 | P4後改善 | R06/R08/R14/R15/R16/R21/NFR02 | AC45〜47/AC26 |
| IMP-028 | 活動予算と任意の金銭保護の分離 | SPEC/UX | 2026-11-30ユーザー依頼 | P1 | 採用 | 完了 | P4後改善 | R05/R08/R10/R15/R17/R18/R22 | AC48–54 |
| IMP-029 | 情景描写・環境イベントの投入 | FEATURE | 2026-11-30ユーザーAlpha体験評価 | P1（案） | 採用 | 検証中 | #278 | AOD-R04 | AOD-C15 |
| IMP-030 | 沈黙の頻発・話題の固定化と会話内容の反復 | QUALITY | 2026-11-30〜12-01ユーザーAlpha体験評価 | P1（案） | 保留 | 調査中 | 未定 | 未採番（候補） | 未採番（候補） |
| IMP-031 | 元気による発話意思判断の参加抽選見直し | SPEC/QUALITY | 2026-11-30ユーザー提案 | P1 | 採用 | 完了 | C0/C3/C4/C5（IMP-043と統合） | R31 | AC88〜89 |
| IMP-032 | 住人の現在の行動の公開表示 | FEATURE/UX | 2026-11-30ユーザー提案 / [#404](https://github.com/mikoto2000/Mederium/issues/404)・[照合記録](../verification/issue-404/RUN_RESULTS.md#imp-032) | P1 | 採用 | 検証中 | 4.5/C2・C3 | R27/R30 | AC59〜63/AC87 |
| IMP-033 | コンパクト観察モード | FEATURE/UX | AI提案・2026-11-30ユーザー登録依頼 | P2（案） | 未決定 | 検証中 | Windows通常版 #280 | 未採番（候補） | 未採番（候補） |
| IMP-034 | 応答失敗の診断分類を保存 | QUALITY | 2026-11-30ユーザー実装依頼 | P1 | 採用 | 検証中 | P4後改善/C4b-5 | R05/R06/R08/R09/R15 | AC09/AC17/AC22/AC44（限定） |
| IMP-035 | モデル容量の初期値を512k/256kへ変更 | UX | 2026-11-30ユーザー実装依頼 / [#405](https://github.com/mikoto2000/Mederium/issues/405)・[現行照合](../verification/issue-405/RUN_RESULTS.md) | P1 | 採用 | 検証中 | P4後改善 | R08/R16/NFR02 | AC46（初期値） |
| IMP-036 | 記憶整理の努力目標と原因案内・モデル情報の説明 | SPEC/UX | 2026-11-30ユーザー依頼 | P1 | 採用 | 完了 | P4後改善 | R23/R06/R08/R15/NFR02 | AC55 |
| IMP-037 | Playwrightによる画面・E2Eテスト | QUALITY | 2026-11-30ユーザー依頼 / [#406](https://github.com/mikoto2000/Mederium/issues/406) | P1 | 採用 | 検証中 | 4.5/5検証基盤 | R08/R15/NFR02 | AC46/AC55（対象導線） |
| IMP-038 | テーマの即時チャット表示 | UX | 2026-12-01ユーザー依頼 | P1 | 採用 | 完了 | P4後改善 | R24/R03/R16 | AC56 |
| IMP-039 | 日常の会話を促す発話判断 | SPEC | 2026-12-01ユーザー依頼 / [#404](https://github.com/mikoto2000/Mederium/issues/404)・[照合記録](../verification/issue-404/RUN_RESULTS.md#imp-039) | P1 | 採用 | 検証中 | P4後改善 | R25/R02/R06 | AC57/AC113（後継） |
| IMP-040 | 手元画像による住人アイコン | UX | 2026-12-01ユーザー依頼 | P1 | 採用 | 完了 | P4後改善 | R26/R16 | AC58 |
| IMP-041 | 処理時間プロファイルログ | FEATURE/PERFORMANCE | 2026-12-01ユーザー依頼 / [#173](https://github.com/mikoto2000/Mederium/issues/173) | P1 | 採用 | 完了 | 4.5A / #173追補 | R15（関連） | AC70〜72 |
| IMP-042 | モデル確認の自動時刻・期限撤去・項目別再確認と修正案内 | SPEC/UX | 2026-12-01ユーザー実装修正依頼 / [#405](https://github.com/mikoto2000/Mederium/issues/405)・[現行照合](../verification/issue-405/RUN_RESULTS.md) | P1 | 採用 | 検証中 | P4後改善 | R28/R08/R16/R17/R22 | AC64〜66 |
| IMP-043 | 元気の自律回復と世界単位トークン予算への再設計 | SPEC/FEATURE/UX | 2026-12-01ユーザー合意 | P1 | 採用 | 検証中 | C0〜C5 | R29〜32 | AC77〜94 |
| IMP-044 | WORLD.md・SOUL.mdの登録確定後の不変化 | SPEC | 2026-12-01ユーザー合意 | P1 | 採用 | 完了 | Phase B | R01 | AC73〜76 |
| IMP-045 | 発話本文への話者名の混入防止 | QUALITY/UX | 2026-12-01ユーザー不具合報告 / [#404](https://github.com/mikoto2000/Mederium/issues/404)・[照合記録](../verification/issue-404/RUN_RESULTS.md#imp-045) | P1 | 採用 | 検証中 | P4後改善 | R03/R10/R11 | AC67 |
| IMP-046 | 接続確認成功後の活動方式の誤判定修正 | QUALITY/UX | 2026-12-01ユーザー不具合報告 / [#405](https://github.com/mikoto2000/Mederium/issues/405)・[現行照合](../verification/issue-405/RUN_RESULTS.md) | P1 | 採用 | 検証中 | P4後改善 | R08/R17/R22 | AC68 |
| IMP-047 | 連続する正常沈黙の観察表示集約 | UX | 2026-12-01ユーザー実装依頼 | P1 | 採用 | 完了 | P4後改善 | R11/R16 | AC69 |
| IMP-048 | 通常版OpenAI互換API対応と世界トークン予算の事後計上・モデル別除外 | SPEC/FEATURE/QUALITY | 2026-12-03ユーザー不具合報告・仕様変更合意 | P1 | 採用 | 完了 | 4.5（優先着手） | R33 | AC95〜100 |
| IMP-049 | WORLD.md・SOUL.mdの誤記訂正と不変性制約の簡素化 | SPEC/UX/FEATURE | ユーザー要望・Alpha体験評価 A-6 | P1 | 採用 | 完了 | 4.5 | R34 | AC101〜104 |
| IMP-050 | 初回準備と住人の設定案内 | UX/QUALITY | Alpha体験評価 A-1〜A-5 | P1 | 採用 | 完了 | 4.5 | R01/R16/R17 | AC39/AC46 |
| IMP-051 | 期間設定と会話間隔の入力案内 | UX/QUALITY | Alpha体験評価 A-7/A-8 | P2 | 採用 | 完了 | 4.5 | R01/R33 | AC95〜100（関連） |
| IMP-052 | 観察の停止・再開と最新位置への復帰 | UX/QUALITY | Alpha体験評価 B-1〜B-4 | P1 | 採用 | 完了 | 4.5 | R16 | AC39/AC46 |
| IMP-053 | 画面の操作案内とエラー復旧 | UX/QUALITY | Alpha体験評価 B-5〜B-11 | P1 | 採用 | 完了 | 4.5 | R16/R18/R24 | AC39/AC46/AC56 |
| IMP-054 | 持続力評価の設定案内と登録モデルの削除 | UX/FEATURE | 2026-12-05利用者報告 | P1 | 採用 | 完了 | 4.5 | R16/R28/R33 | AC46/AC66/AC95 |
| IMP-055 | LANなどの互換Responsesで持続力評価と会話 | SPEC/FEATURE | 2026-12-05利用者実装依頼 | P1 | 採用 | 完了 | 4.5 | R33 | AC95 |
| IMP-056 | 通常観察画面の会話ログ表示領域の拡大 | UX | 2026-12-05ユーザー体験評価 | P1（案） | 採用 | 完了 | 4.5 | R16 | AC109 |
| IMP-057 | 次ターン開始までの残り時間の控えめな表示 | UX | 2026-12-05ユーザー体験評価 | P1（案） | 採用 | 完了 | 4.5 | R16 | AC110 |
| IMP-058 | クリップボードからの住人アイコン設定 | UX | 2026-12-05ユーザー要望 | P2（案） | 未決定 | 検証中 | P4後改善 | R26（関連） | AC58（関連） |
| IMP-059 | 世界・場・人物の設定本文の文字数上限撤廃 | SPEC/UX | 2026-12-05ユーザー要望 | P1（案） | 採用 | 完了 | P4後 | R42 | AC123 |
| IMP-060 | 箱庭管理画面の分割とフラットな5タブ構成 | UX | 2026-12-05ユーザー体験評価・採用決定 | P1（案） | 採用 | 完了 | 4.5 | R16 | AC46/AC90 |
| IMP-061 | ローカル互換接続の復旧と持続力評価の再試行 | QUALITY/FEATURE | 2026-12-05利用者の復旧不能報告・実装依頼 | P1 | 採用 | 完了 | 4.5 | R16/R33 | AC46/AC95 |
| IMP-062 | 発話本文ベースの元気消費とバランス調整 | SPEC/QUALITY | 2026-12-05ユーザー体験評価・採用決定 | P1（案） | 採用 | 完了 | 4.5 | R35 | AC105〜108 |
| IMP-063 | 行動による元気消費・回復の再検討 | SPEC/QUALITY | 2026-12-05ユーザー体験評価・保留決定 | P2（案） | 保留 | 調査中 | 未定 | 未採番（候補） | 未採番（候補） |
| IMP-064 | ユーザーのお手入れの適用タイミング明確化と即時反映 | SPEC/UX | 2026-12-05ユーザー合意 | P1（案） | 採用 | 完了 | 4.5 | R30 | AC86 |
| IMP-065 | 独立した会話履歴画面の廃止 | SPEC/UX | 2026-12-06ユーザー決定 | P1（案） | 採用 | 完了 | P4後改善 | R16 | AC109 |
| IMP-066 | 観察の準備からモデルの応答を確認 | UX | 2026-12-09ユーザー依頼 | P1（案） | 採用 | 完了 | P4後改善 | R16/R17/R33 | AC111/AC112 |
| IMP-067 | 会話と行動の共通プロンプトと体験評価 ver.2 | SPEC/QUALITY | 2026-12-09ユーザー依頼 | P0/P1 | 採用 | 検証中 | P4後改善 | R25/R27 | AC57/AC87/AC113 |
| IMP-068 | 利用実績と復旧の分離・明細のページング | UX | 2026-12-10ユーザー体験評価・採用決定 | P1（案） | 採用 | 完了 | P4後改善 | R36 | AC114 |
| IMP-069 | 接続先ごとの生成リクエスト全体タイムアウト | QUALITY/UX | 2026-12-10ユーザー依頼 | P1（案） | 採用 | 完了 | P4後改善 | R38 | AC116 |
| IMP-070 | 発話判断の検証エラーの詳細を実行履歴に保存 | QUALITY | 2026-12-10ユーザー依頼 | P1（案） | 採用 | 完了 | P4後改善 | R37 | AC115 |
| IMP-071 | 発話判断の限定補正 | QUALITY | 2026-12-10ユーザー採用・実装依頼 | P1（案） | 採用 | 完了 | P4後改善 | R39 | AC117 |
| IMP-072 | 発話判断の出力上限到達に対する限定補正 | QUALITY | 2026-12-10ユーザー採用・実装依頼 | P1（案） | 採用 | 完了 | P4後改善 | R40 | AC118 |
| IMP-073 | 記憶整理プロンプトの簡素化と生成量の評価 | QUALITY | 2026-12-11ユーザー採用・実装依頼 | P1（案） | 採用 | 検証中 | P4後改善 | R23 | AC55 |
| IMP-074 | 行動描写の定型化 | QUALITY | 2026-12-11体験評価 ver.2（AI提案・利用者登録判断） | P1（案） | 保留 | 調査中 | 未定 | 未採番（候補） | 未採番（候補） |
| IMP-075 | 場と住人の経過時間の認識 | QUALITY | 2026-12-11体験評価 ver.2（AI提案・利用者登録判断） | P2（案） | 保留 | 調査中 | 未定 | 未採番（候補） | 未採番（候補） |
| IMP-076 | 自由入力と記憶整理のセキュリティ境界の回帰確認 | QUALITY/SECURITY | AI暫定セキュリティレビュー・2026-12-12利用者登録依頼 | P0（案） | 未決定 | 未着手 | Phase 3e 開発中の確認・main 統合後の専用レビュー | R06/R14/R17/R23/R27/R33/R39/R40（既存契約） | AC39/AC55/AC59〜63/AC95〜100/AC117/AC118（関連） |
| IMP-077 | macOS・Linux の OS キーストア対応 | FEATURE/SECURITY | 2026-12-12ユーザー要望・[#130](https://github.com/mikoto2000/Mederium/issues/130) | 未定 | 未決定 | 一部実装済み | 未定 | R09 | AC09（関連） |
| IMP-078 | SOULの記述量と長期記憶力の評価を切り分ける | QUALITY | 2026-12-12利用者登録依頼・Phase 3e-3b | 未定 | 未決定 | 未着手 | 未定 | R23（関連） | AC55（関連） |
| IMP-079 | DEV feature 有効時の通信テスト整合・受信待ちの有限化 | QUALITY | 2026-12-12利用者登録依頼・Phase 3a最終回帰・[#139](https://github.com/mikoto2000/Mederium/issues/139) | P2（案） | 採用 | 完了 | Phase 3a 後続（Phase 3bの開始条件外） | 未採番 | 未採番 |
| IMP-080 | 世界の削除と新しい世界の作成 | FEATURE/UX | 2026-12-17ユーザー要望・AI提案・登録依頼 | P1（案） | 採用 | 完了 | Alpha世界管理 | R41 | AC119〜122 |
| IMP-081 | 接続先ごとの設定範囲を明示 | UX | 2026-12-17ユーザー要望 | 未設定 | 採用 | 完了 | Alpha設定改善 | R08/NFR02 | AC46 |
| IMP-082 | 接続設定の失敗原因と対処の案内 | UX | 2026-12-17ユーザー要望 | 未設定 | 採用 | 完了 | Alpha設定改善 | R08/NFR02 | AC46 |
| IMP-083 | 定義名とテキストファイル表記の統一 | UX/SPEC | 2026-12-09ユーザー要望 | 未設定 | 採用 | 完了 | Alpha定義管理 | R01/R34/R10 | AC73～76/AC102 |
| IMP-084 | 観察タブと他タブの共通ヘッダーの高さの統一 | UX | 2026-12-17ユーザー体験評価・登録依頼 | P2（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-085 | 記憶特性評価後の評価待ち表示・操作の不整合 | BUG/UX | 2026-12-17ユーザー不具合報告・登録依頼 | P1（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-086 | 観察画面の中断・停止操作統合とレイアウトのちらつき防止 | UX | 2026-12-17ユーザー体験評価・案C採用・登録依頼 / [#308](https://github.com/mikoto2000/Mederium/issues/308) | P1（案） | 採用 | 検証中 | P4後改善 | R16 | AC109 |
| IMP-087 | 元気の減少速度の緩和（実効容量約2倍の調整案） | SPEC/QUALITY | 2026-12-17ユーザー体験評価・登録依頼 | P1（案） | 採用 | 完了 | P4後改善 | R35 | AC105〜108 |
| IMP-088 | トークン消費量の用途別分析とコスト要因の特定 | QUALITY/UX | 2026-12-18ユーザー体験評価・登録依頼 | P1（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-089 | プロンプトキャッシュの最適化と入力コスト削減 | QUALITY | 2026-12-18ユーザー登録依頼・AI提案 | P1（案） | 未決定 | 検証中 | IMP-088分析後（案） | 未採番（候補） | 未採番（候補） |
| IMP-090 | 「お手入れを受け付けました。」などの操作成功通知が消えない | BUG/UX | 2026-12-18ユーザー不具合報告・登録依頼 | P2（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-091 | 観察停止原因と再開に必要な操作の明示 | BUG/UX | 2026-12-18ユーザー体験評価・登録依頼 | P1（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-092 | 推論強度チェックボックスと項目名の対応を明確化 | BUG/UX | 2026-12-19ユーザー体験評価・登録依頼 | P2（案） | 採用 | 完了 | P4後改善 | 未採番（候補） | 未採番（候補） |
| IMP-093 | 対応確認に基づく新規モデルのResponsesと非推論の初期選択 | UX/SPEC | 2026-12-19利用者依頼 / [#178](https://github.com/mikoto2000/Mederium/issues/178)・[#210](https://github.com/mikoto2000/Mederium/issues/210) | P2 | 採用 | 検証中 | P4後改善 | R08/R16/R33 | AC46/AC95（関連） |
| IMP-094 | ユーザー操作によらない観察停止のOSネイティブ通知 | UX/FEATURE | 2026-12-19利用者要望 / [#193](https://github.com/mikoto2000/Mederium/issues/193) | P1 | 採用 | 完了 | P4後改善 | R43 | AC124〜127 |
| IMP-095 | 現在の場と住人の描写の空間的整合性 | SPEC/QUALITY | 2026-12-20利用者依頼 | P1 | 採用 | 検証中 | P4後改善 | R25/R27 | AC57/AC113 |
| IMP-096 | タスクトレイ常駐と観察状態の確認 | UX/FEATURE | 2026-12-23利用者要望・方針合意 / [#220](https://github.com/mikoto2000/Mederium/issues/220) | P2（案） | 採用 | 検証中 | P4後改善 | R45 | AC132〜136 |
| IMP-097 | 観察仲間による留守中の出来事の報告 | UX/FEATURE | 2026-12-24利用者提案・登録依頼 / [#227](https://github.com/mikoto2000/Mederium/issues/227) | P3（案） | 採用 | 検証中 | V1 | R49 | AC149〜157 |
| IMP-098 | 利用量画面の累積トークン消費量の折れ線グラフ | UX | 2026-12-24利用者要望・方針合意 / [#242](https://github.com/mikoto2000/Mederium/issues/242) | P2（案） | 採用 | 検証中 | P4後改善 | R47 | AC141〜145 |
| IMP-099 | 通常観察中に失敗した生成のリトライ | QUALITY/FEATURE | 2026-12-24利用者採用・実装依頼 / [#216](https://github.com/mikoto2000/Mederium/issues/216)、2026-12-25拡張 / [#257](https://github.com/mikoto2000/Mederium/issues/257) | P1（案） | 採用 | 検証中 | P4後改善 | R44、R39・R40（関連） | AC128〜131 |
| IMP-100 | タスクトレイ格納確認の今後表示しない設定 | UX | 2026-12-28利用者体験評価・登録依頼 / [#290](https://github.com/mikoto2000/Mederium/issues/290) | P2（案） | 採用 | 検証中 | V1向けUX改善 | R45 | AC132・AC134〜136 |
| IMP-101 | アプリアイコンとタスクトレイアイコンの視認性改善 | UX | 2026-12-28利用者体験評価・登録依頼 / [#284](https://github.com/mikoto2000/Mederium/issues/284) | P2（案） | 採用 | 一部実装済み | V1 | R45/R43 | AC132/AC133/AC134/AC135/AC136/AC124/AC125/AC126/AC127 |
| IMP-102 | 観察ログのしおり | FEATURE/UX | 2026-12-28利用者要望・並行実装依頼 / [#276](https://github.com/mikoto2000/Mederium/issues/276) | 未設定 | 不採用 | 検証中 | P4後改善 #341 | R11/R14/R16/R41/R46（関連） | AC39/AC69/AC109/AC120/AC137（関連）、#276 AC1〜4（履歴）、#341 AC1〜6 |
| IMP-103 | ワールドセットの選択書き出しと初期長期記憶 | FEATURE/UX | 2026-12-31利用者決定 / [#301](https://github.com/mikoto2000/Mederium/issues/301) | 未設定 | 採用 | 検証中 | P4後改善 #301 | R48 | AC146〜148、#301 AC1〜7 |
| IMP-104 | 通常観察の世界・場ツリーと在席者 | FEATURE/UX | 2026-12-31利用者の進行依頼 / [#318](https://github.com/mikoto2000/Mederium/issues/318) | 未設定 | 採用 | 検証中 | P4後改善 #318 | R14/R16/R26/R46 | AC39/AC58/AC137（関連）、#318 AC1〜5 |
| IMP-105 | 予算期間の利用量調整・未確定明細 | UX/FEATURE | 2026-12-31利用者の実装依頼・合意 / [#327](https://github.com/mikoto2000/Mederium/issues/327) | 未設定 | 不採用 | 検証中 | V1向けUX改善 #327 | R50 | AC158〜164 |
| IMP-106 | 利用量の記録・可視化と予算管理の整理 | UX/FEATURE | 2026-12-31 V1方針 / [#340](https://github.com/mikoto2000/Mederium/issues/340) / [#424](https://github.com/mikoto2000/Mederium/issues/424) | P2 | 採用 | 一部実装済み | V1向けUX改善 #340・文書整合 #424 | R29/R33/R36/R47/R49/R50（関連） | 340-D1〜D6・#424 の受入条件 |
| IMP-107 | 箱庭の初期設定画面の左余白 | BUG/UX | 2027-01-01利用者体験評価・登録依頼 / [#349](https://github.com/mikoto2000/Mederium/issues/349) | P2（案） | 未決定 | 検証中 | Windows通常版 #349 | R08/R16/NFR02（関連） | AC46（準備導線の回帰）/ #349 AC1〜4 |
| IMP-108 | ワールドセット書き出しのチェックボックス配置の修正と全画面への横展開 | BUG/UX | 2027-01-01利用者体験評価・修正方針指定 / [#350](https://github.com/mikoto2000/Mederium/issues/350) | P2（案） | 採用 | 検証中 | #350 | R48 | AC148 |
| IMP-109 | ワールドセットの独立選択入出力・現在配置の非移送・本人記憶の引継ぎ拡張 | 仕様変更/UX | 2027-01-01利用者方針指定・2027-01-02確定 / [#351](https://github.com/mikoto2000/Mederium/issues/351) | P1（案） | 採用 | 検証中 | V1 改善 #351 | R48 | AC146〜148、#351 AC1〜12 |
| IMP-110 | 世界未所属の住人を許容し世界・場の所属と住人管理を分離 | 仕様変更/UX | 2027-01-01利用者方針指定 / [#352](https://github.com/mikoto2000/Mederium/issues/352) | P1（案） | 採用 | 検証中 | #352 | R41/R46/R48（関連） | AC119〜122/AC137〜140 |
| IMP-111 | 箱庭の世界・場の個別削除と住人保全 | FEATURE/UX | 2027-01-01利用者要望 / [#353](https://github.com/mikoto2000/Mederium/issues/353) | P1（案） | 採用 | 検証中 | V1 #353 | R41/R46 | AC119〜122/AC137〜140、#353 AC1〜6 |
| IMP-112 | 箱庭ツリーの閲覧・設定対象と観察対象の分離 | UX/仕様変更 | 2027-01-01利用者方針指定 / [#354](https://github.com/mikoto2000/Mederium/issues/354) | P1（案） | 採用 | 検証中 | V1 #354 | R01/R34/R46 | AC75/AC101〜104/AC137〜138 |
| IMP-113 | 世界・場ツリーの開閉状態の維持 | BUG/UX | 2027-01-01利用者体験評価 / [#355](https://github.com/mikoto2000/Mederium/issues/355) | P2（案） | 採用 | 検証中 | P4後改善 #355 | R46（関連） | AC137（関連）、#355 AC1〜3 |
| IMP-114 | 住人単体の削除機能 | FEATURE/UX | 2027-01-01利用者依頼 / [#356](https://github.com/mikoto2000/Mederium/issues/356) | P1（案） | 採用 | 検証中 | V1 #356 | R41/R46 | [356-1〜5](../quality/ACCEPTANCE_CRITERIA.md#issue-356) |
| IMP-115 | 住人単体入出力をワールドセットに統合して廃止 | 仕様変更/UX | 2027-01-01利用者方針指定 / [#357](https://github.com/mikoto2000/Mederium/issues/357) | P1（案） | 採用 | 検証中 | V1 改善 #357 | R46・R48 | AC146〜148、#357 AC1〜5 |
| IMP-116 | 住人一覧の見出し・登録・削除ボタンとカードレイアウトの整理 | UX | 2027-01-02利用者体験評価・修正方針指定 / [#371](https://github.com/mikoto2000/Mederium/issues/371) | P2（案） | 採用 | 一部実装済み | V1 #371 | R46（関連） | [371-1〜7](../quality/ACCEPTANCE_CRITERIA.md#issue-371) |
| IMP-117 | 初期設定ウィザードから接続先を編集できるようにする | BUG/UX | 2027-01-02利用者体験評価・修正方針指定 / [#372](https://github.com/mikoto2000/Mederium/issues/372) | P1（案） | 採用 | 検証中 | Windows通常版 #372 | R08（関連） | AC46（関連） |
| IMP-118 | 全画面のエラー・警告・通知の表示設計を見直し統一する | BUG/UX | 2027-01-02利用者体験評価・改善方針採用 / [#373](https://github.com/mikoto2000/Mederium/issues/373) | P1（案） | 採用 | 一部実装済み | V1向けUX改善 #373 | R16/R43（関連） | AC46/AC109/AC124〜127（関連）、373-1〜8 |
| IMP-119 | 送信先承認の平文送信セレクトボックスを廃止し認証方式に応じた確認にする | UX | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#374](https://github.com/mikoto2000/Mederium/issues/374) | P2（案） | 採用 | 検証中 | P4後改善 #374 | R08/R09（関連） | AC16/AC46（関連） |
| IMP-120 | 初期設定ウィザードの処理待ち・画面切り替え時にローディングを表示する | UX | 2027-01-02利用者体験評価・改善要望 / [#375](https://github.com/mikoto2000/Mederium/issues/375) | P2（案） | 採用 | 一部実装済み | 初期設定UX #375 | R08/R16（関連） | AC46（関連） |
| IMP-121 | 接続先・モデルの確認処理から世界依存を解消し、不要な世界依存を横断調査する | BUG/UX/仕様変更 | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#376](https://github.com/mikoto2000/Mederium/issues/376) | P1（案） | 採用 | 実装済み | P4後改善 #376 | R08/R09/R16/R29/R36/R33/R46（関連） | AC46/AC92/AC95/AC111/AC112/AC137/AC162（関連） |
| IMP-122 | ワールドセット取り込み画面の用語統一と取り込み結果の表示・操作整理 | UX | 2027-01-02利用者体験評価・改善方針採用 / [#377](https://github.com/mikoto2000/Mederium/issues/377) | P2（案） | 採用 | 検証中 | V1 改善 #377 | R48（関連） | AC146〜148（関連） |
| IMP-123 | 初期設定ウィザードへの再進入・途中再開導線を常設する | BUG/UX | 2027-01-02利用者体験評価・改善方針採用 / [#378](https://github.com/mikoto2000/Mederium/issues/378) | P1（案） | 採用 | 一部実装済み | P4後改善 #378 | R08/R16/R46（関連） | AC46（関連） |
| IMP-124 | 共通ヘッダーの簡素化と各画面の表示対象・観察対象の分離 | UX/仕様変更 | 2027-01-02利用者体験評価・改善方針採用 / [#379](https://github.com/mikoto2000/Mederium/issues/379) | P2（案） | 採用 | 検証中 | 共通ナビ・閲覧対象 #379 | R01/R16/R34/R46（関連） | AC75/AC101〜104/AC137〜138（関連） |
| IMP-125 | 世界・場ツリーの共通化と住人の所属・配置・参加操作の統合 | UX/仕様変更 | 2027-01-02利用者体験評価・AI改善提案への利用者採用指示 / [#380](https://github.com/mikoto2000/Mederium/issues/380) | P2（案） | 採用 | 一部実装済み | #380 一括変更・参加統合（PR） | R16/R41/R46（関連） | AC137〜140（関連） |
| IMP-126 | 住人のモデル未指定時にアプリの既定モデルを動的継承する | UX/仕様変更 | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#381](https://github.com/mikoto2000/Mederium/issues/381) | P1（案） | 採用 | 一部実装済み | #381 動的継承（実行時解決・影響表示） | R17/R46/R48（関連） | AC40/AC137〜140/AC146〜148（関連） |
| IMP-127 | 観察開始時に配置済み住人の持続力・記憶特性を自動評価する | UX/仕様変更 | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#382](https://github.com/mikoto2000/Mederium/issues/382) | P2（案） | 採用 | 一部実装済み | #382 評価状況表示と開始連動の限定自動評価（PR #409、専用ブランチ） | R17/R46（関連） | AC40/AC137〜140（関連） |
| IMP-128 | 観察仲間のチャット・観察日誌・送信確認画面を簡素化する | UX | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#387](https://github.com/mikoto2000/Mederium/issues/387) | P2（案） | 採用 | 未着手 | 未定 | R16/R49（関連） | AC149〜157（関連） |
| IMP-129 | 観察仲間のチャット・経過報告が失敗する原因を特定し修正する | BUG/UX | 2027-01-02利用者不具合報告・修正依頼 / [#388](https://github.com/mikoto2000/Mederium/issues/388) | P1（案） | 採用 | 一部実装済み | 未定 | R49（関連） | AC149〜157（関連） |
| IMP-130 | 観察画面の会話ログを高密度表示にし、既定にする | UX | 2027-01-02利用者体験評価・AI改善提案への採用指示 / [#389](https://github.com/mikoto2000/Mederium/issues/389) | P1（案） | 採用 | 未着手 | 未定 | R16（関連） | AC109（関連） |


## 個別詳細の読み方

全項目の根拠を以下に示す。2026-11-30の棚卸し時点ではGitHub Issuesは0件。後続の関連Issueは個別詳細を参照。PRの記載は設計/関連実装の区別を本文で示し、一覧のフェーズは当初予定（実績は詳細）である。AC未採番の候補は正式な受け入れ仕様へ追加していない。

<a id="imp-001"></a>

## IMP-001 一時的な再生速度変更

- 分類: UX
- 発生元: ユーザー要望
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 保留
- 対応状況: 設計中
- 対応フェーズ: 将来の再検討（当初4.5D。既存の候補設計を保全し、追加設計・実装は行わない）
- 関連要求: R19
- 関連受け入れ条件: AC42
- 関連する改善項目: [IMP-002](#imp-002)、[IMP-007](#imp-007)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: 通常版はなし。実験ハーネス側の別要求は [#146](https://github.com/mikoto2000/Mederium/issues/146)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

基本間隔の編集を繰り返さず観察速度を変えたい。

### 改善案

一時倍率を別状態とし、再起動1倍、排他と予算を優先する候補。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.2/27はユーザー要望と倍率の具体案を区別している。当初は機能の正式採用を示す後続判断がなく、Q48を残していた。

2026-12-19: 利用者判断で通常版への採用を保留する。Mederiumのテラリウムモチーフでは、住人が利用者とは独立して活動し、待ちながら断続的に観察する体験を重視する。世界設定の「会話の間隔」は既存の恒常的な設定として維持し、一時的な早送り・スロー再生・最大速度の操作を観察UIには追加しない。既存の優先度案と候補設計は履歴として維持するが、保留解除までは着手しない。

H1実利用の解散ループ（709ターンまでの観測）では、長時間の待機が研究の負担になった。研究用途のターン間待機の省略・指定正常ターン数までの連続実行・自動評価は通常版のUXとは分離し、実験ハーネスの追跡Issue #146へ引き継ぐ。元気回復は正常ターンの確定に連動するため仮想時間の新設を前提にしない。既存の実時間会計・通信タイムアウト・排他等の契約を維持し、加速条件の等価性は別途検証する。

### 現在の実装状況

通常画面は基本間隔の保存と待機残秒のみ。一時倍率のドメイン状態・IPC・UIはない。

### 実装・検証の根拠

[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)、[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx) `WorldEditor`、[`crates/mederium-domain/src/turn.rs`](../../crates/mederium-domain/src/turn.rs)。倍率の受け入れテストなし。

### 残作業・未検証事項

通常版の保留を解除する場合に限り、機能採否、倍率集合、待機再計算とAC42を再検討する。研究用の加速運転はこの項目の採用・完了条件に含めない。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-19: テラリウムとしての観察体験を優先し、利用者判断で通常版の一時速度変更を保留。実験ハーネスの加速・自動評価要求とは分離。

<a id="imp-002"></a>

## IMP-002 現在の待機時間スキップ

- 分類: UX
- 発生元: AI提案
- 登録日: 2026-11-29
- 優先度: P3
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 将来（当初予定。前倒し実績は下記）
- 関連要求: R19
- 関連受け入れ条件: AC42
- 関連する改善項目: [IMP-001](#imp-001)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

一回だけ次の会話を早く待ちたい。

### 改善案

待機だけを省略し、推論中断やguard迂回は行わない案。

### 採否・判断根拠

旧台帳の保留を維持。[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §27.3はAI提案で採用済みと扱わないよう明記。

### 現在の実装状況

wait skip command・通常UIなし。モック案は製品機能ではない。

### 実装・検証の根拠

[`crates/mederium-domain/src/turn.rs`](../../crates/mederium-domain/src/turn.rs) の制御と [`ui/src/application.ts`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/application.ts) `ControlAction`、SimulationPanelにskipなし。

### 残作業・未検証事項

再検討する場合は独立採否とAC42に対応する安全設計が必要。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「保留」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-19: 待機時間のスキップは保留維持を提案。再検討時にIMP-001との優先関係と予算・停止・ターン排他を先に確定する。

<a id="imp-003"></a>

## IMP-003 内部状態の非公開化

- 分類: SPEC
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5A（当初予定。前倒し実績は下記）
- 関連要求: R14
- 関連受け入れ条件: AC39
- 関連する改善項目: [IMP-004](#imp-004)、[IMP-005](#imp-005)、[IMP-027](#imp-027)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#7](https://github.com/mikoto2000/Mederium/pull/7)、[#12](https://github.com/mikoto2000/Mederium/pull/12)、[#13](https://github.com/mikoto2000/Mederium/pull/13)

### 背景・問題

内面の直接表示が観察による推察を奪う。

### 改善案

通常observer/management DTOをallowlist化する。本人の自然な自己開示は許容。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/9と[ADR0013](../adr/0013-observer-and-developer-builds.md)の確定方針。後続[通常UIの採用判断](../ui/PLAYER_UI_REVIEW.md)で元気のみ公開例外へ変更した。

### 現在の実装状況

Windows Alphaの通常観察・管理・IPCから気分/意図/判断/抽選/記憶本文を非投影。元気は予算由来値だけ表示。

### 実装・検証の根拠

[`crates/mederium-desktop/src/driver.rs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver.rs) `AgentView / snapshot_with_policy`、[`crates/mederium-desktop/src/application.rs`](../../crates/mederium-desktop/src/application.rs) `Snapshot / snapshot`、[`ui/tests/player-ui.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/player-ui.test.mjs)、[`ui/tests/memory.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/memory.test.mjs)。[P3検証](../verification/phase-3/RUN_RESULTS.md)、[P4検証](../verification/phase-4/RUN_RESULTS.md)、PR13のWindows GUI/IPC・マージ後回帰。

### 残作業・未検証事項

この採用範囲の残作業なし。AC39全体のtrace・他OS保証はIMP-007/P6の別範囲。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-004"></a>

## IMP-004 開始後MEMORYの非公開化

- 分類: SPEC
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5A（当初予定。前倒し実績は下記）
- 関連要求: R14
- 関連受け入れ条件: AC39
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-005](#imp-005)、[IMP-006](#imp-006)、[IMP-027](#imp-027)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#12](https://github.com/mikoto2000/Mederium/pull/12)、[#13](https://github.com/mikoto2000/Mederium/pull/13)

### 背景・問題

管理画面が開始後MEMORY閲覧の裏口になる。

### 改善案

通常UI/IPCへ本文を返さず、異常時だけ本文なしの復旧案内を出す。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/9、[ADR0013](../adr/0013-observer-and-developer-builds.md)。正常時運用カード撤去は[通常UIの採用判断](../ui/PLAYER_UI_REVIEW.md)による後続判断。

### 現在の実装状況

通常版にMEMORY閲覧・編集入口なし。復旧は元記憶保全と有限の追加費用/活動利用の確認。記憶本文は独立DEV限定。

### 実装・検証の根拠

[`crates/mederium-desktop/src/memory/player.rs`](../../crates/mederium-desktop/src/memory/player.rs)、[`ui/src/MemoryPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/MemoryPanel.tsx)、[`ui/tests/memory.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/memory.test.mjs)、[`crates/mederium-desktop/tests/memory_storage.rs`](https://github.com/mikoto2000/Mederium/blob/5cfebca0185bddf407442d8e62cc10fff849cdf6/crates/mederium-desktop/tests/memory_storage.rs)。[P4検証](../verification/phase-4/RUN_RESULTS.md)と通常/DEV IPC、GUI、PR13の非投影回帰。

### 残作業・未検証事項

この採用範囲の残作業なし。将来のZIP本文保存は通常UI公開を意味しない。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-005"></a>

## IMP-005 開発者向け専用ビルド

- 分類: FEATURE
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5A（当初予定。前倒し実績は下記）
- 関連要求: R15
- 関連受け入れ条件: AC39
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-004](#imp-004)、[IMP-006](#imp-006)、[IMP-007](#imp-007)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#12](https://github.com/mikoto2000/Mederium/pull/12)

### 背景・問題

通常版に診断機能が混入するのを防ぎたい。

### 改善案

compile時の独立ビルド、UI/IPC/ACL/保存先分離。実行時の隠し解除なし。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/20、[ADR0013](../adr/0013-observer-and-developer-builds.md)の「Phase 4で採用した最小方式」が具体分離方式の採用根拠。

### 現在の実装状況

memory-dev専用feature/binary/frontend/identifier/store/credential namespaceとread-only collectorあり。app-shellとの同時選択は拒否。通常版にDEV解除経路なし。

### 実装・検証の根拠

[`crates/mederium-desktop/Cargo.toml`](../../crates/mederium-desktop/Cargo.toml)、[`crates/mederium-desktop/src/lib.rs`](../../crates/mederium-desktop/src/lib.rs)、[`crates/mederium-desktop/src/memory_dev_application.rs`](../../crates/mederium-desktop/src/memory_dev_application.rs)、[`scripts/check_memory_builds.py`](../../scripts/check_memory_builds.py)。[P4検証](../verification/phase-4/RUN_RESULTS.md)にDebug/Release・通常/DEVの4構成と実IPC、別DB GUIの検証。

### 残作業・未検証事項

Windows最小専用ビルドの残作業なし。全DEV機能/traceはIMP-006/007、macOS/LinuxはP6で未検証。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-006"></a>

## IMP-006 開発者デバッグ画面

- 分類: FEATURE
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 4.5A/C5（今回範囲）
- 関連要求: R15/R32
- 関連受け入れ条件: AC39/AC44/AC93
- 関連する改善項目: [IMP-005](#imp-005)、[IMP-007](#imp-007)、[IMP-010](#imp-010)、[IMP-030](#imp-030)、[IMP-043](#imp-043)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)、[ADR0020](../adr/0020-energy-and-world-token-cap.md)
- 関連Issue: [#402](https://github.com/mikoto2000/Mederium/issues/402)（現行実績・残作業の棚卸し）、[#421](https://github.com/mikoto2000/Mederium/issues/421)（既存記録の関連表示）
- 関連PR: [#12](https://github.com/mikoto2000/Mederium/pull/12)、[#20](https://github.com/mikoto2000/Mederium/pull/20)、[#27](https://github.com/mikoto2000/Mederium/pull/27)（設計のみ）、[#58](https://github.com/mikoto2000/Mederium/pull/58)（C5統合・全ローカルCI/main回帰/cleanup済み）、[#407](https://github.com/mikoto2000/Mederium/pull/407)（未起票項目の棚卸し）

### 背景・問題

品質・抽選・会計を読み取り専用で調査したい。

### 改善案

DEV でターン・住人・LLM 利用量・記憶・イベント等を読み取り専用で調べる。追加推論・乱数消費なしを条件とする。旧7画面のうち現行の Inspector・限定 JSONL・読取 CLI で確認できる項目と、既存の公開済み非機密診断に限った表示候補を [#402 の棚卸し](../verification/issue-402/INVENTORY.md) に記載する。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/21がデバッグ画面を確定。全タブの配置・差分表示等は提案。最小記憶検査の採用は[ADR0013](../adr/0013-observer-and-developer-builds.md)。

### 現在の実装状況

独立の読み取り専用 Memory Inspector で住人と記憶整理を参照できる。PR #58 で統合した別 identifier／DB／lock／cache／資格情報 namespace の診断実行版は、現行の Application/Driver を用い、資源・判断・抽選・独立した精算状態・回復・お手入れを型付き有限 JSONL に記録する。読取 CLI は既存ファイルの保持状態と利用量等を集計する。通常版からの内部診断の除外、専用の分析画面の有無、旧画面ごとの対応は [現行の入口と旧7画面](../verification/issue-402/INVENTORY.md) を参照。

#421 の未統合候補では、既存の静的 JSONL を読む CLI に実行明細と run・ターン・用途による絞り込みを追加した。4.5A/C5 の既存読取側の改善で、候補の合成検証を完了した。[#421 の読取表示](../verification/issue-421/INVENTORY.md#読取表示の候補)

### 実装・検証の根拠

[C5の全65CI/main回帰/cleanup](../verification/resource-diagnostics/CI_RESULTS.json)と[実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)。CI a8bbd28、文書のみ最終e532563、通常merge60af83e。main Rust444/ignored21・UI44・文書238・退役33・台帳12・ambient4成功、93成果物hashを保全し専用worktree/branchを通常削除。独立第三者レビュー未実施、自己レビュー。

[#402 の受入条件と検証](../verification/issue-402/INVENTORY.md) で、公開基点 `658d35246a0af69ed045d92592d14fa920d154aa` の R15/R32・AC39/44/93 をコードと照合。#12 の Windows 架空 DB での最小 Inspector、#20 の当時の活動・金銭診断、#27 の設計、#58 の限定記録とローカル検証を根拠として記録した。

#421 では固定合成記録2本における全判断443件・全発話52件を同じ run 内のターンに結び付け、発話の確定結果と照合した。[#421 の証拠と判定](../verification/issue-421/INVENTORY.md)

### 残作業・未検証事項

C5 の限定実装には既存の完了証拠がある。全 DEV 画面・観測対象と AC44 の対象 OS 別判定、基点での通常版と診断版の同一入力比較、配布 GUI・実 LLM 品質は未確認。#421 では固定合成記録に接続確認や再生成の診断リンクが見当たらず、実際の診断欠損は未確認。読取明細の修正候補の独立再レビュー、CI、main 統合と統合後回帰が残る。出力形式と記録範囲は [IMP-007](#imp-007) で追跡する。[#421 の判定](../verification/issue-421/INVENTORY.md)

旧世界・観察仲間の予算専用画面は #340 の廃止方針で不要。#360 が静的に確認した旧休眠分岐は現在の基点にも残る。旧上限だけで実際に休眠するかは未確認で、[#340 の既存未決事項](OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作) で追跡する。

### 更新履歴

2027-01-03: #421 の独立レビュー指摘を受け、ターン番号の欠落・不正・不一致を明細で不明とし、利用量の矛盾表示を集計と一致させた。固定合成記録と架空入力で再検証し、採用／一部実装済みを維持。[修正と再検証](../verification/issue-421/INVENTORY.md#独立レビュー指摘への対応)

2027-01-02: #421 で固定合成記録2本と公開仕様を照合し、実行とターンの読取明細・絞り込みを候補で実装して合成検証した。独立レビュー・main 統合前。採否「採用」・対応状況「一部実装済み」を維持。[#421 の証拠](../verification/issue-421/INVENTORY.md)

2027-01-02: #408 統合後の公開 main `7c88620871fee5e4ccda024cc345bfdf425c9f27` で独立レビュー指摘を反映。世界非所属の接続確認に関する診断の静的所見と、旧休眠分岐の残存・実動作未確認を追記した。採否「採用」・対応状況「一部実装済み」を維持。

2027-01-02: [#402 の棚卸し](../verification/issue-402/INVENTORY.md) を追記。#407 統合後の公開 main を基点に、現行実績・旧7画面・仕様変更で不要になった予算項目・未検証事項と表示候補を照合した。採否「採用」・対応状況「一部実装済み」を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#402](https://github.com/mikoto2000/Mederium/issues/402) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-12-02 C5統合完了: 採否は採用を維持、対応状況は一部実装済み。PR58通常merge60af83e・全65CI/main回帰/cleanupを確認して現在値を更新。統合前の現在欄/根拠/残作業は[履歴](IMPROVEMENT_BACKLOG_HISTORY_C5.md#premerge-imp-006)へ保全し、全DEV完成/実LLM品質と区別した。

2026-12-02 C5: 採用範囲を維持し、対応状況を一部実装済みとして限定実装/局所検証・最終CI前・未統合を区別した。変更前の現在欄/根拠/残作業/採用理由は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_C5.md#imp-006)へ保全。全DEV/実LLM品質を完了にしない。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01 AOD関連調査: 現行はmemory-inspectorの一部実装のまま。参加/除外/重み/既存draw/用途別成否・usage/料金/将来行動の前後・採否の不足を整理。観測有無のLLM/RNG/結果不変と通常版非混入が必要。 [設計/観測表](../design/AMBIENT_OBSERVATION_DESIGN.md)と[後続計画](../development/AMBIENT_OBSERVATION_PLAN.md)を参照。既存の採否/対応状況は維持。今回を追加製品実装の許可へ転用しない。

2026-12-01後続合意: IMP-043の新規診断項目はIMP-007のファイル出力を優先する。新しい専用分析画面は今回作らない。既存Memory Inspectorを削除する指示ではなく、既存の実装実績・採否を維持する。

2026-12-01 C0影響追補: 既存read-only Inspectorを保持。C5で資源/判断/会計JSONLと別diagnostic-dev実行buildを追加する設計。新分析画面/全DEV機能は今回対象外。採用/一部実装済みを維持、R32/AC93/ADR0020を関連追加し、新実装は未実施。 [影響分類](../development/ENERGY_WORLD_TOKENS_IMPACT.md)。

<a id="imp-007"></a>

## IMP-007 ターン単位ファイル出力

- 分類: FEATURE
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 4.5A/C5（今回範囲）
- 関連要求: R15/R32
- 関連受け入れ条件: AC39/AC44/AC93
- 関連する改善項目: [IMP-005](#imp-005)、[IMP-006](#imp-006)、[IMP-030](#imp-030)、[IMP-041](#imp-041)、[IMP-043](#imp-043)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)、[ADR0020](../adr/0020-energy-and-world-token-cap.md)
- 関連Issue: [#421](https://github.com/mikoto2000/Mederium/issues/421)（固定記録の完全性・記録範囲の照合）
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#20](https://github.com/mikoto2000/Mederium/pull/20)、[#27](https://github.com/mikoto2000/Mederium/pull/27)（設計のみ）、[#58](https://github.com/mikoto2000/Mederium/pull/58)（C5統合・全CI/main回帰/cleanup済み）

### 背景・問題

長時間の観察結果の理由を後から分析したい。

### 改善案

DEV限定ターン単位ファイル出力。JSONL、commit/draft・欠番・末尾不完全・rotation等は形式案。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §22.1がファイル出力自体の確定要求。JSONLは§22.2の第一候補であり、形式まで採用した意味ではない。

### 現在の実装状況

PR58通常merge60af83eでdiagnostic-dev限定の逐次JSONL writerとローカル分析を統合済み。queue256/record16KiB/file8MiB×4、try_send/単一worker sequence/欠損/rotation/開始終了/静的警告を持つ。検証済みの新しい持続力理由、元気/疲労/行動種別、判断省略/意思/欲求/実抽選、用途/住人別usage/Unknown/独立口座receipt、回復/care、休眠/再開理由を記録する。全65CI・main回帰・cleanupを完了。全文MEMORY復元や全trace候補/全DEV機能へ範囲を広げず、採用/一部実装済みとする。

#421 の未統合候補では過大行の断片を別の行として採らず、不正・矛盾した利用量を集計から除外する。4.5A/C5 の既存ファイル読取側を対象とする。[#421 の読取表示](../verification/issue-421/INVENTORY.md#読取表示の候補)

### 実装・検証の根拠

[C5の全65CI/main回帰/cleanup](../verification/resource-diagnostics/CI_RESULTS.json)と[実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)。CI a8bbd28、文書のみ最終e532563、通常merge60af83e。main Rust444/ignored21・UI44・文書238・退役33・台帳12・ambient4成功、93成果物hashを保全し専用worktree/branchを通常削除。独立第三者レビュー未実施、自己レビュー。

#421 で既存の固定合成ファイル2本を公開 SHA-256 と照合した。保持範囲の欠番・重複・途中切れ・申告欠損は観測せず、正常終了行を確認した。保持の完全性と用途ごとの記録範囲は別に判定した。[#421 の証拠と判定](../verification/issue-421/INVENTORY.md)

### 残作業・未検証事項

C5 の有限ファイル出力の既存検証は完了済み。#421 の固定記録では世界非所属の接続確認や補正・再生成の診断出力の有無を確定できない。読取改善の修正候補の独立再レビュー、CI、main 統合と統合後回帰が残る。全文 MEMORY 復元・全 trace 候補・全 DEV 画面・全 OS は元の残範囲。実 LLM 品質は有限 Alpha の別検証。[#421 の判定](../verification/issue-421/INVENTORY.md)

### 更新履歴

2027-01-03: #421 の独立レビュー指摘を受け、ターン番号に不備がある run を不完全とし、同一利用量版の用途・住人 ID に矛盾がある実行を明細と集計で同じ判定に揃えた。修正後の読取検証に合格し、採用／一部実装済みを維持。[修正と再検証](../verification/issue-421/INVENTORY.md#独立レビュー指摘への対応)

2027-01-02: #421 で固定合成記録2本の保持状態・利用量・記録範囲を照合し、読取改善候補を合成検証した。独立レビュー・main 統合前。採否「採用」・対応状況「一部実装済み」を維持。[#421 の証拠](../verification/issue-421/INVENTORY.md)

2026-12-02 C5統合完了: 採否は採用を維持、対応状況は一部実装済み。PR58通常merge60af83e・全65CI/main回帰/cleanupを確認して現在値を更新。統合前の現在欄/根拠/残作業は[履歴](IMPROVEMENT_BACKLOG_HISTORY_C5.md#premerge-imp-007)へ保全し、全DEV完成/実LLM品質と区別した。

2026-12-02 C5: 採用範囲を維持し、対応状況を実装中として限定実装/局所検証・最終CI前・未統合を区別した。変更前の現在欄/根拠/残作業/採用理由は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_C5.md#imp-007)へ保全。全DEV/実LLM品質を完了にしない。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01 AOD関連調査: JSONL/容量/rotation/Gapの具体方式は引き続き提案、製品writer未実装。業務commit後のbounded複写、秘密型の除外、記録欠損を成功扱いしない完全性の設計を追補。 [設計/観測表](../design/AMBIENT_OBSERVATION_DESIGN.md)と[後続計画](../development/AMBIENT_OBSERVATION_PLAN.md)を参照。既存の採否/対応状況は維持。今回を追加製品実装の許可へ転用しない。

2026-12-01追補: IMP-041の処理時間計測を優先着手する。診断ログと共通の安全な出力基盤を利用できる場合は再利用するが、IMP-007全体の完成を前提とせず、プロファイルログの導入だけでIMP-007を完了扱いにしない。

2026-12-01後続合意: IMP-043の持続力評価・元気増減・行動種別・定性的疲労・判断省略・発言権抽選・世界予算・休眠再開の診断をDEV限定JSONLファイルへ逐次出力する方針を採用。run/turn/agent/execution等で関連付け、ローカルでrotation、欠損/失敗を明示、秘密を除外する。専用分析画面は不要。通常版の利用量CSVおよびIMP-041のオプトイン性能計測とは公開境界・用途を分離する。実装状況は設計中のまま。

2026-12-01 C0影響追補: C0でC5指定のJSONL範囲・有限writer/欠損/秘密隔離を設計。全文MEMORY復元/全trace候補の残作業と分け、採用/設計中を維持。R32/AC93/ADR0020。writer実装/合格は後続で記録する。 [影響分類](../development/ENERGY_WORLD_TOKENS_IMPACT.md)。

<a id="imp-008"></a>

## IMP-008 初期MEMORY

- 分類: FEATURE
- 発生元: 追加候補
- 登録日: 2026-11-29
- 優先度: P2
- 採否: 不採用
- 対応状況: 対応不要
- 対応フェーズ: 4.5C（当初予定。前倒し実績は下記）
- 関連要求: R20
- 関連受け入れ条件: AC43
- 関連する改善項目: [IMP-004](#imp-004)、[IMP-009](#imp-009)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

人格だけでは過去の主観的体験を持てない。

### 改善案

任意初期summary seed、初回活動lock永続化、再参加・復元で解除しない候補。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.4/24と[ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)は追加候補。Q46未決。後続P4はseed採用を含まない。

2026-12-28: 初期MEMORYの任意入力はMederiumの製品方針と合わないため利用者判断で不採用。記憶は箱庭での体験から積み重ねる。IDと過去の設計記録は履歴として維持し、実装候補から除外する。既存の記憶付き移住・複製・持込は別機能であり変更しない。

### 現在の実装状況

初期MEMORY入力・seed保存・開始lockは製品にない。P4の生成済みsummaryは利用者seedとは別。

### 実装・検証の根拠

[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `AgentDto`、[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx) `AgentEditor`、[`crates/mederium-desktop/src/memory/snapshot.rs`](../../crates/mederium-desktop/src/memory/snapshot.rs) `memory_head`、migration0030〜35を確認。

### 残作業・未検証事項

追加実装・受入検証は不要。R20/AC43の他の採用済み範囲は変更しない。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-009"></a>

## IMP-009 自然言語の気分・関心事・意図

- 分類: FEATURE
- 発生元: 追加候補
- 登録日: 2026-11-29
- 優先度: P2
- 採否: 未決定
- 対応状況: 設計中
- 対応フェーズ: 4.5C（当初予定。前倒し実績は下記）
- 関連要求: R20
- 関連受け入れ条件: AC43
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-008](#imp-008)、[IMP-032](#imp-032)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#89](https://github.com/mikoto2000/Mederium/issues/89)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

継続する気分・関心・意図が会話へ与える効果を比較したい。

### 改善案

単一STATE textと3fieldの比較。既存判断呼出し利用、数値感情なし。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.4/25は候補、提示JSONも採用済みスキーマではない。Q46未決。

### 現在の実装状況

Decisionはwants/desire/reasonのみ。自然言語STATEの永続化/更新CASなし。DEVの旧判断理由表示は継続STATEではない。

### 実装・検証の根拠

[`crates/mederium-engine/src/turn.rs`](../../crates/mederium-engine/src/turn.rs) `Decision / AgentContext`、[`crates/mederium-desktop/src/purpose_contract.rs`](../../crates/mederium-desktop/src/purpose_contract.rs) `DecisionBody`、[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `AgentDto`。unknown fields拒否を維持。

### 残作業・未検証事項

機能採否、形式・更新境界・無更新/沈黙/非当選/異常時契約を決定し、AC43比較。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-11: [体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md)で個人的な欲求や関心の状態管理は対象外・未評価。既存の案の採否と進捗は維持し、動的状態管理の追加はターン500まで着手しない。

<a id="imp-010"></a>

## IMP-010 日常会話の記憶圧縮

- 分類: QUALITY
- 発生元: 改善候補
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 未決定
- 対応状況: 一部実装済み
- 対応フェーズ: 4.5C（当初予定。前倒し実績は下記）
- 関連要求: R20
- 関連受け入れ条件: AC43
- 関連する改善項目: [IMP-006](#imp-006)、[IMP-007](#imp-007)、[IMP-030](#imp-030)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#89](https://github.com/mikoto2000/Mederium/issues/89)、[#90](https://github.com/mikoto2000/Mederium/issues/90)
- 関連PR: [#12](https://github.com/mikoto2000/Mederium/pull/12)

### 背景・問題

雑談・好み・小さな約束が重大事件より記憶から落ちやすい懸念。

### 改善案

日常の主観・継続性を比較評価し圧縮品質を改善する候補。有限圧縮/原記憶保護は維持。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.4/26は品質改善候補。P4の記憶圧縮基盤実装承認は、この品質方針や実LLM評価の採用ではない。

### 現在の実装状況

100ターン/20%、Unicode分割・段階統合・head CAS・本人経験・復旧の基盤は製品実装済み。日常会話に特化した比較改善と人間評価は未実施。

### 実装・検証の根拠

[`crates/mederium-domain/src/memory.rs`](../../crates/mederium-domain/src/memory.rs)、[`crates/mederium-desktop/src/memory/runner.rs`](../../crates/mederium-desktop/src/memory/runner.rs)、[`crates/mederium-desktop/tests/memory_storage.rs`](https://github.com/mikoto2000/Mederium/blob/5cfebca0185bddf407442d8e62cc10fff849cdf6/crates/mederium-desktop/tests/memory_storage.rs)、[`crates/mederium-desktop/src/driver/memory_scenario.rs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/memory_scenario.rs)。[P4検証](../verification/phase-4/RUN_RESULTS.md)のFake100ターン/25保存試験。[品質評価手順](../verification/phase-4/LIMITATIONS.md)。

### 残作業・未検証事項

品質改善の採否、baselineと日常評価軸、比較用条件を決定。Fakeの機能成功を生成品質へ流用しない。実LLM試験には別の許可・予算が必要。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-11: [体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md)で、三人でオレンジジュースを飲む短期の意図は実現。料理教室など長期の約束の再登場・実現は未確認。AIのP2案として日常の約束・行動意図の自然な再利用を追記。利用者は台帳登録と継続観察を決定し、個別対策の着手を保留した。ターン500で現行の記憶管理による自然な再利用を確認する。専用の約束・タスク・イベント管理は導入せず、すべての約束の履行は要求しない。

<a id="imp-011"></a>

## IMP-011 場の動的状態

- 分類: FEATURE
- 発生元: AI将来提案
- 登録日: 2026-11-29
- 優先度: P3
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 将来（当初予定。前倒し実績は下記）
- 関連要求: R01（関連候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-029](#imp-029)、[IMP-032](#imp-032)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#278](https://github.com/mikoto2000/Mederium/issues/278)、[情景の表示改善 #317](https://github.com/mikoto2000/Mederium/issues/317)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

恒久PLACEと一時的な場の状態を区別したい。

### 改善案

更新主体・費用未決。GMや環境エンジンを追加しない将来案。

### 採否・判断根拠

旧台帳の保留と[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §28.1の将来範囲を維持。IMP-029の一回性イベント登録は動的状態の採用ではない。

### 現在の実装状況

PLACE Markdownは編集できるが、動的環境state・更新処理なし。

### 実装・検証の根拠

[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `PlaceDto`、[`crates/mederium-engine/src/turn.rs`](../../crates/mederium-engine/src/turn.rs) `TurnSnapshot`を確認。

### 残作業・未検証事項

再検討時に採否・持続・更新主体・費用を判断。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「保留」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-19: 動的な場は保留維持を提案。IMP-029で環境イベントの価値を先に評価し、更新主体と持続期間を決める。

- 2026-12-28: IMP-029と利用者向け機能を統合。ただし#278の採用範囲はワンショット情景投入のみ。持続期間設定や永続的な場の状態管理は今回対象外。従来の持続状態案は保留する。

- 2026-12-31: ワンショット情景の [#317 表示改善](../verification/scene-introduction/RUN_RESULTS.md#issue-317) を IMP-029 の検証記録に追加。動的な場の採否は保留を継続。

<a id="imp-012"></a>

## IMP-012 外部会話ログ配信

- 分類: FEATURE
- 発生元: AI将来提案
- 登録日: 2026-11-29
- 優先度: P3
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 将来（当初予定。前倒し実績は下記）
- 関連要求: R11
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: なし
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

アプリ外でも公開会話を観察したい。

### 改善案

外部サービス配信は将来候補。認証/同意/外部基盤の追加はしない。

### 採否・判断根拠

旧台帳の保留と[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §28.2を維持。MVPの外部常駐serverなしという原則を変更しない。

### 現在の実装状況

アプリ内公開履歴はあるが外部ログ配信adapter/UI/認証なし。

### 実装・検証の根拠

[`crates/mederium-desktop/src/turns.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs) `simulation_timeline`と[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)のローカル表示を確認。

### 残作業・未検証事項

再検討する場合は送信対象・同意・認証・秘密除外・運用範囲を独立判断。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「保留」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-19: 外部会話ログ配信は保留維持を提案。送信範囲、宛先、同意と取り消し、認証が決まるまで外部転送は実装しない。

<a id="imp-013"></a>

## IMP-013 ファンシー・ファンタジーUI

- 分類: UX
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 5（当初予定。前倒し実績は下記）
- 関連要求: R16
- 関連受け入れ条件: AC39/AC46
- 関連する改善項目: [IMP-014](#imp-014)、[IMP-015](#imp-015)、[IMP-016](#imp-016)、[IMP-017](#imp-017)、[IMP-027](#imp-027)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#403](https://github.com/mikoto2000/Mederium/issues/403)（現行実績・残作業の棚卸し）、[#418](https://github.com/mikoto2000/Mederium/issues/418)（共通操作のコントラスト・フォーカス）、[#422](https://github.com/mikoto2000/Mederium/issues/422)（統合後の画面回帰）
- 関連PR: [#7](https://github.com/mikoto2000/Mederium/pull/7)、[#13](https://github.com/mikoto2000/Mederium/pull/13)、[#19](https://github.com/mikoto2000/Mederium/pull/19)、[#20](https://github.com/mikoto2000/Mederium/pull/20)、[#407](https://github.com/mikoto2000/Mederium/pull/407)（#403 起票時の台帳整理）

### 背景・問題

管理ツール風の外観から、魔法の箱庭を覗く体験へ変えたい。

### 改善案

温かなファンシー・ファンタジー調。世界設定のジャンルは自由。詳細tokensは候補。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/10、[ADR0013](../adr/0013-observer-and-developer-builds.md)。方向性採用と全画面細部の採用を区別する。

### 現在の実装状況

P3／PR #13 までに、会話主体の通常観察、カード、小円形封筒、暗幕付き中央ダイアログ、紙色の配色を限定反映。公開 main `658d35246a0af69ed045d92592d14fa920d154aa` では共通ナビ、箱庭のツリー・詳細、共通住人カード、設定、準備と取り込み、観察仲間、利用量と復旧まで画面別に照合した。管理・確認画面にも紙色の面やカードが使われる。全47画面の実装、トークンの統一、アクセシビリティの全条件には残作業がある。 [#403 画面棚卸し](../verification/issue-403/INVENTORY.md)

### 実装・検証の根拠

[`ui/src/style.css`](../../ui/src/style.css)、[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx)、[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)。[P3検証](../verification/phase-3/RUN_RESULTS.md)、[RUN_RESULTS](../verification/playable-ui/RUN_RESULTS.md)、[`scripts/test_observation_scroll.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/scripts/test_observation_scroll.mjs)、[`scripts/test_budget_separation.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/scripts/test_budget_separation.mjs)に限定画面のGUI/3サイズ回帰。

[#403 検証記録](../verification/issue-403/RUN_RESULTS.md) に固定版の [ResourceApp](../../ui/src/ResourceApp.tsx)・[ResourceObserver](../../ui/src/ResourceObserver.tsx)・共通CSSの静的照合、Chrome／Edgeの既存合成と過去のWindows実画面を記録。#391 の既存Chrome対照は実効500×499pxで会話欄174.0625px（35%基準174.65pxに未達）、500×555pxで230.0625px（合格）。現在の基点では再測定していない。共通主ボタン・選択中ナビのホバー文字は固定CSSの静的計算で1.26:1。

#418 のローカル候補で共通ボタンと入力枠の配色、選択中の下線、キーボードフォーカスの輪郭を調整した。公開 main `2ba92a5` との Edge 静的比較で、主ボタンと選択中ナビのホバー文字は 1.26:1 から 8.94:1 に改善。観察、箱庭、設定、観察仲間、取り込みの架空表示で代表的な境界、選択印、警告文とフォーカスを確認した。独立レビュー後、利用不可のナビと画像貼り付け欄に破線を加え、Edge の強制配色でも外側のフォーカス輪郭と併せて識別できることを確認。 [#418 検証記録](../verification/issue-418/RUN_RESULTS.md)

### 残作業・未検証事項

P5対象画面の範囲、短い観察領域の配分、画面固有の配色と最小トークンの適用に残作業がある。高密度表示の既定化・切替・上部カード折りたたみは [#389／IMP-130](#imp-130) の担当。#418 は公開 main への統合・CI・統合後検証が未実施。現行製品 WebView2 の同寸法と拡大、OSの明暗・強制配色・表示倍率、製品全体のキーボード操作とスクリーンリーダーは未確認。全体表示の回帰は [#422](https://github.com/mikoto2000/Mederium/issues/422) で追跡する。 [修正候補と受入方法](../verification/issue-403/INVENTORY.md#3-最小トークンと修正候補)

### 更新履歴

2027-01-03（#418 再レビュー用）: PR #428・#429 統合済みの main `2ba92a5` を基点とし、利用不可の枠の線種を補った。強制配色の比較と #389 の固定候補の短い画面での測定を追記。 [再検証記録](../verification/issue-418/RUN_RESULTS.md#独立レビューの再検証)

2027-01-02: [#418](https://github.com/mikoto2000/Mederium/issues/418) の共通CSS候補と[前後比較](../verification/issue-418/RUN_RESULTS.md)を追記。ローカルの静的・合成表示の検証を記録し、採用／一部実装済みとフェーズ5（当初予定）を維持。

2027-01-02: [#403 の文書棚卸し](../verification/issue-403/INVENTORY.md) を固定 main `658d352` で実施。通常版の適用範囲、狭幅の既存実測、静的コントラスト、実機等の未確認、別課題候補を追記。採用／一部実装済みとフェーズ5（当初予定）を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#403](https://github.com/mikoto2000/Mederium/issues/403) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-014"></a>

## IMP-014 小円形封筒テーマボタン

- 分類: UX
- 発生元: ユーザー決定
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 5（当初予定。前倒し実績は下記）
- 関連要求: R16
- 関連受け入れ条件: AC39
- 関連する改善項目: [IMP-013](#imp-013)、[IMP-029](#imp-029)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#7](https://github.com/mikoto2000/Mederium/pull/7)、[#13](https://github.com/mikoto2000/Mederium/pull/13)

### 背景・問題

常設入力が観察者の会話参加に見える。

### 改善案

小円形封筒から「話題の種」の中央モーダルを開く。受付と公開を分ける。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.1/12、[ADR0013](../adr/0013-observer-and-developer-builds.md)、Q54と最新UI原本の明示優先による中央モーダル採用。旧非モーダル案は履歴。

### 現在の実装状況

44px円形封筒・accessible name・入力/取消・Tab循環/Escape・起点focus復帰。受け付けたテーマは次実ターンで公開され、入力だけでは推論しない。

### 実装・検証の根拠

[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)、[`ui/src/style.css`](../../ui/src/style.css)、[`ui/tests/simulation.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/simulation.test.mjs)、[`crates/mederium-desktop/tests/turn_storage.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/tests/turn_storage.rs)。[P3検証](../verification/phase-3/RUN_RESULTS.md)と[実画面](../verification/phase-3/LATEST_UI_CHECK.md)、PR13後続回帰。

### 残作業・未検証事項

この採用範囲の残作業なし。情景投入は別の未決IMP-029。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-015"></a>

## IMP-015 箱庭管理入口

- 分類: UX
- 発生元: 好意的評価案
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 5（当初予定。前倒し実績は下記）
- 関連要求: R16/R21
- 関連受け入れ条件: AC46
- 関連する改善項目: [IMP-016](#imp-016)、[IMP-017](#imp-017)、[IMP-022](#imp-022)、[IMP-027](#imp-027)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#13](https://github.com/mikoto2000/Mederium/pull/13)

### 背景・問題

世界・場所・住人の編集入口が散在する。

### 改善案

箱庭管理の統合入口とカード、登録と参加/開始の分離。

### 採否・判断根拠

初版[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.3では好意的評価案。後続[通常UIの採用判断](../ui/PLAYER_UI_REVIEW.md)とIMP-027で管理入口の採用を明記し、限定範囲を採用へ更新。

### 現在の実装状況

通常「箱庭の管理」に世界/場所/住人、個別編集dialog、場へ招く/退出、接続と予算の入口あり。入口機能の受入完了。

### 実装・検証の根拠

[`ui/src/ManagementHub.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ManagementHub.tsx) `ManagementHub`、[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx)、[`ui/tests/player-ui.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/player-ui.test.mjs)。[GUI/ローカルCI/回帰](../verification/playable-ui/RUN_RESULTS.md)、PR13のmain統合確認。

### 残作業・未検証事項

管理入口の採用範囲の残作業なし。ファイル/新規作成全体やdefaultsはIMP-016/022/P5。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-016"></a>

## IMP-016 新しい住人を迎えるUI

- 分類: UX
- 発生元: 好意的評価案
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 保留
- 対応状況: 一部実装済み
- 対応フェーズ: 4.5B/5（当初予定。前倒し実績は下記）
- 関連要求: R17
- 関連受け入れ条件: AC40
- 関連する改善項目: [IMP-015](#imp-015)、[IMP-020](#imp-020)、[IMP-021](#imp-021)、[IMP-022](#imp-022)、[IMP-027](#imp-027)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#13](https://github.com/mikoto2000/Mederium/pull/13)

### 背景・問題

レコード登録より、住人を迎える創作に集中したい。

### 改善案

新規・サンプル・ファイルを共通検証/保存へ集約する候補。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.3/16の好意的評価だけでは全フローを採用としない。[通常UIの採用判断](../ui/PLAYER_UI_REVIEW.md)による基本編集dialogは採用されたが、親候補全体の判断は未決。

### 現在の実装状況

「新しい住人を迎える」dialogで名前/SOUL/個別モデルの登録・編集、管理から参加操作が可能。全体sample読込はあるが、住人別sample選択・ファイル読込・defaults利用はない。

### 実装・検証の根拠

[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx) `AgentEditor`、[`ui/src/ManagementHub.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ManagementHub.tsx)、[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `load_samples / AgentDto`、[`ui/tests/player-ui.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/player-ui.test.mjs)。PR13のWindows登録/編集GUI。

### 残作業・未検証事項

全候補の採否と導線を決定。住人別sample/file、採用したdefaultsとの連携とAC40の検証。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-19: 利用者は、住人の登録から観察開始までの準備状況をまとめる提案を保留。既存の住人登録と、承認済みの個別状態表示は維持する。

<a id="imp-017"></a>

## IMP-017 初期設定体験

- 分類: UX
- 発生元: 好意的評価案・2026-12-17ユーザー体験評価・登録依頼
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 保留
- 対応状況: 検証中
- 対応フェーズ: Alpha設定改善・準備入口の見直し・箱庭一覧からの登録（#163、#209、#211、#306、#307、#312。旧計画は4.5B/5）
- 関連要求: R08/R16/R17/R46/R48/NFR02
- 関連受け入れ条件: AC46/AC111/AC112/AC137/AC148
- 関連する改善項目: [IMP-015](#imp-015)、[IMP-020](#imp-020)、[IMP-021](#imp-021)、[IMP-022](#imp-022)、[IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-028](#imp-028)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#163](https://github.com/mikoto2000/Mederium/issues/163)、[#209](https://github.com/mikoto2000/Mederium/issues/209)、[#211](https://github.com/mikoto2000/Mederium/issues/211)、[#212](https://github.com/mikoto2000/Mederium/issues/212)、[#213](https://github.com/mikoto2000/Mederium/issues/213)、[#306](https://github.com/mikoto2000/Mederium/issues/306)、[#307](https://github.com/mikoto2000/Mederium/issues/307)、[#312](https://github.com/mikoto2000/Mederium/issues/312)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#13](https://github.com/mikoto2000/Mederium/pull/13)、[#14](https://github.com/mikoto2000/Mederium/pull/14)、[#15](https://github.com/mikoto2000/Mederium/pull/15)、[#20](https://github.com/mikoto2000/Mederium/pull/20)、[#201](https://github.com/mikoto2000/Mederium/pull/201)、[#238](https://github.com/mikoto2000/Mederium/pull/238)、[#239](https://github.com/mikoto2000/Mederium/pull/239)、[#241](https://github.com/mikoto2000/Mederium/pull/241)、[#247](https://github.com/mikoto2000/Mederium/pull/247)

### 背景・問題

初期の技術準備を繰り返さず箱庭作成へ進みたい。2026-12-17の利用者体験評価では、初期設定の手順や設定箇所がばらばらで煩雑との報告があった。

2026-12-17の追加報告: 世界やモデル追加時に「どこまでやったらそのモデルが使えるのか」がUI上不明確で、設定漏れや手戻りが発生していそうとの利用者評価。発生頻度・原因は未検証。

### 改善案

接続準備→費用確認/承認付き試験→箱庭/場所/住人→観察の初回案内候補（当初案）。現行の接続・モデル・世界/場/住人・予算・評価・承認等の設定経路と依存関係を棚卸しし、必須/任意、準備済み/不足、次の操作を明示する。設定箇所への直接遷移と準備への復帰、設定済み情報の再利用、中断後の継続を検討する。初回と世界作り直しを区別する。専用ウィザード、チェックリスト、既存導線の整理を比較し、方式・順序は未決定。既存の5タブ・明示承認・予算・精算・開始条件を維持し、準備完了による自動送信・自動観察は行わない。

**モデル追加時の利用可能状態の明確化（具体化候補）**: 初回だけでなく、世界の新規作成・作り直し、通常のモデル追加・変更、住人への割り当てを対象とする。「登録済み」「利用準備完了」「対象世界・住人で観察開始可能」の違い、未完了項目・理由・次の操作を表示する。接続・認証・送信先承認・応答確認・世界予算・住人評価等の必要条件を現行Native契約から用途・対象別に整理し、既存判定を再利用する。管理画面と観察準備で状態表示を整合させ、不足解消や設定変更・承認失効を反映する。有効な確認の繰り返しを要求せず、準備完了で自動送信・自動観察開始しない。

[#209 の設計案](../design/FIRST_MODEL_ONBOARDING.md)では、既存の準備画面から同じ接続先の承認・一覧取得・登録を順に案内し、登録画面からも一覧を取得できるようにする。手入力は代替として残す。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.3/17の段階体験は候補。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)で料金確認順序は採用されたが、tutorial全体の採否・詳細は未確定。

2026-12-20 の #163 実装依頼で共通の準備案内を実装・検証する。IMP-017 全体の正式採否は保留のまま。既定設定一式の受け入れ条件 AC40 は当初案の参照として扱い、#163 の判定には AC46、既存応答確認との連携には AC111/112 を使う。

2026-12-24 の #209 実装依頼により、初回モデル登録の送信先承認・明示的な一覧取得・候補選択・手入力経路の変更に着手した。IMP-017 全体の採否は保留を維持する。

2026-12-24 の #211 実装依頼では、登録時の2評価の独立選択と、共有条件が成立する場合の逐次実行を限定実装の対象とする。持続力選択の既定OFFは基点の通常版と同じ。記憶特性も明示選択とする。IMP-017 全体の正式採否は保留。

2026-12-31 の #307 実装依頼では、箱庭一覧からの初回登録と各世界への場の追加を対象とする。IMP-017 全体の採否は保留を維持する。

### 現在の実装状況

#163 の共通準備案内、対象ダイアログ、保存後の復帰、モデル単位の準備状態は PR #201 で main に統合済み。#213 は PR #238 で箱庭の準備・中断ボタンの配置を統合済み。#209 は PR #239（e13529b）で main に統合済み。初回の承認・一覧取得・登録を同じ接続先につなぎ、Issue はクローズ済み。#211 は PR #247（dd19a50）で main に統合済み。住人登録時に持続力と記憶特性を独立に選べる。#210 はモデル登録後の形式確認を専用ブランチで検証中。

起動後sample一括作成・不足準備一覧/対象移動・接続/予算/管理画面は利用可能。7段階tutorial、default設定と連動した初回wizardはない。

#307 の追加ボタンと対象世界を明示する新規場の登録は、#306 と #308 を統合した公開 main を基点に合成検証した。#306 取り込み時の候補は独立レビューで4条件が合格し、指摘対応と #308 取り込み後の候補は再確認待ち。場の追加は R46 / AC137、ワールドセットの回帰は R48 / AC148 に対応する。 [#307 の検証記録](../verification/issue-307/RUN_RESULTS.md)

#312 のローカル候補では、準備画面から設定内のサンプルワールドへ案内し、サンプルを開いた後は準備へ戻る。 [#312 の検証記録](../verification/issue-312/RUN_RESULTS.md)

### 実装・検証の根拠

[初期設定導線の実行記録](../verification/initial-preparation/RUN_RESULTS.md)。

[#209 の実行記録](../verification/first-model-onboarding/RUN_RESULTS.md)。

#212 の起動直後の停止状態と既存の評価導線は[起動時ライフサイクルの実行記録](../verification/startup-lifecycle/RUN_RESULTS.md)で追跡する。#211 は独立レビューで4条件の合成検証を通過し、#218 統合後の main で履歴照会と登録時評価の回帰を経て PR #247 で統合された。[登録時評価の実行記録](../verification/resident-registration-evaluations/RUN_RESULTS.md)

[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx)、[`ui/src/PlaySetupPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/PlaySetupPanel.tsx)、[`ui/src/ConnectionTestPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ConnectionTestPanel.tsx)、[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `load_samples`。PR13〜20の操作/不足理由/費用順序fixtureと[分離の検証](../verification/budget-separation/RUN_RESULTS.md)。

箱庭上部の準備入口を移した [#213](https://github.com/mikoto2000/Mederium/issues/213) の専用ブランチで、準備の表示・埋め込み案内・サンプル確認・保存後の復帰を合成UIで回帰確認した。準備を開くだけの場合の実行コマンドは0件。詳細は [#213 の検証記録](../verification/garden-actions/RUN_RESULTS.md)。

#306 の専用ブランチでは、選択中の世界・場の Native 準備状況に基づき、箱庭と観察の準備入口を表示する。[#306 の検証記録](../verification/issue-306/RUN_RESULTS.md)

### 残作業・未検証事項

#306 は独立レビュー、main 統合後の合成回帰、実機の再起動確認が残る。

#210 の指摘修正は独立再レビューに合格した。#211 を含む main を取り込んだ候補の独立再確認、main 統合と統合後回帰が残る。統合済みの #209・#211 と #210 の検証をそれぞれの実行記録で追跡する。既定設定一式と tutorial 全体は別の判断を要する。関連は [IMP-060](#imp-060)、[IMP-066](#imp-066)、[IMP-080](#imp-080)、[IMP-081](#imp-081)、[IMP-082](#imp-082)。 [#209](../verification/first-model-onboarding/RUN_RESULTS.md)・[#211](../verification/resident-registration-evaluations/RUN_RESULTS.md)・[#210](../verification/model-format-check/RUN_RESULTS.md)

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-17: 利用者の初期設定の煩雑さに関する報告と登録依頼を受け、既存項目を具体化し [#163](https://github.com/mikoto2000/Mederium/issues/163) を紐付けた。採否・対応状況・優先度を維持。今回の現行実機の再現・原因調査・製品変更は実施していない。
- 2026-12-17: 利用者の追加報告により、世界・モデル追加時の利用可能状態の明確化を [#163](https://github.com/mikoto2000/Mederium/issues/163) と本項目に追記。採否・対応状況・優先度は維持。

2026-12-19: 利用者は、サンプル・自作世界から観察開始までの準備状況をまとめる提案を保留。既存の設定、評価、招待の手順は維持する。

- 2026-12-20: #163 の実装依頼を受け、共通準備案内を専用ブランチに実装し、対応状況を検証中へ更新。採否は保留を維持。

- 2026-12-20: #163 の独立レビュー指摘4件を修正し、各合成回帰と WebView2 の合成通しを追加。検証中・採否保留を維持し、独立再レビューを待つ。[検証記録](../verification/initial-preparation/RUN_RESULTS.md#独立レビューの指摘対応)。

- 2026-12-20: 追加の P2 に対応し、世界の登録が適用された後に既存モデルの応答確認を案内する。検証中・採否保留を維持する。[検証記録](../verification/initial-preparation/RUN_RESULTS.md)。

- 2026-12-24: #209 の送信先承認・一覧取得・モデル登録について[設計案と検証計画](../design/FIRST_MODEL_ONBOARDING.md)を記録。#163 の準備案内と #154 の失敗時案内を基点にした。#209 の採用・製品実装・受け入れ検証は未決定。IMP-017 全体の採否・対応状況は維持。

- 2026-12-24: #209 の限定実装依頼を受け、初回の承認・一覧取得・モデル登録の導線を専用ブランチに実装。対象は R08/R16/NFR02 と AC46、回帰対象は R17 と AC111/112。IMP-017 全体は採否保留・対応状況検証中。 [実行記録](../verification/first-model-onboarding/RUN_RESULTS.md)
- 2026-12-24: #209 の独立レビュー指摘に対応。既存モデル情報の保存も読取待機後に再照合し、手入力のモデルID・上限・出典を維持したまま失効した候補由来の値を除去する。合成試験の初期化待ちと回帰を追加。採否保留・検証中を維持し、独立再レビューを待つ。 [再検証](../verification/first-model-onboarding/RUN_RESULTS.md#独立レビュー指摘への対応)
- 2026-12-24: #209 の再レビューで前回3件の解消を確認。受け入れ条件3の残件に対応し、取得候補の選択を専用欄へ集約した。採否保留・検証中を維持し、同レビューでの再確認を待つ。 [再確認用の記録](../verification/first-model-onboarding/RUN_RESULTS.md#再レビューの候補選択経路)
- 2026-12-24: 箱庭の準備入口の配置を変更し、準備導線の合成回帰を確認。IMP-017 全体は保留／検証中。#213 はレビューと main 統合待ち。[#213 の検証記録](../verification/garden-actions/RUN_RESULTS.md)。
- 2026-12-24: #213 を PR #238 で main に統合。#209 は全6受け入れ条件の独立レビューと利用者による関連ローカル検証の受け入れ後、PR #239 に #213 統合後の main を取り込んだ。IMP-017 全体は保留・検証中。 [統合候補の検証](../verification/first-model-onboarding/RUN_RESULTS.md#213-統合後の-main-との結合)
- 2026-12-24: #209 の統合済み main で #210 の形式確認に着手した。候補選択・手入力から承認までを合成検証し、IMP-017 全体は保留・検証中を維持する。 [実行記録](../verification/model-format-check/RUN_RESULTS.md)

- 2026-12-24: #212 を初回評価の起動状態に関する修正として紐付けた。IMP-017 の採否は保留、対応状況は検証中。[検証記録](../verification/startup-lifecycle/RUN_RESULTS.md)
- 2026-12-24: #211 の登録時評価を限定実装し、#212 の空DB・正常停止後の導線と合成検証。IMP-017 は採否保留・対応状況検証中。[実行記録](../verification/resident-registration-evaluations/RUN_RESULTS.md)
- 2026-12-24: #211 は独立レビューの4条件を合成検証で通過。#218 統合後の main を取り込み、履歴照会と登録評価を合わせて回帰した。IMP-017 は採否保留・対応状況検証中。[統合候補の検証](../verification/resident-registration-evaluations/RUN_RESULTS.md#独立レビューと-218-統合後の回帰)
- 2026-12-25: #211 を統合した main を #210 の専用ブランチに取り込み、停止中操作・登録時評価・履歴照会・形式確認の統合回帰を合成環境で確認した。#210 の統合候補は独立再確認待ち。IMP-017 は保留・検証中。 [#210 の統合記録](../verification/model-format-check/RUN_RESULTS.md)
- 2026-12-31: #306 の限定実装として、現在の準備状況に応じた入口の表示を専用ブランチに追加。IMP-017 は採否保留・対応状況検証中を維持。[#306 の検証記録](../verification/issue-306/RUN_RESULTS.md)
- 2026-12-31: #307 の実装依頼に基づき、箱庭一覧内から追加する操作を候補に実装した。IMP-017 は採否保留・対応状況検証中を維持する。 [#307 の検証記録](../verification/issue-307/RUN_RESULTS.md)
- 2026-12-31: #306 統合後の公開 main を #307 候補に取り込み、準備入口と別世界への場追加の組み合わせを合成環境で確認した。IMP-017 は採否保留・対応状況検証中。 [統合後の検証記録](../verification/issue-307/RUN_RESULTS.md#306-取り込み後の回帰)
- 2026-12-31: #307 の独立レビューで4条件が合格。指摘に沿って、箱庭一覧からの登録を対応フェーズに、R46 / AC137 と R48 / AC148 を関連要件に追記した。指摘対応後の再確認を待つ。 [#307 の検証記録](../verification/issue-307/RUN_RESULTS.md#独立レビューの指摘対応)
- 2026-12-31: #308 の PR #319 が反映された公開 main を #307 候補に取り込み、準備入口・空行・停止操作と別世界への場追加を合成環境で回帰確認した。 [統合後の検証記録](../verification/issue-307/RUN_RESULTS.md#308-取り込み後の回帰)
- 2026-12-31: #320 の PR #321 が反映された公開 main を #307 候補に取り込み、構造検査36件が合格した。IMP-017 は採否保留・対応状況検証中。 [統合後の検証記録](../verification/issue-307/RUN_RESULTS.md#320-取り込み後の回帰)
- 2026-12-31: #312 の個別実装依頼によりサンプルワールドの案内先を設定へ移した。IMP-017 は保留／検証中。 [#312 の検証記録](../verification/issue-312/RUN_RESULTS.md)
- 2026-12-31: #329 で #307 の箱庭追加操作を幅390pxで再検証し、構造テストを現在の配置に合わせた。保留／検証中。 [#329 の検証記録](../verification/issue-329/RUN_RESULTS.md#幅390pxの箱庭)

<a id="imp-018"></a>

## IMP-018 キャラクターアイコンの任意設定

- 分類: FEATURE/UX
- 発生元: AI将来提案・2026-11-30ユーザー要望
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 未決定
- 対応状況: 設計中
- 対応フェーズ: 未定（当初予定。前倒し実績は下記）
- 関連要求: R16
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-013](#imp-013)、[IMP-016](#imp-016)、[IMP-032](#imp-032)、[IMP-033](#imp-033)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)

### 背景・問題

ながら観察で住人をひと目で識別し、愛着を持てるキャラクターアイコンを任意設定したい。

### 改善案

住人の追加/編集でローカル静止画像の指定・プレビュー・変更・解除。未指定はイニシャル。管理下へコピーして元ファイル移動に依存させず、対応ZIP実装時に可搬化する候補。

### 採否・判断根拠

並行mainの `b4df068` で2026-11-30のユーザー要望により具体化・P1引上げを承認。旧P3/保留を置換するが、正式製品採用/実装着手は未承認と明記されているため未決定。[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md)の旧将来提案と今回の具体案を分ける。

### 現在の実装状況

通常観察/管理はイニシャルのみ。ローカル画像指定・プレビュー・アプリ管理コピー・置換/解除・会話ログの画像表示・可搬化は未実装。最新mainも製品コードの変更なし。

### 実装・検証の根拠

[`ui/src/ManagementHub.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ManagementHub.tsx) `resident-avatar`、[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)、[`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `AgentDto`とmigrations、`b4df068` の文書のみの差分を確認。

### 残作業・未検証事項

正式採否、画像形式(PNG/JPEG/WebP等は候補)・容量/解像度・安全なdecode/パス/ZIP資源制限・置換/削除時の資源管理・旧データ互換を決定。LLM画像入力/生成/外部URL取得/cloudは対象外。コンパクト表示はIMP-033採用時だけ連携。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-019"></a>

## IMP-019 WORLDの背景・一般常識契約

- 分類: SPEC
- 発生元: AI提案・役割明確化依頼
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 4.5C（当初予定。前倒し実績は下記）
- 関連要求: R01
- 関連受け入れ条件: AC43
- 関連する改善項目: [IMP-008](#imp-008)、[IMP-009](#imp-009)、[IMP-010](#imp-010)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#404](https://github.com/mikoto2000/Mederium/issues/404)（現行実績・残作業の棚卸し）、[#420](https://github.com/mikoto2000/Mederium/issues/420)（入力案内）、[#265](https://github.com/mikoto2000/Mederium/issues/265)（体験の再評価）
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#12](https://github.com/mikoto2000/Mederium/pull/12)

### 背景・問題

WORLDの紹介文と、住人が共通知識として使う背景を混同しやすい。

### 改善案

WORLDは世界背景/一般常識のデータ。技術system命令・神視点の秘密と分離。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §5は役割明確化を明示要求。§5.3の具体的prompt文言は改訂案であり採用済みにしない。

### 現在の実装状況

判断・発話の `decision-v6`／`utterance-v6` は WORLD・PLACE を USER の背景データとして技術指示と分離する。非 H1 要約は `data.world/place` を使い、既定 H1 の評点入力は候補 ID・本文等で WORLD を独立項目として渡さない。登録画面は「世界の背景」と表示し、空欄可・訂正方法を案内する。

### 実装・検証の根拠

PR #8 の役割定義と PR #12 の当時の記憶経路を、現行の [判断・発話入力試験](../../crates/mederium-desktop/tests/resource_payload.rs)、[要約入力](../../crates/mederium-desktop/src/memory/payload.rs)、[H1 入力](../../crates/mederium-desktop/src/memory/h1.rs)、[登録画面](../../ui/src/ResourceEditors.tsx) と照合。AC43 の WORLD 部分は背景投影と技術命令分離の構造を確認した。 [#404 の証拠](../verification/issue-404/RUN_RESULTS.md#imp-019)

#420 の未統合候補では、共通知識の説明と世界・場・住人の架空例を欄外に表示する。新規登録の空欄と登録済み設定の架空長文を、通常幅・狭幅・文字200%で合成検証した。 [利用者向け案内](../../README.md#世界の背景を書く) · [#420 の証拠](../verification/issue-420/RUN_RESULTS.md)

### 残作業・未検証事項

共通知識として何を書くか、現実の常識との関係や秘密の扱いが案内から分かるかを本人に確認する。#420 の WebView2・スクリーンリーダーでの確認と main 統合は未実施。自然な活用と過剰説明は [#265](https://github.com/mikoto2000/Mederium/issues/265) の世界・場の評価軸で追跡する。具体的な SYSTEM 文言は提案段階。AC43 の seed／STATE 候補は別範囲。

### 更新履歴

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#404](https://github.com/mikoto2000/Mederium/issues/404) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2027-01-02（#404）: [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の起票履歴を引き継ぎ、PR #8/#12 と現行の判断・発話、非 H1 と H1 の経路を照合し、説明と意味評価の残件を記録。採用／一部実装済みを維持。

2027-01-02（#420）: 世界の背景欄に共通知識の説明と架空の記入例を追加した候補を、空欄・長文・狭幅・文字拡大の合成表示で確認。入力案内は未統合で、観察の意味品質の評価は #265 に残る。採用／一部実装済みを維持。 [検証記録](../verification/issue-420/RUN_RESULTS.md)

<a id="imp-020"></a>

## IMP-020 app default LLM

- 分類: FEATURE
- 発生元: ユーザー要望
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: 登録体験 #279（当初 4.5B）
- 関連要求: R17
- 関連受け入れ条件: AC40（R17 の登録時初期選択のみ）
- 関連する改善項目: [IMP-021](#imp-021)、[IMP-022](#imp-022)、[IMP-026](#imp-026)、[IMP-028](#imp-028)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#279](https://github.com/mikoto2000/Mederium/issues/279)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

住人ごとのLLM技術入力を反復したくない。

### 改善案

app一式の動的継承/個別一式。旧agent個別保持、ターンrevision固定の候補。

### 採否・判断根拠

2026-12-28 の #279 実装依頼で、登録済みの利用プロファイル ID を新規フォームの初期選択に使う方式を採用。既定はアプリ共通。動的継承は [Q42/Q44](OPEN_ISSUES.md) で別途扱う。

### 現在の実装状況

専用ブランチで設定画面、更新版付き保存、DB 移行、モデル退役と既定の同時解除を実装。

### 実装・検証の根拠

[実行記録](../verification/default-resident-model/RUN_RESULTS.md) に、R17/AC40 の適用範囲と軽量検証・安全性の点検を記録。

### 残作業・未検証事項

最新候補の Rust ワークスペース全体、通常 Windows WebView2、独立再レビューと main 統合後の回帰。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-28: IMP-022と統合して既定LLM設定による登録簡素化を起票。実装着手は別途。
- 2026-12-28: #279 の限定方式を採用し、専用ブランチに実装。軽量検証を行い、対応状況を検証中へ更新。
- 2026-12-28: #281 統合後の main へ再ベース。移行 `0071` の競合なし。貼付・取消・既定モデル付きの連続登録を合成ブラウザーで確認。
- 2026-12-28: #277・#278 統合後の main へ再ベースし、既定の移行を `0072` に繰り下げ。サンプルの住人のモデル未設定と手動登録の既定・個別指定を合成ブラウザーで確認。
- 2026-12-28: 専用ターゲットで Native と Tauri モックの対象試験を実行。サンプル取り込みと手動登録前後の既存割当・実行・dispatch・usage、旧 SQLite スキーマからの移行を確認。
- 2026-12-28: #283・#288・#275 を取り込み競合を解消。`cd1328d` 上で関連 Native と通常版・診断版の IPC を確認。#289 統合後の最終基点 `05c1fb4` で Native 資材の同一性を照合し、Playwright 全93件を確認。採否は採用、対応状況は検証中。

- 当初の採否・判断根拠。 [設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.2/6は要望と第一候補を区別。[ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)はProposed、Q42/44は未決。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)は影響更新を求めたが継承全体を承認しない。
- 当初の実装・検証の根拠。 [`crates/mederium-desktop/src/catalog.rs`](../../crates/mederium-desktop/src/catalog.rs) `AgentDto`、[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx) `AgentEditor`、[`crates/mederium-desktop/migrations/0036_budget_separation.sql`](https://github.com/mikoto2000/Mederium/blob/e802a335a778d7279db96fba53ef196107ddab91/crates/mederium-desktop/migrations/0036_budget_separation.sql)。R22追補は方式互換/確認計画だけ。

<a id="imp-021"></a>

## IMP-021 新住人default活動予算

- 分類: FEATURE
- 発生元: ユーザー提案
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 未決定
- 対応状況: 設計中
- 対応フェーズ: 4.5B（当初予定。前倒し実績は下記）
- 関連要求: R18
- 関連受け入れ条件: AC40
- 関連する改善項目: [IMP-020](#imp-020)、[IMP-022](#imp-022)、[IMP-028](#imp-028)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: なし
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

住人の作成ごとに活動予算を指定している。

### 改善案

利用者が有限templateを設定し、新規作成時だけ確認・コピー。既存住人へ遡及なし。

### 採否・判断根拠

[設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.4/7の追加候補、Q43未決。[ADR0015](../adr/0015-activity-and-money-separation.md)でMoney活動廃止は確定したがtemplate自体の採否とは別。

### 現在の実装状況

通常ActivityEditorはRequests/容量100を初期表示する。利用者が保存するapp templateや住人作成時コピーはない。

### 実装・検証の根拠

[`ui/src/BudgetPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/BudgetPanel.tsx) `ActivityEditor`、[`ui/src/activityBudgetInput.ts`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/activityBudgetInput.ts)、[`crates/mederium-desktop/src/budget_activity.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/budget_activity.rs)。固定初期値をdefault template実装と数えない。

### 残作業・未検証事項

template採否、適用範囲/未設定/draft・コピー契約、AC40検証。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01 C0影響追補: 住人別固定活動予算はIMP-043で廃止するため、そのdefault templateを完成させる追加実装は行わない。未決定の採否は維持し、別の世界設定template/共通LLMの採用へ転用しない。基点mainには旧初期値100が残り、C4で旧方式とともに撤去予定。 [影響分類](../development/ENERGY_WORLD_TOKENS_IMPACT.md)。

<a id="imp-022"></a>

## IMP-022 default利用による作成簡素化

- 分類: UX
- 発生元: AI提案
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: 登録体験 #279（当初 4.5B/5）
- 関連要求: R17
- 関連受け入れ条件: AC40（R17 の登録時初期選択のみ）
- 関連する改善項目: [IMP-016](#imp-016)、[IMP-017](#imp-017)、[IMP-020](#imp-020)、[IMP-021](#imp-021)、[IMP-026](#imp-026)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)
- 関連Issue: [#279](https://github.com/mikoto2000/Mederium/issues/279)
- 関連PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)、[#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

創作中の技術設定の反復を減らしたい。

### 改善案

default有効値要約と個別選択、非互換/draft不足を明示。登録で推論しない候補。

### 採否・判断根拠

2026-12-28 の #279 実装依頼で、新規フォームに既定を表示し、個別変更や未設定も選べる導線を採用。旧活動予算テンプレートや参加初期値は各項目で扱う。

### 現在の実装状況

専用ブランチで既定の初期表示、登録済み住人の個別値、入力中の選択保持、退役時の選び直しを実装。

### 実装・検証の根拠

[実行記録](../verification/default-resident-model/RUN_RESULTS.md) に、R17/AC40 の適用範囲と軽量検証・安全性の点検を記録。

### 残作業・未検証事項

最新候補の Rust ワークスペース全体、通常 Windows WebView2、独立再レビューと main 統合後の回帰。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「設計中」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

- 2026-12-28: IMP-020と統合して起票。旧活動予算テンプレートは対象外。実装着手は別途。
- 2026-12-28: #279 の限定方式を採用し、専用ブランチに実装。軽量検証を行い、対応状況を検証中へ更新。
- 2026-12-28: #281 統合後の main へ再ベース。移行 `0071` の競合なし。貼付・取消・既定モデル付きの連続登録を合成ブラウザーで確認。
- 2026-12-28: #277・#278 統合後の main へ再ベースし、既定の移行を `0072` に繰り下げ。サンプルの住人のモデル未設定と手動登録の既定・個別指定を合成ブラウザーで確認。
- 2026-12-28: 専用ターゲットで Native と Tauri モックの対象試験を実行。サンプル取り込みと手動登録前後の既存割当・実行・dispatch・usage、旧 SQLite スキーマからの移行を確認。
- 2026-12-28: #283・#288・#275 を取り込み競合を解消。`cd1328d` 上で関連 Native と通常版・診断版の IPC を確認。#289 統合後の最終基点 `05c1fb4` で Native 資材の同一性を照合し、Playwright 全93件を確認。採否は採用、対応状況は検証中。

- 当初の採否・判断根拠。 [設計改訂依頼](../development/POST_ALPHA_DESIGN_TASK.md) §4.3/16と旧台帳はAI提案。新住人v3/設定v2の表示例や好意的評価を正式採用にしない。Q52の参加初期値も未決。
- 当初の実装・検証の根拠。 [`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx) `AgentEditor`、[`ui/src/application.ts`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/application.ts) `Agent`、[参照画像の適用範囲](../ui/references/LATEST_REFERENCE.md)。モックのradio/要約は製品機能ではない。

<a id="imp-023"></a>

## IMP-023 実推論接続能力確認

- 分類: FEATURE
- 発生元: 合意方向
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5B（当初予定。前倒し実績は下記）
- 関連要求: R17/R22
- 関連受け入れ条件: AC41/AC50/AC53
- 関連する改善項目: [IMP-024](#imp-024)、[IMP-025](#imp-025)、[IMP-026](#imp-026)、[IMP-028](#imp-028)、[IMP-048](#imp-048)
- 関連ADR: [ADR0015](../adr/0015-activity-and-money-separation.md)
- 関連Issue: なし
- 関連PR: [#7](https://github.com/mikoto2000/Mederium/pull/7)、[#18](https://github.com/mikoto2000/Mederium/pull/18)、[#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

互換APIという名前だけでは形式・usage・推論成功を保証できない。

### 改善案

固定架空本文を短く推論する接続試験。独立有限口座・出力上限・明示承認・新ID/予約・観測revision保存。

### 採否・判断根拠

初版の合意方向は[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md) §3/6で実推論試験を明示採用。AC50が現在の受け入れ範囲。defaultsや全provider保証は含めない。

### 現在の実装状況

通常のモデル設定から接続確認dialog→内容確認→承認して1回だけ実行→形式/方式結果を表示。native gateway/料金方針/保存/replay/Unknown保全に結合。

### 実装・検証の根拠

[`ui/src/ConnectionTestPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ConnectionTestPanel.tsx)、[`crates/mederium-desktop/src/driver/connection_tests.rs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/connection_tests.rs)、[`crates/mederium-desktop/src/inference_binding/recovery.rs`](https://github.com/mikoto2000/Mederium/blob/a0f0a899595369ed73df09bd411937e28c1d6d75/crates/mederium-desktop/src/inference_binding/recovery.rs)、[`crates/mederium-desktop/tests/connection_test_budget.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/tests/connection_test_budget.rs)、[`ui/tests/connection-test.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/connection-test.test.mjs)。[分離の検証](../verification/budget-separation/RUN_RESULTS.md)とPR20のmain回帰。P3の限定実接続は別証拠。

### 残作業・未検証事項

機能範囲の受け入れ残作業なし。R22後の実provider API試験は未実施だがAC50のfixture検証と別。全provider対応・料金自動取得保証・LLM品質合格とはしない。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-03後続合意: IMP-048の通常版OpenAI互換HTTP対応では、接続確認と出力形式・認証/経路等の通信安全性を維持し、厳密なtoken計数証明を通常推論の必須条件にしない。実接続/実LLMの追加試験は別の明示許可が必要。

<a id="imp-024"></a>

## IMP-024 活動予算方式判定と理由

- 分類: UX
- 発生元: 合意方向
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5B（当初予定。前倒し実績は下記）
- 関連要求: R17/R22
- 関連受け入れ条件: AC41/AC50/AC53
- 関連する改善項目: [IMP-023](#imp-023)、[IMP-025](#imp-025)、[IMP-026](#imp-026)、[IMP-028](#imp-028)、[IMP-048](#imp-048)
- 関連ADR: [ADR0015](../adr/0015-activity-and-money-separation.md)
- 関連Issue: なし
- 関連PR: [#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

計数・usage・費用根拠と活動方式の適合性を混同しやすい。

### 改善案

Requests/Tokensの可否と理由を独立判定し、送信の全安全gateとは分ける。

### 採否・判断根拠

[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md) §3/6、R22/AC50/53で明示採用。旧Money活動判定や料金必須条件は[ADR0015](../adr/0015-activity-and-money-separation.md)で置換。

### 現在の実装状況

旧R22のRequests/Tokensの適合表示はPR20で実装した。後継IMP-043/R29〜31により通常製品はG2のtoken専用契約・総出力確認・Native計数へ切替済みで、旧方式の表示getterはC4b-5で退役する。未証明の入力上界を解放しない保護は、現在のresource_model/resource_binding/有限probeへ維持する。旧採用範囲の採用/完了の履歴と、後継C4/C5の未完了を区別する。

### 実装・検証の根拠

[`crates/mederium-desktop/src/connection_methods.rs`](https://github.com/mikoto2000/Mederium/blob/82bb6de005dfa7678f36203990c0498eb08790a5/crates/mederium-desktop/src/connection_methods.rs) `record_method_evidence_in / connection_methods`、[`crates/mederium-desktop/migrations/0036_budget_separation.sql`](https://github.com/mikoto2000/Mederium/blob/e802a335a778d7279db96fba53ef196107ddab91/crates/mederium-desktop/migrations/0036_budget_separation.sql)、[`ui/src/BudgetPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/BudgetPanel.tsx)、[`ui/tests/budget-separation.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/budget-separation.test.mjs)。[分離の検証](../verification/budget-separation/RUN_RESULTS.md)に行列・12画面検証。

### 残作業・未検証事項

旧Requestsへのfallbackや未検証adapterの上界保証・default自動切替は追加しない。後継IMP-043のC4残部/C5は未完了で、実API利用許可や実モデル品質の検証とは区別する。

### 更新履歴

2026-12-03 C4b-5後継整理: 旧現在欄は「nativeで形式成功・usage・安全上界の観測を保存、profile/connection/contract revision一致時だけ利用。通常の接続結果・活動設定の理由/選択可否に反映。未証明token推定では解放しない。」、旧残作業欄は「現在のRequests/Tokens判定範囲の残作業なし。未検証adapterの上界保証やdefault自動切替には拡張しない。」と記録していた。元の採否/対応状況は変更せず、後継G2のtoken専用契約と現在の範囲に現在欄を合わせ、旧sourceリンクを削除前SHAへ固定した。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-03後続合意: IMP-048で厳密なtoken上界・計数能力を通常版のモデル利用可否の必須条件としない。旧方式判定の完了実績は履歴として保持する。

<a id="imp-025"></a>

## IMP-025 モデル網羅Capability保守回避

- 分類: SPEC
- 発生元: 設計方向
- 登録日: 2026-11-29
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5B（当初予定。前倒し実績は下記）
- 関連要求: R17/R22
- 関連受け入れ条件: AC41/AC50/AC53
- 関連する改善項目: [IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-028](#imp-028)
- 関連ADR: [ADR0015](../adr/0015-activity-and-money-separation.md)
- 関連Issue: なし
- 関連PR: [#13](https://github.com/mikoto2000/Mederium/pull/13)、[#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

新モデルごとに開発者が網羅表を更新する方式を避けたい。

### 改善案

API契約adapter、利用者metadata、実測evidenceを分ける。未知model IDを名前だけで拒否しない。

### 採否・判断根拠

初版は設計方向。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md) §3/7でモデル網羅Capability定義・独自配信server・動的pluginを追加しないと明示採用。

### 現在の実装状況

OpenAI/OpenRouter/汎用互換の既存契約を再利用し任意ID/手動能力を扱う。許可GETのmodel一覧は接続先metadataであり、開発者管理の全モデル能力表ではない。

### 実装・検証の根拠

[`crates/mederium-desktop/src/model_contract.rs`](https://github.com/mikoto2000/Mederium/blob/d04f853d8f8a5bd828882a9472800439ab7ffde9/crates/mederium-desktop/src/model_contract.rs) `ValidatedModelContract`、[`crates/mederium-desktop/src/model_catalog.rs`](../../crates/mederium-desktop/src/model_catalog.rs)、[`crates/mederium-desktop/tests/model_contract.rs`](https://github.com/mikoto2000/Mederium/blob/d04f853d8f8a5bd828882a9472800439ab7ffde9/crates/mederium-desktop/tests/model_contract.rs)、[`crates/mederium-desktop/tests/model_registration.rs`](../../crates/mederium-desktop/tests/model_registration.rs)。[分離の検証](../verification/budget-separation/RUN_RESULTS.md)のadapter再利用/未知値手入力の境界。

### 残作業・未検証事項

採用された保守方針の残作業なし。任意モデルの安全上界を自動保証する意味ではない。未マージmodel-catalog作業は証拠に含めない。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-026"></a>

## IMP-026 LLM変更時の予算互換性

- 分類: FEATURE
- 発生元: AI提案・安全条件
- 登録日: 2026-11-29
- 優先度: P0
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: C1/C3/C4/C5（安全範囲をIMP-043へ統合）
- 関連要求: R17/R29〜31
- 関連受け入れ条件: AC79〜84（旧範囲AC40/49/50は履歴）
- 関連する改善項目: [IMP-020](#imp-020)、[IMP-022](#imp-022)、[IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-028](#imp-028)、[IMP-048](#imp-048)
- 関連ADR: [ADR0014 Proposed](../adr/0014-defaults-and-capability-evidence.md)、[ADR0015](../adr/0015-activity-and-money-separation.md)、[ADR0020](../adr/0020-energy-and-world-token-cap.md)
- 関連Issue: なし
- 関連PR: [#7](https://github.com/mikoto2000/Mederium/pull/7)、[#20](https://github.com/mikoto2000/Mederium/pull/20)、[#37](https://github.com/mikoto2000/Mederium/pull/37)（C1隔離実装、通常merge0b76876）、[#38](https://github.com/mikoto2000/Mederium/pull/38)（CI/main記録）、[#53](https://github.com/mikoto2000/Mederium/pull/53)（G2保全・承認範囲の旧Native会計撤去、通常merge2c2dbfb）、[#45](https://github.com/mikoto2000/Mederium/pull/45)、[#47](https://github.com/mikoto2000/Mederium/pull/47)、[#49](https://github.com/mikoto2000/Mederium/pull/49)、[#51](https://github.com/mikoto2000/Mederium/pull/51)、[#55](https://github.com/mikoto2000/Mederium/pull/55)、[#57](https://github.com/mikoto2000/Mederium/pull/57)、[#58](https://github.com/mikoto2000/Mederium/pull/58)（C5統合・全CI/main回帰/cleanup済み）

### 背景・問題

LLMの条件変更が活動方式と既存会計を壊すのを防ぎたい。

### 改善案

個別/将来default変更時の影響preview・互換性確認・非互換実行block。自動換算/補充なし。

### 採否・判断根拠

旧台帳の安全制約採用を維持。[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)のモデル変更で通知/自動変換なし、[ADR0015](../adr/0015-activity-and-money-separation.md)のrevision再確認も確定。default変更の保存方式はQ44の提案。

### 現在の実装状況

採用した9安全条件をIMP-043のWorld/E契約へ統合し、C1〜C5の全CI・通常merge/main回帰・cleanupまで完了。旧金銭/Requests方式互換の独立完成は終了・撤去した。実NativeでE消費後の固定モデルrevision変更、古い能力契約拒否/再確認、E/容量/評価/World periodと実績の保持、Stamina生成が1件のままを確認。能力/計数/input-output-context/固定source revision/予約精算/Unknown/E補充禁止/持続力再評価禁止/World reset禁止の採用範囲を完了とし、未採用default一括変更/共通LLMは追加しない。

### 実装・検証の根拠

[C5の全65CI/main回帰/cleanup](../verification/resource-diagnostics/CI_RESULTS.json)と[実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)。CI a8bbd28、文書のみ最終e532563、通常merge60af83e。main Rust444/ignored21・UI44・文書238・退役33・台帳12・ambient4成功、93成果物hashを保全し専用worktree/branchを通常削除。独立第三者レビュー未実施、自己レビュー。

### 残作業・未検証事項

採用した9安全条件の実装/機械検証に残作業なし。実モデルの能力・料金/metadata料金・生成品質・全OSは未検証で、有限Alpha実行には別の明示許可/予算と料金等の確認が必要。旧金銭/回数互換や未採用default一括変更は残作業に戻さない。

### 更新履歴

2026-12-02 C5統合完了: 採否は採用を維持、対応状況は完了。PR58通常merge60af83e・全65CI/main回帰/cleanupを確認して現在値を更新。統合前の現在欄/根拠/残作業は[履歴](IMPROVEMENT_BACKLOG_HISTORY_C5.md#premerge-imp-026)へ保全し、全DEV完成/実LLM品質と区別した。

2026-12-02 C5: 採用範囲を維持し、対応状況を検証中として限定実装/局所検証・最終CI前・未統合を区別した。変更前の現在欄/根拠/残作業/採用理由は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_C5.md#imp-026)へ保全。全DEV/実LLM品質を完了にしない。

PR57統合: 製品bb7230bの全48項目成功、文書のみ最終a513138を通常merge cfbe627。同tree mainのRust440/ignored21/UI44/文書232/退役境界33/台帳12/ambient4・通常cleanup成功。全48+browser24+main3ログをhash保全した。C4統合完了、C5へ継続し採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR57標準CI: 製品headbb7230bの全48項目成功（Rust440/ignored21/UI44/Native207、固定TLS12、通常/Inspector Debug・Release、画面12）。Unknown/独立精算/通信隔離を保ってNative超過確認と明示承認を通常画面へ接続。通常merge/main回帰/cleanupを最終確認しC5へ継続する。採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR56統合: 最終9ea096aを通常merge58770a0、main Rust429/ignored21/UI41/文書231/退役境界33/台帳12/ambient4成功。全48+browser20+main3ログhash保全と通常cleanup完了。採否/対応状況は維持し、C4超過承認UI/C5へ継続。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

PR56標準CI: 製品465ce16574b58625bb37ff3909738510f58af8f9で全48項目が成功（Rust429/Native196/ignored21、UI41、TLS12、通常/DEV Debug/Release）。192退役ケースを元44 Git blobと照合。最終文書追補・通常merge/main回帰/cleanupとC4残部/C5は継続し、採否/対応状況は維持。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

2026-12-03 PR56 draft: 旧core/domain/schemaの撤去と後継安全性の個別検証を反映。全標準CI/merge/main回帰・C4残部/C5は未完了で、採否/対応状況は維持する。

2026-12-03 現在欄の再照合: マージ済みG2製品切替とC4の実績・残作業へ現在欄/根拠を更新。採否/対応状況は変更しない。修正前の現在欄全文は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_2026-12-03.md#imp-026)へ保全した。

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「一部実装済み」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01 C0再評価: 採用/一部実装済みを維持。旧実装実績は保持し、上記の安全範囲をR29〜31/ADR0020/IMP-043へ統合。旧金銭・Requests互換/未採用defaultの追加実装は不要。新仕様の製品検証は未実施。

2026-12-01 C1: 採用/一部実装済みを維持。新token契約の隔離試験と修正契約reviewを追加。旧実装実績・未採用defaultの範囲は変更せず、C3の実行入口/実測は未完了。

<a id="imp-027"></a>

2026-12-02 C3b-2原子的切替: [PR45](https://github.com/mikoto2000/Mederium/pull/45)で通常App/30コマンド/ResourceApp/Powerとreadonly InspectorをG2へ接続。旧金銭・Requests・Mock/stepのIPCを廃止。実registry3件・Inspector2件・無通信fixture2件・有限計画3件が成功し、Debug WryのダミーOS鍵削除、G2 OS Bearer→固定localhost TLS、所有HWNDの通知と破棄を確認。計測区間を新経路へ接続した。現時点では全標準CI・Release Wry・マージ/main回帰は後続で、C4/C5を含む完了とは扱わない。採用/実装中を維持し、実LLM品質と実スリープは未検証。[断面22](../verification/resource-app-cutover/RUN_RESULTS.md)。

2026-12-02 C3b-2統合: [PR45](https://github.com/mikoto2000/Mederium/pull/45)をhead ad01b56指定で通常merge c999e96。App/Power/readonly Inspector/30コマンド/通常ResourceAppをG2へ原子的に切替済み。全52 CI（流用0、Rust717/ignored28、UI101、resource TLS12件/143 HTTP・Native5件）と同tree mainのRust717/UI101・資料/台帳が成功。実Wry Debug/Releaseのダミー鍵削除、G2 OS Bearer→固定TLS、所有HWND合成通知も成功。旧DBの互換処理/移行、実LLM/有料APIはない。[検証・main回帰](../verification/resource-app-cutover/RUN_RESULTS.md)・[manifest](../verification/resource-app-cutover/CI_RESULTS.json)。C4の活気/alert/usage/CSV/旧内部撤去とC5は継続し、一覧/詳細とも採用・一部実装済みを維持する。実モデル品質/実tokenizer/実OSスリープの検証済みとは扱わない。

2026-12-02 C4b-3: PR53で後継G2の保全と承認範囲の旧Native会計経路撤去を統合した。採否/対応状況の現在値は維持し、残作業と全CI/main回帰の証拠は[IMP-043](#imp-043)と[記録](../verification/resource-memory-retirement/RUN_RESULTS.md)で追跡する。

2026-12-02 C4b-6: [PR57](https://github.com/mikoto2000/Mederium/pull/57)でNativeの同一固定model/改訂token契約から超過確認を作成し、停止/lease/Power/時計/source照合とack/receiptを原子的に実施する通常導線を追加。Unknown/全口座精算・通信隔離を維持し、上限入力や自動送信/再開なし。Native7/Driver4/台帳45/UI44・実画面12ケース成功。全CI/通常merge/main回帰/cleanup、C5診断/長時間/性能は残るため、採否と対応状況を維持する。[検証](../verification/resource-overrun-review/RUN_RESULTS.md)。

2026-12-03後続合意: IMP-048でtoken上界証明・予算予約・上界超過承認を送信条件から撤去する。モデル/接続先revision、明示送信承認、資格情報、容量/出力設定、使用量実績とモデル変更による元気/世界予算のリセット禁止など必要な安全性は維持する。旧採用範囲の完了実績は保持し、後継実装はIMP-048で追跡する。

## IMP-027 通常版を「遊べる箱庭」に整える

- 分類: UX/SPEC
- 発生元: ユーザー体験評価
- 登録日: 2026-11-29
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善（当初予定。前倒し実績は下記）
- 関連要求: R06/R08/R14/R15/R16/R21/NFR02
- 関連受け入れ条件: AC45〜47/AC26
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-004](#imp-004)、[IMP-006](#imp-006)、[IMP-013](#imp-013)、[IMP-015](#imp-015)、[IMP-016](#imp-016)、[IMP-017](#imp-017)、[IMP-024](#imp-024)、[IMP-028](#imp-028)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#13](https://github.com/mikoto2000/Mederium/pull/13)、[#14](https://github.com/mikoto2000/Mederium/pull/14)、[#15](https://github.com/mikoto2000/Mederium/pull/15)、[#16](https://github.com/mikoto2000/Mederium/pull/16)、[#17](https://github.com/mikoto2000/Mederium/pull/17)、[#18](https://github.com/mikoto2000/Mederium/pull/18)、[#19](https://github.com/mikoto2000/Mederium/pull/19)

### 背景・問題

操作不明・開始不可・モデル登録失敗と通常画面への内部実装露出が報告された。

### 改善案

5つの判断基準で正常時内部カードを除き、箱庭管理・項目別案内・dialog・元気公開・復旧・スクロールを整える。

### 採否・判断根拠

[通常UIの採用判断](../ui/PLAYER_UI_REVIEW.md)と後続の各利用者不具合報告に基づく明示採用。全47画面仕様の実装完成ではなく、各追補の修正範囲を対象にする。

### 現在の実装状況

通常版の管理/登録/編集/不足理由→対象設定の強調、同一期間時計の自動判断、保存競合修正、出力1024の明示適用、接続失敗の案内、会話欄内スクロール/追従がmainに統合。正常記憶カード/モック入口は通常版から除去。

### 実装・検証の根拠

[`ui/src/App.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/App.tsx)、[`ui/src/PlaySetupPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/PlaySetupPanel.tsx)、[`ui/src/SetupFocus.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SetupFocus.tsx)、[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx)、[`crates/mederium-desktop/src/driver/play_setup.rs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/play_setup.rs)。[RUN_RESULTS](../verification/playable-ui/RUN_RESULTS.md)、[RUN_RESULTS](../verification/start-guidance/RUN_RESULTS.md)、[RUN_RESULTS](../verification/setup-destinations/RUN_RESULTS.md)、[RUN_RESULTS](../verification/budget-editor-save/RUN_RESULTS.md)、[RUN_RESULTS](../verification/model-output-defaults/RUN_RESULTS.md)、[RUN_RESULTS](../verification/connection-failure-guidance/RUN_RESULTS.md)、[RUN_RESULTS](../verification/chat-scroll/RUN_RESULTS.md)。PR13〜19とPR20後回帰。

### 残作業・未検証事項

この修正範囲の残作業なし。全47画面/全OS/体験品質は別。PR15のmain最終GUI読取中止は履歴へ保持し、後続PR17〜19/20の対象確認と区別。

### 更新履歴

2026-11-29: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

<a id="imp-028"></a>

## IMP-028 活動予算と任意の金銭保護の分離

- 分類: SPEC/UX
- 発生元: 2026-11-30ユーザー依頼
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善（当初予定。前倒し実績は下記）
- 関連要求: R05/R08/R10/R15/R17/R18/R22
- 関連受け入れ条件: AC48–54
- 関連する改善項目: [IMP-007](#imp-007)、[IMP-017](#imp-017)、[IMP-020](#imp-020)、[IMP-021](#imp-021)、[IMP-022](#imp-022)、[IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-025](#imp-025)、[IMP-026](#imp-026)、[IMP-043](#imp-043)
- 関連ADR: [ADR0015](../adr/0015-activity-and-money-separation.md)
- 関連Issue: なし
- 関連PR: [#20](https://github.com/mikoto2000/Mederium/pull/20)

### 背景・問題

料金不明の互換LLMを回数方式でも利用できない制約と、元気/財布の混同を解消したい。

### 改善案

Requests/Tokens活動と任意金額保護を分離。未設定/明示上限なし/保護あり、不明料金null、旧Money/Unknown保全。

### 採否・判断根拠

[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)、R22/AC48〜54、[ADR0015](../adr/0015-activity-and-money-separation.md)による明示実装依頼。全defaults/tutorial/ZIP/traceの完成は依頼範囲外。

### 現在の実装状況

旧Alphaで採用したR22/AC48〜54の活動予算・金銭保護分離は当時の完了実績として保持する。現行G2ではIMP-043/R29〜32により金銭保護・料金表・Requests・住人固定予算を後継の世界token/本人Eへ置換済み。PR56で未使用の旧会計core/domain/SQL・料金metadataを整理中。現在の利用量/CSV・Known/Unknown・原始fact・独立口座精算はG2の機能であり、旧方式の再提供/移行ではない。採否「採用」/当初範囲の対応状況「完了」は維持する。

### 実装・検証の根拠

[`crates/mederium-domain/src/budget/plan.rs`](https://github.com/mikoto2000/Mederium/blob/a88f7ad836319b7f5f767c7ba8311b0f2320bfd3/crates/mederium-domain/src/budget/plan.rs)、[`crates/mederium-desktop/src/money_policy.rs`](https://github.com/mikoto2000/Mederium/blob/03f5e778a8c74d143a91fd7c62db1639a6395523/crates/mederium-desktop/src/money_policy.rs)、[`crates/mederium-desktop/src/fee_facts.rs`](https://github.com/mikoto2000/Mederium/blob/5e87fbd1ac8ffe7b2c57ae32dea05bcd9a4b3399/crates/mederium-desktop/src/fee_facts.rs)、[`crates/mederium-desktop/migrations/0036_budget_separation.sql`](https://github.com/mikoto2000/Mederium/blob/e802a335a778d7279db96fba53ef196107ddab91/crates/mederium-desktop/migrations/0036_budget_separation.sql)、[`crates/mederium-desktop/tests/uncapped_inference.rs`](https://github.com/mikoto2000/Mederium/blob/a0f0a899595369ed73df09bd411937e28c1d6d75/crates/mederium-desktop/tests/uncapped_inference.rs)、[`crates/mederium-desktop/tests/money_policy.rs`](https://github.com/mikoto2000/Mederium/blob/03f5e778a8c74d143a91fd7c62db1639a6395523/crates/mederium-desktop/tests/money_policy.rs)、[`ui/tests/budget-separation.test.mjs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/budget-separation.test.mjs)。[分離の検証](../verification/budget-separation/RUN_RESULTS.md)、PR20で38 local CI・UI62・12画面・Windows読取GUI・main回帰を確認。

### 残作業・未検証事項

当初採用範囲の残作業なし。G2の残作業と検証はIMP-043で独立追跡し、旧完了をG2の完了証拠へ流用しない。実モデル・品質・全OSは未検証。旧現在欄は[履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-12-03.md#imp-028)へ保持する。

### 更新履歴

2026-12-03 PR56: 現在欄をG2後継と旧方式の完了履歴に分離。採否/完了statusは当初範囲として維持し、旧現在欄全文を履歴専用へ保存した。G2全体はIMP-043で継続中。

2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「採用」/対応状況「完了」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01後続合意: IMP-043により今後は回数方式・住人別の固定活動予算・アプリ/世界の金銭上限保護を廃止し、回復可能な住人の元気と世界単位のトークン予算に置換する。IMP-028の採用/完了は旧仕様の実装実績として保持する。新仕様の実装済みを意味しない。未リリースのため旧データ互換・移行機能は不要だが、既存ファイルの自動削除は行わない。

2026-12-01 C0影響追補: 旧採用範囲の採用/完了とPR13/20等の実績は履歴として保持。後継IMP-043/ADR0020で金銭保護/料金表/Requests/住人予算を廃止し、Unknown/予約・精算/承認新IDの安全性を維持する。新仕様の完成を旧合格から導かない。 [影響分類](../development/ENERGY_WORLD_TOKENS_IMPACT.md)。

<a id="imp-029"></a>

## IMP-029 情景描写・環境イベントの投入

- 分類: FEATURE
- 発生元: 2026-11-30ユーザーAlpha体験評価
- 登録日: 2026-11-30
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: #278
- 関連要求: AOD-R04
- 関連受け入れ条件: AOD-C15
- 関連する改善項目: [IMP-011](#imp-011)、[IMP-014](#imp-014)、[IMP-032](#imp-032)
- 関連ADR: 関連ADRの新設なし
- 関連Issue: [#278](https://github.com/mikoto2000/Mederium/issues/278)、[表示改善 #317](https://github.com/mikoto2000/Mederium/issues/317)
- 関連PR: [#27](https://github.com/mikoto2000/Mederium/pull/27)（設計）、[#287](https://github.com/mikoto2000/Mederium/pull/287)（実装）

### 背景・問題

テーマ以外に「雨が降ってきた」「この風、泣いています」等を投入したいというAlpha評価。

### 改善案

一回性の情景イベントを次実ターンで公開し在席者の経験へ反映する候補。詳細は履歴に保全。

### 採否・判断根拠

2026-11-30のユーザー要望・登録依頼のみ。投入UI・持続・矛盾解消・受入条件はAI提案。ながら観察の原則確定は個別採用ではない。

2026-12-28: 利用者判断でIMP-011と利用者向け機能を一つにまとめ、持続期間の設定なし・ワンショットの情景イベントに限定して採用。状態管理・解除・GM・環境エンジンは対象外。#278に起票した。実装着手は別途。

### 現在の実装状況

通常版の封筒での情景受付、対象場の次ターンへの入力、正常終了時の公開履歴・在席者の経験への確定は PR #287 で main（`8845876`）へ統合済み。#317 は、封筒のダイアログから届け先表示を撤去したローカル候補を合成ブラウザーで検証した段階。

### 実装・検証の根拠

入口、Native と UI の検証結果、未実施の項目は[情景イベントの検証記録](../verification/scene-introduction/RUN_RESULTS.md)を参照。表示撤去の合成ブラウザー回帰は [#317 の検証記録](../verification/scene-introduction/RUN_RESULTS.md#issue-317)に記録した。

[`ui/src/SimulationPanel.tsx`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx) `kinds / theme`、[`crates/mederium-desktop/src/turns.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs)、[`crates/mederium-desktop/src/memory/snapshot.rs`](../../crates/mederium-desktop/src/memory/snapshot.rs)。登録commit `0769a1e` は文書のみ。

### 残作業・未検証事項

Windows 通常版の手動確認と観察バックアップでの往復が残る。#317 は独立レビュー、CI、統合後の main 回帰が残る。

### 更新履歴

2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01設計追補: [今回の調査/設計案](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較計画](../quality/AMBIENT_OBSERVATION_EVALUATION.md)、[テスト/依存/実装順](../development/AMBIENT_OBSERVATION_PLAN.md)を作成。採否「未決定」/対応状況「設計中」。設計整理は製品実装/実LLM比較の承認ではない。新方式の採用を先取りしない。関連設計PRは#27。

2026-12-28: ワンショットの採用範囲で #278 実装に着手し、専用ブランチを「検証中」に更新した。受付・入力・公開を分ける実装判断は AOD-Q06 に記録した。

2026-12-31: PR #287 の main 統合と合成検証記録を照合。#317 の表示改善は着手許可後にローカルで実装・検証した。採否は採用、対応状況は検証中を継続する。

2026-12-31: #320 を含む main を #317 のローカル候補に取り込み、構造36件と関連の合成ブラウザー17件が通過した。独立再レビューと統合は後続工程。 [検証記録](../verification/scene-introduction/RUN_RESULTS.md#issue-317)

2026-12-31: #307 と #309 の統合後の main を #317 候補に取り込み、3件の関連合成ブラウザー32件と構造36件が通過した。更新候補は独立再レビュー待ち。 [検証記録](../verification/scene-introduction/RUN_RESULTS.md#issue-317)

<a id="imp-030"></a>

## IMP-030 沈黙の頻発・話題の固定化と会話内容の反復

- 分類: QUALITY
- 発生元: 2026-11-30〜12-01ユーザーAlpha体験評価
- 登録日: 2026-11-30
- 優先度: P1（案）
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 未定（当初予定。前倒し実績は下記）
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-006](#imp-006)、[IMP-007](#imp-007)、[IMP-010](#imp-010)、[IMP-031](#imp-031)、[IMP-032](#imp-032)、[IMP-039](#imp-039)
- 関連ADR: 関連ADRの新設なし
- 関連Issue: [#89](https://github.com/mikoto2000/Mederium/issues/89)、[#90](https://github.com/mikoto2000/Mederium/issues/90)
- 関連PR: [#27](https://github.com/mikoto2000/Mederium/pull/27)（設計のみ）

### 背景・問題

画像ベース暫定集計で16完了ターン中発話5/沈黙11、最長連続沈黙6。単一例・原ログ未照合で原因未特定。

2026-12-01追加観察: 発話頻度の不足だけでなく、話題の固定化・会話内容の反復が発生する。観察画像ではテーマ「みんなの好きなところを言い合って♥」の投入後、156〜157で互いの長所を話し、158〜160で静かに過ごすことを肯定、161〜166で連続沈黙。168/169/171/172の発話も静かに眺める時間を肯定する同趣旨の発言に偏った。170/173は沈黙、167の結果は画像から確認できない。ユーザー報告「しばらくたつとみんな『静かだ』しか言わなくなるなぁ...」。発話が発生していても話題が広がらない品質問題として扱う。画像のみの観察であり、使用モデル・prompt revision・記憶内容・IMP-032適用有無・原因は未確認。

### 改善案

問題調査は継続する。正常沈黙の保存/経験/判断/発話/圧縮入力は現行維持。入力除外という具体策は、公開行動等を評価しても問題が残る場合の最終手段として当面保留。表示上の連続沈黙の集約は独立したUX候補であり、内部データ/LLM入力を削らない。

追加の調査・改善候補（AI提案）: 最新のIMP-039（自発的な日常会話を促す判断）とIMP-032（公開行動）の実装・実際の入力投影を確認し、両者の効果を評価する。判断と発話生成、本人の直近経験/累積記憶、公開行動の継続・変更、テーマ終了後の文脈を区別して原因を調査する。沈黙の自己強化と同趣旨発話の自己強化は別の仮説。自然な話題転換や他者の行動に関する会話が不足する場合、既存promptの自発性・反復に関する文言の改善を独立候補として比較する。反復禁止・強制話題転換・強制発話・専用判定LLM・追加リクエストは前提にしない。

### 採否・判断根拠

2026-12-01の[方針変更](../development/AMBIENT_OBSERVATION_TASK.md)により、採否「保留」は具体策である沈黙入力除外に適用する。対応状況「調査中」は沈黙頻発の問題調査を指し、問題自体の認識/調査を保留しない。話題固定化・発話反復も継続調査の対象とする。新しい改善方式の採否は未決定。保留理由は「現在の行動の導入によって沈黙中の経験や観察価値が改善され、沈黙イベントを除外する必要がなくなる可能性があるため」。仮説は未検証。以前の試験希望は撤回・消去せず、旧方針の履歴として下記へ保存する。

### 現在の実装状況

実験分岐・除外比較結果なし。現行SilenceRecordedの本人入力/圧縮sourceは維持。最新main e4a0990のコード調査と旧v1期間のメタデータ集計を設計資料へ記録し、新しいv2の有効性とは区別する。切替機構も製品へ追加しない。

### 実装・検証の根拠

[`crates/mederium-desktop/src/turns.rs`](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs) `agent_experiences`、[`crates/mederium-desktop/src/memory/snapshot.rs`](../../crates/mederium-desktop/src/memory/snapshot.rs)、[`crates/mederium-engine/src/turn.rs`](../../crates/mederium-engine/src/turn.rs)。登録commit `23fe1b8` は文書のみ。

### 残作業・未検証事項

現行B0の採用条件/DEV不足、参加政策・行動・情景の個別比較と観察価値/消費の評価。発話率だけでなく、意味的な同趣旨発話の連続/再出現、話題の多様性、自発的な話題転換、テーマ投入なしでの新規話題、行動由来の発話、自然な会話と静かな時間の観察価値、LLM回数/使用量を評価する。同じWORLD/PLACE/SOUL/model/初期記憶/予算/テーマ条件・同等期間で複数試行し、正当な相づち・人格らしい口癖・自然な沈黙を一律に不合格としない。除外の比較はそれでも問題が残り、将来の明示承認後にのみ再検討する。実APIは別許可/予算で、今回は推論0。

### 更新履歴

2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「試験採用」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

旧方針（履歴）: ユーザー「沈黙を入力しないは試したいね」と今回依頼§9に基づき比較試験だけを試験採用へ正規化。具体方式・製品正式採用・実推論利用は承認されていない。

2026-12-01設計追補: [今回の調査/設計案](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較計画](../quality/AMBIENT_OBSERVATION_EVALUATION.md)、[テスト/依存/実装順](../development/AMBIENT_OBSERVATION_PLAN.md)を作成。採否「保留」/対応状況「調査中」。設計整理は製品実装/実LLM比較の承認ではない。新方式の採用を先取りしない。関連設計PRは#27。

2026-12-01追加追補: ユーザーの追加体験評価と台帳修正依頼により、IMP-030の表題・問題範囲を発話頻度と話題固定化/反復の双方へ拡張。既存の保留/調査中・優先度・対応フェーズは維持。IMP-032/039の効果の確認を優先し、改善方式の正式採用や新規製品実装は今回の登録のみでは承認しない。

2026-12-11: [体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md)では発言内容の反復は大幅改善。ターン145〜149では住人自身のツッコミで反復を会話に転換した。意味的な反復や定型表現は残る。沈黙は改善傾向で要検証。ターン169に自発的な話題転換があった一方、飲食物への集中が残る。AIのP1案として自発的な話題の多様性を追記。利用者はターン500まで追加施策の実装を保留し、強制的な話題転換は導入しない。プロンプトで改善し住人による脱出も確認できたため、ローカルの機械的な反復検出・発言フィルタリングは当面見送る。沈黙入力除外の既存判断は維持する。

- 2026-12-19: 製品変更の保留は維持し、固定素材と保存出力を使う品質診断を試験採用候補とした。正常な沈黙と停止、口癖と意味的反復を分けて評価する。

<a id="imp-031"></a>

## IMP-031 元気による発話意思判断の参加抽選見直し

- 分類: SPEC/QUALITY
- 発生元: 2026-11-30ユーザー提案
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: C0/C3/C4/C5（IMP-043と統合）
- 関連要求: R31
- 関連受け入れ条件: AC88〜89
- 関連する改善項目: [IMP-028](#imp-028)、[IMP-030](#imp-030)、[IMP-032](#imp-032)、[IMP-043](#imp-043)
- 関連ADR: ADR0020
- 関連Issue: なし
- 関連PR: [#27](https://github.com/mikoto2000/Mederium/pull/27)（設計のみ）、[#41](https://github.com/mikoto2000/Mederium/pull/41)（C3a通常merge81e6606）、[#43](https://github.com/mikoto2000/Mederium/pull/43)（C3b-1通常merge2a74927）、[#53](https://github.com/mikoto2000/Mederium/pull/53)（G2保全・承認範囲の旧Native会計撤去、通常merge2c2dbfb）、[#45](https://github.com/mikoto2000/Mederium/pull/45)、[#47](https://github.com/mikoto2000/Mederium/pull/47)、[#49](https://github.com/mikoto2000/Mederium/pull/49)、[#51](https://github.com/mikoto2000/Mederium/pull/51)、[#55](https://github.com/mikoto2000/Mederium/pull/55)、[#57](https://github.com/mikoto2000/Mederium/pull/57)、[#58](https://github.com/mikoto2000/Mederium/pull/58)（C5統合・全CI/main回帰/cleanup済み）

### 背景・問題

元気が判断参加確率と発話権の重みの双方に影響し、判断する機会まで減る懸念。

### 改善案

現在の採用方針: 在席し本人元気・世界トークン予算・安全gateを満たす全員が毎ターン個別に判断し、元気による確率的な参加抽選を廃止する。発言権は判断精算後の発話欲求×元気を維持し、本人の元気は定性的な疲労状態としてのみLLMへ投影する。具体的な実装はIMP-043へ統合する。

旧比較案（履歴）: 在席/実行条件を満たす全員の判断を候補とする。E1aは既存予約gateを維持し参加確率だけ廃止、E1bは丸め元気0/残高正のDecision予約を目的別に見直す別案。入力energy除去E1cも別条件。発言権は精算後のdesire×energyの整数積を維持し、活動/金銭/Unknown/会計guardを回避しない。

### 採否・判断根拠

2026-12-01の元気再設計に関するユーザーの優先6項目承認で正式採用。旧比較案のうち採用範囲は上記に限定。採用時点では製品実装未着手。製品切替はPR45、旧内部撤去はPR49〜56、超過確認を含むC4はPR57まで統合済み。IMP-030の試験希望をこの抽選変更へ転用しない。

### 現在の実装状況

元気による確率的な判断参加抽選を撤去し、決定的E/R admissionと適格者全員の個別判断/cohort予約へ統合した。判断精算後の発話欲求×元気の厳密抽選と最大一発話を維持。現在Nativeの500正常turnは判断443/元気不足省略1057・発話52/沈黙448・無推論256と後の判断再開を確認。各36正常turnのtrace OFF/ON/実worker故障で公開履歴/会計/Memory/Clock/RNGが一致し、Releaseでも不変性を確認した。PR58まで全CI/main回帰/cleanup済みで、AC88〜89の採用した機械的変更を完了とする。

### 実装・検証の根拠

[C5の全65CI/main回帰/cleanup](../verification/resource-diagnostics/CI_RESULTS.json)と[実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)。CI a8bbd28、文書のみ最終e532563、通常merge60af83e。main Rust444/ignored21・UI44・文書238・退役33・台帳12・ambient4成功、93成果物hashを保全し専用worktree/branchを通常削除。独立第三者レビュー未実施、自己レビュー。

### 残作業・未検証事項

採用した判断参加方式の変更とAC88〜89の機械検証に残作業なし。実LLMの会話頻度・人格に沿う休息/お手入れ・話題反復/チル体験は有限Alpha計画へ残す。Fakeで生成品質や総費用/発話率の改善を保証しない。

### 更新履歴

2026-12-02 C5統合完了: 採否は採用を維持、対応状況は完了。PR58通常merge60af83e・全65CI/main回帰/cleanupを確認して現在値を更新。統合前の現在欄/根拠/残作業は[履歴](IMPROVEMENT_BACKLOG_HISTORY_C5.md#premerge-imp-031)へ保全し、全DEV完成/実LLM品質と区別した。

2026-12-02 C5: 採用範囲を維持し、対応状況を検証中として限定実装/局所検証・最終CI前・未統合を区別した。変更前の現在欄/根拠/残作業/採用理由は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_C5.md#imp-031)へ保全。全DEV/実LLM品質を完了にしない。

PR57統合: 製品bb7230bの全48項目成功、文書のみ最終a513138を通常merge cfbe627。同tree mainのRust440/ignored21/UI44/文書232/退役境界33/台帳12/ambient4・通常cleanup成功。全48+browser24+main3ログをhash保全した。C4統合完了、C5へ継続し採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR57標準CI: 製品headbb7230bの全48項目成功（Rust440/ignored21/UI44/Native207、固定TLS12、通常/Inspector Debug・Release、画面12）。Unknown/独立精算/通信隔離を保ってNative超過確認と明示承認を通常画面へ接続。通常merge/main回帰/cleanupを最終確認しC5へ継続する。採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR56統合: 最終9ea096aを通常merge58770a0、main Rust429/ignored21/UI41/文書231/退役境界33/台帳12/ambient4成功。全48+browser20+main3ログhash保全と通常cleanup完了。採否/対応状況は維持し、C4超過承認UI/C5へ継続。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

PR56標準CI: 製品465ce16574b58625bb37ff3909738510f58af8f9で全48項目が成功（Rust429/Native196/ignored21、UI41、TLS12、通常/DEV Debug/Release）。192退役ケースを元44 Git blobと照合。最終文書追補・通常merge/main回帰/cleanupとC4残部/C5は継続し、採否/対応状況は維持。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

2026-12-03 PR56 draft: 旧core/domain/schemaの撤去と後継安全性の個別検証を反映。全標準CI/merge/main回帰・C4残部/C5は未完了で、採否/対応状況は維持する。

2026-12-03 現在欄の再照合: マージ済みG2製品切替とC4の実績・残作業へ現在欄/根拠を更新。採否/対応状況は変更しない。修正前の現在欄全文は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_2026-12-03.md#imp-031)へ保全した。

2026-12-02 C3b-2登録/招待: G2隔離基盤の自動参加を、現行Alphaと同じ別招待へ整合。Q52の将来の既定設定は未決のまま。サンプル/登録/renameと明示招待を検証し、全Rust708/ignored26・固定TLS11件/131 HTTP・Clippyが成功。製品入口/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2 Dormant/更新: PR45 draftでidle予算編集・Native入力変更時の再評価と明示手動更新を接続。既存intentだけを維持し、Pausedを開始しない。手動更新後も旧H549と通常guard閉鎖を確認。最新Native lib250/ignored26、固定TLS11件/131 HTTP、Clippyが成功。公開管理/製品入口・全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2 metadata: PR45 draftで固定モデル一覧GETを同じ停止中backendへ接続。LLM実行/能力契約の自動承認なし。取得claim/outcomeを分離し、未承認/応答喪失/不正情報/記録障害と同ID再送0を追加localhost2件/4 HTTPで確認、Clippy成功。製品入口/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2経路/中断: PR45 draftでNative経路確認を単一leaseへ接続。操作開始epochにより、登録事前確認中の電源/Pause後に送信を開き直すRedを修正した。Native lib245/ignored26、全resource固定TLS11件/131 HTTP、Clippyが成功。製品入口切替・全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2継続: [PR45](https://github.com/mikoto2000/Mederium/pull/45) draftで登録確認から一回の評価・公開DTO・停止中設定/確認を局所検証。旧Unknown隔離解除後の新usage超過は違反revision別に隔離し、記録障害でもNative送信を閉じるRed→Green修正。Native lib240/ignored26、対象integration6、全resource固定TLS11件/131 HTTPとClippyが成功。[記録](../verification/resource-app-cutover/RUN_RESULTS.md)。製品入口切替/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-1統合: PR43通常merge2a74927。head56ac30bの全52 CI（流用0、Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）と同tree main Rust688/UI80・境界/資料/台帳が成功。自己レビューで時計の二重観測をRed→Green修正。製品切替C3b-2・C4/C5は未完了。採用/実装中を維持する。

2026-12-02 C3b細分化: 依頼3節に従い、PR43をC3b-1有限Memory/単一Driver統合として標準CIへ進める。確認/承認通信0・再起動receiptのみ・1025記録端点・生成1での途中段階保全・固定TLS lease/care境界を局所確認。登録/公開DTO/必要UIとApp/Power/Inspectorの原子的切替はC3b-2の別PRへ継続し、C4/C5も残す。要件・採用/実装中・実API別許可は維持。


2026-12-02 C3b有限workflow: PR43で明示復旧のhead確定と中断/再承認を局所確認。desktop lib232/ignored24、全resource固定TLS9件/119 HTTPとClippy/資料・境界・台帳が成功。通常World guardは閉じたまま。Driver/製品入口切替とC4/C5・最新52 CI/統合は未完了。採用/実装中を維持する。


2026-12-02 C3b継続: PR43で有限Memory承認と新予約まで局所検証。desktop lib229/ignored23、追加固定TLS2件/5 HTTP、Native Clippy/資料・境界が成功。全52 CI/merge/製品入口/長時間評価は未完了。採否「採用」・対応状況「実装中」は変更しない。


2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01設計追補: [今回の調査/設計案](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較計画](../quality/AMBIENT_OBSERVATION_EVALUATION.md)、[テスト/依存/実装順](../development/AMBIENT_OBSERVATION_PLAN.md)を作成。採否「未決定」/対応状況「設計中」。設計整理は製品実装/実LLM比較の承認ではない。新方式の採用を先取りしない。関連設計PRは#27。

2026-12-01後続合意: 採否を「採用」へ変更。元気による判断参加抽選を廃止し、発言権の重みは維持する。IMP-043と統合して実装するため現時点では設計中。沈黙入力除外や一括判断は採用しない。

2026-12-01 C0: 採用を維持し設計済みへ。R31/AC88〜89/ADR0020。旧参加drawを除き、発言権・個別情報境界・Unknownの安全性を残す。製品実装/性能比較/実品質は後続。

2026-12-01 C3着手: 採用を維持し対応状況を実装中へ。C2の通常merge/全CI/main回帰/cleanup後に専用worktreeを作成。正の小元気を消さないchecked u128/容量LCM重み、保存済みcapacity、応答順不変・overflow拒否の純domain4件をRed→Green。[C3記録](../verification/resource-turn-integration/RUN_RESULTS.md)。確率参加の実廃止・全員判断/最大一発話/失敗全体化・Native切替は未完了。

2026-12-02 C3細分化: 依頼3節に従いC3a内部基盤とC3b製品入口切替を別PRへ分ける。Native結合と固定TLS6件/102 HTTP、Driver7件が局所Green。C3全体/製品の参加抽選廃止は未完了。採否と対応状況は採用/実装中のまま。[計画](../development/ENERGY_WORLD_TOKENS_PLAN.md)・[記録](../verification/resource-turn-integration/RUN_RESULTS.md)。

2026-12-02 C3a統合: PR41通常merge81e6606。a5c4b46の全52 CI（流用0）と同tree main Rust667/UI80・境界/資料/台帳が成功。内部の確率参加廃止・全員判断/厳密発話抽選/原子確定を確認。製品入口切替はC3bの残作業で、採用/実装中を維持する。記録追補/cleanupは後続記録。

<a id="imp-032"></a>

2026-12-02 C3b-2原子的切替: [PR45](https://github.com/mikoto2000/Mederium/pull/45)で通常App/30コマンド/ResourceApp/Powerとreadonly InspectorをG2へ接続。旧金銭・Requests・Mock/stepのIPCを廃止。実registry3件・Inspector2件・無通信fixture2件・有限計画3件が成功し、Debug WryのダミーOS鍵削除、G2 OS Bearer→固定localhost TLS、所有HWNDの通知と破棄を確認。計測区間を新経路へ接続した。現時点では全標準CI・Release Wry・マージ/main回帰は後続で、C4/C5を含む完了とは扱わない。採用/実装中を維持し、実LLM品質と実スリープは未検証。[断面22](../verification/resource-app-cutover/RUN_RESULTS.md)。

2026-12-02 C3b-2統合: [PR45](https://github.com/mikoto2000/Mederium/pull/45)をhead ad01b56指定で通常merge c999e96。App/Power/readonly Inspector/30コマンド/通常ResourceAppをG2へ原子的に切替済み。全52 CI（流用0、Rust717/ignored28、UI101、resource TLS12件/143 HTTP・Native5件）と同tree mainのRust717/UI101・資料/台帳が成功。実Wry Debug/Releaseのダミー鍵削除、G2 OS Bearer→固定TLS、所有HWND合成通知も成功。旧DBの互換処理/移行、実LLM/有料APIはない。[検証・main回帰](../verification/resource-app-cutover/RUN_RESULTS.md)・[manifest](../verification/resource-app-cutover/CI_RESULTS.json)。C4の活気/alert/usage/CSV/旧内部撤去とC5は継続し、一覧/詳細とも採用・実装中を維持する。実モデル品質/実tokenizer/実OSスリープの検証済みとは扱わない。

2026-12-02 C4b-3: PR53で後継G2の保全と承認範囲の旧Native会計経路撤去を統合した。採否/対応状況の現在値は維持し、残作業と全CI/main回帰の証拠は[IMP-043](#imp-043)と[記録](../verification/resource-memory-retirement/RUN_RESULTS.md)で追跡する。

2026-12-02 C4b-6: [PR57](https://github.com/mikoto2000/Mederium/pull/57)でNativeの同一固定model/改訂token契約から超過確認を作成し、停止/lease/Power/時計/source照合とack/receiptを原子的に実施する通常導線を追加。Unknown/全口座精算・通信隔離を維持し、上限入力や自動送信/再開なし。Native7/Driver4/台帳45/UI44・実画面12ケース成功。全CI/通常merge/main回帰/cleanup、C5診断/長時間/性能は残るため、採否と対応状況を維持する。[検証](../verification/resource-overrun-review/RUN_RESULTS.md)。

## IMP-032 住人の現在の行動の公開表示

- 分類: FEATURE/UX
- 発生元: 2026-11-30ユーザー提案
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: 4.5（既存実績）/C2・C3（IMP-043統合）
- 関連要求: R27/R30
- 関連受け入れ条件: AC59〜63/AC87
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-004](#imp-004)、[IMP-009](#imp-009)、[IMP-011](#imp-011)、[IMP-029](#imp-029)、[IMP-030](#imp-030)、[IMP-031](#imp-031)、[IMP-043](#imp-043)
- 関連ADR: [ADR0020](../adr/0020-energy-and-world-token-cap.md)（後継種別契約）
- 関連Issue: [#404](https://github.com/mikoto2000/Mederium/issues/404)（現行実績・残作業の棚卸し）、[#265](https://github.com/mikoto2000/Mederium/issues/265)（体験の再評価）
- 関連PR: [#27](https://github.com/mikoto2000/Mederium/pull/27)（先行設計）、[#28](https://github.com/mikoto2000/Mederium/pull/28)（既存製品実装）、[#39](https://github.com/mikoto2000/Mederium/pull/39)（C2隔離契約draft）、[#114](https://github.com/mikoto2000/Mederium/pull/114)（観察カードの高さ）

### 背景・問題

発話がない時間にも住人がそこにいることを観察したい。

### 改善案

外から見える本人の短文を専用型で保持。版付き4key判断とpublicActivity=Keep/Setを第一候補とし、false/非当選/正常沈黙でも正常な提案を確定可能にする。新規専用LLMなし。内面/理由/既存の技術activityとは別。

### 採否・判断根拠

2026-12-01の[製品実装依頼](../development/CURRENT_ACTIVITY_TASK.md)により採用・着手を明示許可。実LLM許可とは別。Keep/Set候補は必須nullable currentActivityへ置換。

### 現在の実装状況

PR #28 で旧 `decision-v3` による公開行動を main に統合。C2/C3 の種別契約を経た現行 `decision-v6` は行動本文・種別を含む5キーを検証し、正常終端で公開行動と経験を確定する。通常観察の住人カードは確定した現在行動を表示し、公開評価エクスポートは `ActivityChanged` を時系列で扱う。

### 実装・検証の根拠

[PR #28 の統合・回帰](https://github.com/mikoto2000/Mederium/pull/28#issuecomment-7289465409)（`fb9cb59`、当時のローカル41項目と main の engine 10・保存6・UI 70件など）、[現行の判断契約](../../crates/mederium-desktop/src/resource_decision_contract.rs)、[正常沈黙でも行動と経験を一度確定する統合試験](../../crates/mederium-desktop/tests/generation2_turn.rs)、[通常観察の表示](../../ui/src/ResourceObserver.tsx)。 [#404 の証拠](../verification/issue-404/RUN_RESULTS.md#imp-032)

### 残作業・未検証事項

公開描写の外面性、行動の継続と表現だけの変動、人格・設備・発話との整合、断続観察での存在感を [#265](https://github.com/mikoto2000/Mederium/issues/265) へ引き継ぐ。正常沈黙・休息・窓末の継続は評価で区別する。実 token 消費・全OSは未確認。ZIP・全DEVは別フェーズ。

### 更新履歴

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#404](https://github.com/mikoto2000/Mederium/issues/404) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01設計追補: [今回の調査/設計案](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較計画](../quality/AMBIENT_OBSERVATION_EVALUATION.md)、[テスト/依存/実装順](../development/AMBIENT_OBSERVATION_PLAN.md)を作成。採否「未決定」/対応状況「設計中」。設計整理は製品実装/実LLM比較の承認ではない。新方式の採用を先取りしない。関連設計PRは#27。

2026-12-01後続実装: 採否「採用」/対応状況「検証中」。[設計と影響](../design/CURRENT_ACTIVITY.md)、[実装・検証根拠](../verification/current-activity/RUN_RESULTS.md)。過去の未採用記録は履歴として保全。

2026-12-01検証追補: コードc36debeの全ローカルCI成功。機能実装と機械的検証は完了し、生成品質・人間のながら観察評価は未完了。採否「採用」/対応状況「検証中」を維持。結果と受け入れ残件は[今回の検証記録](../verification/current-activity/RUN_RESULTS.md)。

2026-12-01後続合意: IMP-043で既存の現在の行動と同じ判断要求にNORMAL/REST/MAINTENANCEの行動種別を追加し、元気回復に利用する。現在の行動の公開・他者入力・経験投影を維持。行動種別の内部値は通常画面に公開しない。既存機能の実装/検証実績は維持し、新契約は未実装。

2026-12-11表示修正: ユーザー提供の画面で近況の長さによる高さの不ぞろいを確認。同じ行のカードを最も高いカードに合わせるよう修正した。R27 / AC63 の表示回帰として、[ブラウザーテスト](../../ui/tests/fixtures/resource-ui.html)で1行・複数行・空欄の3枚を標準幅と狭幅で確認した。採用と検証中の状態を継続する。


2026-12-01 C2追補: 採否「採用」/対応状況「検証中」を維持。後継nullable pair/同本文kind-only拒否、本人staging/定性的疲労の契約を隔離実装。[C2記録](../verification/energy-system/RUN_RESULTS.md)、[Native契約](../../crates/mederium-desktop/src/resource_decision_contract.rs)。実行入口/表示は未切替で、正式な実品質合格とはしない。

2027-01-02（#404）: [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の起票履歴を引き継ぎ、PR #28 の統合・回帰を確認し、旧 v3 導入時の記録と現行 v6 の構造・表示を区別。体験評価を #265 へ対応付け、採用／検証中を維持。

<a id="imp-033"></a>

## IMP-033 コンパクト観察モード

- 分類: FEATURE/UX
- 発生元: AI提案・2026-11-30ユーザー登録依頼
- 登録日: 2026-11-30
- 優先度: P2（案）
- 採否: 未決定
- 対応状況: 検証中
- 対応フェーズ: Windows通常版 #280
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-013](#imp-013)、[IMP-014](#imp-014)、[IMP-027](#imp-027)、[IMP-032](#imp-032)
- 関連ADR: 関連ADRの新設なし
- 関連Issue: [#280](https://github.com/mikoto2000/Mederium/issues/280)
- 関連PR: [#27](https://github.com/mikoto2000/Mederium/pull/27)（設計のみ）

### 背景・問題

別作業中、通常観察画面が作業領域を占有し得る。

### 改善案

小型表示と通常表示の切替。名前/元気/直近公開会話/稼働状態、任意最前面等は候補。

### 採否・判断根拠

ながら観察の意図を受けたAI提案として2026-11-30に登録。2026-12-28の並行実装依頼で、Windows通常版の小型化と通常表示への復帰に着手。正式採用の判断は合流時に記録する。

### 現在の実装状況

#280 では、通常観察の「コンパクト表示」から既存のウィンドウを小型化し、「通常表示に戻る」で復元する。世界・場・在席住人・公開行動・観察状態・直近の公開発話を同じ snapshot から表示する。ウィンドウは OS 標準の前後関係を使い、通常表示で起動する。

### 実装・検証の根拠

[コンパクト観察モードの検証記録](../verification/compact-observation/RUN_RESULTS.md)。表示は [CompactObservation](../../ui/src/CompactObservation.tsx)、権限は [通常版の Tauri 設定](../../crates/mederium-desktop/tauri.conf.json)。登録 commit `c368e5c` は文書のみ。

### 残作業・未検証事項

Windows の混在 DPI・モニター取り外し・通常版 WebView2・実 Explorer と OS 停止通知の結合、正式採否と R／AC 採番が残る。最前面指定と再起動をまたぐ配置保存は今回の検証範囲外。

### 更新履歴

2026-11-30: 登録。2026-11-30: main `b66f593`（当初c368e5c、並行更新も反映）を棚卸し、採否「未決定」/対応状況「未着手」へ正規化。過去の判断・詳細提案・全追補は[棚卸し前履歴](IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)に保全。

2026-12-01 AOD関連調査: 今回確認したのは公開行動の閉じたviewを将来小型表示で再利用する関連性だけ。コンパクト画面の具体設計/着手は未実施であり、未決定/未着手を維持。常時最前面/別window等も先行採用しない。 [設計/観測表](../design/AMBIENT_OBSERVATION_DESIGN.md)と[後続計画](../development/AMBIENT_OBSERVATION_PLAN.md)を参照。既存の採否/対応状況は維持。今回を追加製品実装の許可へ転用しない。

- 2026-12-28: コンパクト観察モードを起票。実装着手は別途。
- 2026-12-28: #280 の並行実装依頼で着手。専用ブランチで実装と軽量回帰を進め、対応状況を「検証中」に更新。正式採否は「未決定」。
- 2026-12-28: #281 統合後に先行検証し、#277 統合後にも Windows 製品のビルドチェック、非入力デスクトップの Native 合成窓、ヘッドレスのブラウザと関連 Rust 回帰を再確認。対応状況は「検証中」を維持。[検証記録](../verification/compact-observation/RUN_RESULTS.md)
- 2026-12-28: #278 統合後に、表示切替を挟む情景の同一 ID 再送、コンパクトの直近発話更新、通常履歴での情景1件表示を合成ブラウザで確認。要件と採否の判断、実デスクトップでの確認は引き続き追跡する。[検証記録](../verification/compact-observation/RUN_RESULTS.md)
- 2026-12-28: 独立レビューを受けて、切替あり・なしの Native 対照、コンパクト中の世界・場更新試験、狭い作業領域での復元を追加。#283 統合後の main で合成窓による実切替対照、寸法計算、UI 単体とブラウザ回帰を確認した。独立再レビューと実デスクトップの受入判断が残る。[検証記録](../verification/compact-observation/RUN_RESULTS.md)
- 2026-12-28の独立再レビューで AC3 の復帰位置の指摘を受けた。同じモニターで寸法が収まる場合に一部が画面外の位置を保持するよう修正し、#288 統合後の main で合成窓の往復と AC2 対照を再確認した。狭い作業領域とモニター消失の補正は単体試験で確認した。採否は「未決定」、対応状況は「検証中」。[再レビュー対応の記録](../verification/compact-observation/RUN_RESULTS.md#ac3-の再レビュー対応と-288-統合後の回帰)
- 2026-12-28の修正後の独立レビューで、`3eef4f0` の合成 AC1〜AC4 は GO。#275 統合後の main を取り込み、検索結果から開いた前後の記録の位置がコンパクト表示の往復で保たれることを Chrome ヘッドレスで確認した。同基点の Native 再ビルドと IPC 実行が残る。[#275 統合後の検証](../verification/compact-observation/RUN_RESULTS.md#275-統合後の履歴検索との結合)
- 2026-12-28に #275 と #289 統合後の `05c1fb4` 上で Native を再ビルドし、3件の観察 IPC、関連 Rust 回帰、非入力デスクトップでの配置復元と切替あり・なしの対照を確認した。採否は「未決定」、対応状況は「検証中」。[#275 統合後の Native 再検証](../verification/compact-observation/RUN_RESULTS.md#275-統合後の-native-再検証)
- 2026-12-28の独立最終レビューで `f3c1d68` の合成 AC1〜AC4 は GO。利用者が関連ローカル検証を受け入れ、#280 の通常マージを承認した。#279 の取込後にレビュー済みの差分を照合した。採否は「未決定」、対応状況は「検証中」。[#279 取り込み後の回帰](../verification/compact-observation/RUN_RESULTS.md#279-取り込み後の回帰)

<a id="imp-034"></a>

## IMP-034 応答失敗の診断分類を保存

- 分類: QUALITY
- 発生元: 2026-11-30ユーザー実装依頼
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善/C4b-5
- 関連要求: R05/R06/R08/R09/R15
- 関連受け入れ条件: AC09/AC17/AC22/AC44（秘密・精算分離・技術情報境界の限定回帰）
- 関連する改善項目: [IMP-006](#imp-006)、[IMP-007](#imp-007)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#22](https://github.com/mikoto2000/Mederium/pull/22)（旧Alpha）、[#56](https://github.com/mikoto2000/Mederium/pull/56)（現行G2への保全移植）

### 背景・問題

HTTP 200・usage取得済みでも記憶整理がInvalidで止まり、保存された記録からTruncated/Empty等を区別できない。

### 改善案

既存inference_evidenceへ固定resultFailureだけを保存。本文/内部推論/任意providerエラーは保存しない。

### 採否・判断根拠

2026-11-30のユーザー後続依頼「まずTruncated・Emptyなどの失敗理由を診断記録に残す」により、この限定範囲を採用・実装着手。全DEV画面/JSONL、モデル別推奨値の改訂、実API試験の包括許可ではない。

### 現在の実装状況

当初のPR22で旧Alphaの10分類保存を実装した。G2切替後に分類がInvalidへ集約されていた不足をC4b-5で確認し、旧試験の撤去前に固定10分類を現行G2へ移した。本文/内部推論/任意provider fieldは保存せず、Nativeが所有claimと既存の失敗factを確認して一回だけ分類する。同一IDの応答・usageや分類は上書きしない。旧記録から分類を推測せず、旧DB互換/移行は追加しない。現在の公開UI/IPCへの詳細追加は行わず、採用/検証中を維持する。

### 実装・検証の根拠

[現行G2の分類保存](../../crates/mederium-desktop/src/resource_ledger/result_failure.rs)、[永続化/障害/秘密境界の試験](../../crates/mederium-desktop/src/resource_ledger/result_failure/tests.rs)、[C4b-5検証](../verification/resource-financial-core-retirement/RUN_RESULTS.md)。固定localhostの実Native実行で欠落をRed確認して修正し、再起動/不変/異なるclaim/保存障害の3件・固定TLS12・Native Clippyが成功。旧実装commit `e8f5f62`と[当時の記録](../verification/result-failure-diagnostics/RUN_RESULTS.md)は履歴として保持する。

### 残作業・未検証事項

新しい実LLM応答での診断記録は運用観察待ち。旧Invalidから理由は復元不可。実LLM品質・大きな出力上限の能力検証は未実施で別範囲。今回の限定分類保存はFakeと一時DBで検証し、IMP-006/007やAC44全体を完了扱いにしない。

### 更新履歴

2026-12-03 C4b-5: 旧現在欄は「専用ブランチに10分類の永続化と旧記録の冪等互換を実装」と記録し、旧9試験とPR22を根拠にしていた。G2側の欠落を見つけたため、旧保存層の退役前に現在のfactと別の固定分類を追加。全10コードの再起動後保持/不変/冪等、分類失敗後のKnown精算、Native実行のPurposeContractを確認した。採用/検証中は変更せず、実LLM未検証とする。

2026-11-30: ユーザーの限定実装依頼を根拠に登録・採用・着手。Redの欠落確認後に実装し、対象試験成功。対応状況「検証中」、main未統合。後続: Rust431/UI62/Tauri173・自己レビュー成功、PR #22作成。追加承認: PR22のローカル検証/自己レビューをCI代替として通常マージ・マージ後検証・清掃を許可。新規実LLM記録の観察は未実施のため検証中を維持する。

<a id="imp-035"></a>

## IMP-035 モデル容量の初期値を512k/256kへ変更

- 分類: UX
- 発生元: 2026-11-30ユーザー実装依頼
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R08/R16/NFR02
- 関連受け入れ条件: AC46（初期値）
- 関連する改善項目: [IMP-027](#imp-027)、[IMP-034](#imp-034)
- 関連ADR: [ADR0014](../adr/0014-defaults-and-capability-evidence.md)（他の候補は未採用のまま）
- 関連Issue: [#405](https://github.com/mikoto2000/Mederium/issues/405)（現行照合）、[#209](https://github.com/mikoto2000/Mederium/issues/209)（候補選択・手入力導線）
- 関連PR: [#22](https://github.com/mikoto2000/Mederium/pull/22)（当時の統合・回帰）、[#239](https://github.com/mikoto2000/Mederium/pull/239)（登録導線）、[#407](https://github.com/mikoto2000/Mederium/pull/407)（#405への紐付け）

### 背景・問題

初期最大出力1,024 tokenでは推論と要約本文に必要な出力量が不足する可能性があり、ユーザーは個別設定の操作ではなく製品初期値の変更を依頼した。

### 改善案

新規モデル/接続先変更/能力不明時のコンテキスト512,000・最大出力256,000 token。取得済み文脈は優先し、出力の推奨値は256,000と取得出力上限・文脈未満の最小値。既存設定は保持する。

### 採否・判断根拠

2026-11-30の「コンテキスト・最大出力は、デフォルト値を変えて欲しかった」により採用・実装着手。以前のコンテキスト空欄/出力1,024の初期値方針をこの範囲で置換する。モデル能力を保証する値ではなく、モデル別能力・料金の検証や他のdefaults機能まで採用しない。

### 現在の実装状況

PR #22（`de8dbcc`）は旧 `ModelRegistration` に512,000／256,000の初期値と出力推奨値を統合。分離 Windows GUI とマージ後 UI 62件で当時の挙動を確認した。基点 `658d352` の `ProfileEditor` は手入力、同一モデルの保存値、一覧の取得値、空欄の順で表示し、未知の上限は手入力を案内する。必須欄が空、または最大出力が文脈容量以上なら保存不可。採用／検証中。

### 実装・検証の根拠

[#405 の証拠照合](../verification/issue-405/RUN_RESULTS.md)、[UI仕様](../ui/UI_SPECIFICATION.md)、[AC46](../quality/ACCEPTANCE_CRITERIA.md)、[当時の検証記録](../verification/result-failure-diagnostics/RUN_RESULTS.md)、[旧ModelRegistration](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ModelRegistration.tsx)、[旧初期値/範囲/既存値テスト](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/tests/model-registration.test.mjs)。

### 残作業・未検証事項

AC46補足・画面仕様の入力済み初期値と現行の空欄契約の整合判断は、[#209の既存未決事項](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/product/OPEN_ISSUES.md#L314-L316)を参照。両上限欠測時の両欄の案内を個別に確認する証拠、利用者の実機操作、モデルごとの実容量・実LLMでの記憶品質は未確認。

### 更新履歴

2027-01-02: [#405 の現行照合](../verification/issue-405/RUN_RESULTS.md)。PR #22 の統合実績を保全し、旧初期値と現行の空欄・手入力の差、#209 への参照、実環境での未確認事項を追記。採用／検証中を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#405](https://github.com/mikoto2000/Mederium/issues/405) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-11-30: ユーザーの訂正を受けて初期値変更として採用・着手。個別設定操作という解釈を撤回。Redで旧1,024を検出後、512,000/256,000へ実装、UI62件成功。採否「採用」/対応状況「検証中」。後続: 分離Windows GUI/推奨操作・build/Clippy成功、PR #22。追加承認: PR22のローカル検証/自己レビューをCI代替として通常マージ・マージ後検証・清掃を許可。初期値を用いた実LLM運用は観察待ちのため検証中を維持する。


<a id="imp-036"></a>

## IMP-036 記憶整理の努力目標と原因案内・モデル情報の説明

- 分類: SPEC/UX
- 発生元: 2026-11-30ユーザー会話・実装依頼
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R23/R06/R08/R15/NFR02
- 関連受け入れ条件: AC55
- 関連する改善項目: [IMP-027](#imp-027)、[IMP-034](#imp-034)、[IMP-035](#imp-035)
- 関連ADR: [ADR0016](../adr/0016-summary-targets-and-generation-limits.md)
- 関連Issue: なし
- 関連PR: [#23](https://github.com/mikoto2000/Mederium/pull/23)

### 背景・問題

停止原因が一律で次の操作が分からず、モデル設定256,000に対し整理工程の枠が1,413へ縮む理由も分かりにくい。元推定量−1の生成capと厳密短縮の条件が、目標を満たさないだけの停止につながる。モデル情報の能力/運用値の意味も曖昧。

### 改善案

50%努力目標と生成上限を分離し、完成要約の未達だけでは止めない。保存済み事実から固定原因と次操作を通知し、モデル情報dialogと各項目の意味を説明する。元記憶・精算・Unknown・有限上限を保全する。

### 採否・判断根拠

[今回の決定事項](../development/MEMORY_GUIDANCE_TASK.md)の「それ採用しましょう」「それらを基に実装を修正」により採用・着手。50%は当初提案例だったが後続で採用された。能力値と利用制限の保存型の全面分離、実LLM試験やComputer Useの包括許可ではない。

### 現在の実装状況

PR #23をmain ca30cafb258207893294f5a7f685f61c3cd3a690へ通常マージ済み。新目標を生成前に凍結し、既存列/immutable本文を利用。通知固定分類・世代分離・再起動後の理由保持、項目説明を実装。schema・依存追加なし。CI対象8e397dbの全40項目と同一コードのmain回帰（記憶26件・通知5件・UI64件・文書）が合格。依頼者が指定したCIまでの範囲で完了。

### 実装・検証の根拠

[検証記録](../verification/memory-guidance/RUN_RESULTS.md)、domain memory_rules、native memory::player::tests/memory_storage、UI memory/model-registration、test:memory-ui。Red/個別Greenと全CIを区別する。

### 残作業・未検証事項

採用範囲の未完了事項なし。依頼者指定によりComputer Use/実機操作を省略。実LLMの品質・全OSは今回の受け入れ対象外で未検証。旧凍結済み工程は自動変更せず、停止後の明示的な再評価が必要。追加生成は利用者の開始/承認と既存の予算制約に従う。

### 更新履歴

2026-11-30: 原因案内の実装依頼から登録・採用/実装中。モデル情報名称/説明、50%努力目標・生成枠分離の後続決定を同じ採用範囲へ追加。短縮率の採用条件を除き、有限性/元記憶/会計は維持する。



2026-11-30追補: 実装4コミットをPR #23へ提出。Rust全体/UI64/個別結合は成功し、初回39項目CIはfixture書式だけで停止。書式修正とnative目標改変拒否/Prepared保持の追加試験が成功。採否「採用」は維持し、対応状況を「検証中」へ更新。hosted CIは停止中で、以前のPR22固有の代替承認を流用しない。

2026-11-30追加依頼: 料金・能力の確認元欄も「料金・仕様を確認した資料やメモ」へ変更し、用途・自己管理構成/公式資料の入力例・自動検証しない旨を説明。料金区分別の必須条件は維持。UI64件・書式・build合格。追補前cdcda93の全39項目CI合格とは対象SHAを区別し、マージ未完了のため対応状況は検証中を維持する。

2026-11-30再発調査追補: 最新記録のTruncatedと旧1413上限を読取専用で特定。再起動後のMemoryResultMissingでも保存済み失敗理由を表示する追加回帰をRed→Greenで修正（通知5件合格）。利用者の既存ローカルCI後マージ指示と再開依頼に従い、最新headで全CIを再確認して統合へ進む。現時点では検証中を維持する。

2026-11-30完了: 最新8e397dbの全40項目ローカルCI合格、差分/安全性自己レビューと未解決指摘なしを確認しPR #23を通常マージ。main ca30cafで記憶26件・通知5件・UI64件・文書の回帰合格。採否「採用」は維持し、対応状況を「完了」へ更新。以前の39項目表記は実件数40へ訂正。実LLM品質/全OSの保証へ拡張しない。

2026-12-11追補: ユーザーの依頼により、モデル設定変更後の記憶整理を現在の互換接続先でやり直せるよう修正。設定変更や保留中の整理が観察再開を妨げる場合は、対象住人と復旧操作を表示する。R23 / AC55 の回帰修正。既存の記憶・利用実績・承認・明示再開を維持し、実モデルは未検証。

2026-12-11追補: 復旧の承認後にアプリが終了すると記憶整理が実行中に残る問題を修正。再起動で旧承認を閉じ、復旧画面から再操作できるようにする。確定済み記憶、保存済み結果、利用履歴と未確定分を保持し、自動再送は行わない。R23 / AC55 の回帰修正。

2026-12-11追補: 復旧の上限確認が失敗した場合に、確認で送信していないことと、理由・次の操作をダイアログへ表示する。承認後の整理が途中で止まった場合は、完了通知にせず、判明した停止理由と確定済み記憶の保全・次の操作を表示する。R23 / AC55 の回帰修正。

2026-12-11追補: R23 / AC55。復旧の承認期限を新規通信の開始に適用し、期限内に送信した結果の確定とは分ける。過去に期限をまたいだため採用できなかった保存済み・正常・精算済みの候補を続行時の採用検証に戻せる。対象・会計・時計の確認を維持する。

2026-12-11追補: R23 / AC55。住人ごとの設定・整理方式・途中結果から主操作を一つ案内する。再計画時の途中結果の扱いと、承認画面の上限が処理全体に対する最大値であることを説明する。旧方式の途中結果を継続するか現行方式で計画し直すかを選べる場合は、継続を優先表示し、再計画を詳細に残す。

<a id="imp-037"></a>

## IMP-037 Playwrightによる画面・E2Eテスト

- 分類: QUALITY
- 発生元: 2026-11-30ユーザー後続依頼
- 登録日: 2026-11-30
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: 4.5/5検証基盤
- 関連要求: R08/R15/NFR02
- 関連受け入れ条件: AC46/AC55（対象導線）
- 関連する改善項目: [IMP-027](#imp-027)、[IMP-036](#imp-036)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#406](https://github.com/mikoto2000/Mederium/issues/406)（現行実績・残作業の棚卸し）
- 関連PR: [#181](https://github.com/mikoto2000/Mederium/pull/181)（導入）、[#399](https://github.com/mikoto2000/Mederium/pull/399)（#391 旧導線の置換）、[#401](https://github.com/mikoto2000/Mederium/pull/401)（合同回帰）、[#396](https://github.com/mikoto2000/Mederium/pull/396)（#376 の関連回帰）、[#407](https://github.com/mikoto2000/Mederium/pull/407)（#406 への台帳紐付け）、[#408](https://github.com/mikoto2000/Mederium/pull/408)（#378 AC3 と #376 の合同回帰）

### 背景・問題

Computer Useによる実機操作に依存せず、画面導線の再現性とCIの継続検証を得たい。

### 改善案

Playwrightを画面/E2Eの手段に採用する。実Appのサービス差替えによる画面E2EとTauri/Rustまで通すnative連携試験の範囲を分ける。OSキー保管・精算・記憶保全のnative試験をブラウザーだけで代用しない。架空データ・専用保存先・実LLMを使わない方式・機密を含めないtrace/artifactを設計する。

### 採否・判断根拠

ユーザーの「あと のフェーズでその方法を採用したいので、バックログに追加」による採用。登録と後続採用の指示であり、今回のライブラリー導入・nativeデバッグ解放・実LLM実行の許可ではない。

### 現在の実装状況

通常画面の実 React コンポーネントと Fake IPC を使う Playwright を導入・拡張した。画面別一覧を照合した PR #408 固定版は31 spec。PR #409 で `auto-evaluation-start.spec.mjs` が追加され、PR #411 を含む作業基点 `c89d8a0` には32 spec がある。Windows の製品ワークフローには既存 Chrome での実行手順がある。開発時依存は `@playwright/test` 1.66.1（Apache-2.0）。 [画面別の試験一覧](../verification/issue-406/RUN_RESULTS.md#1-対象画面環境結果) · [実行手順](../quality/TEST_PLAN.md#r23とplaywright)

### 実装・検証の根拠

#181 の導入時は Windows Chrome で18/18。#391／PR #399 のマージ版 `9b04edd` で旧13件を現行導線に置き換え、関連140/140件が通過した。PR #401 の固定マージ版 `a47c696` は Fake IPC 全322/322件、標準 Chrome 20/20。後続の PR #396 マージ版 `fb182ea` は Windows Edge の関連6 spec 121/121件。PR #408 マージ版 `7c88620871fee5e4ccda024cc345bfdf425c9f27` は #378 AC3 の追加1件を含む関連4 spec の Fake IPC 106件成功。標準 Chrome の実効500×499pxの観察は既存の会話欄高さ基準に未達、500×555pxは成功。 [実行 SHA 別の証拠と寸法比較](../verification/issue-406/RUN_RESULTS.md) · [#408 のマージ後報告](https://github.com/mikoto2000/Mederium/issues/378#issuecomment-8308060629)

### 残作業・未検証事項

Playwright の全件実行は PR #408 固定版 `7c88620` と、作業基点 `c89d8a0` を含む PR #409 以降で未確認。公開 CI は製品・文書とも手動無効（NOT RUN）。500×499px の既存未達は[狭幅観察の未決事項](OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)で追跡する。#378 はウィザード再進入・途中再開を完了としてクローズされ、観察開始時自動評価との合同回帰は [#382](https://github.com/mikoto2000/Mederium/issues/382#issuecomment-8308115002) 側で追跡する。Native の永続化・精算・記憶保全、実 OS 資格情報（[#130](https://github.com/mikoto2000/Mederium/issues/130)）、配布時の Windows 通知（[#195](https://github.com/mikoto2000/Mederium/issues/195)）は各層の証拠で判定する。現行導線全体の実 WebView2、macOS／Linux の画面回帰、実利用者 DB・実 LLM は未確認。 [検証層と追加検証](../verification/issue-406/RUN_RESULTS.md#3-検証層ごとの保証範囲)

### 更新履歴

2027-01-02: [#406 の検証記録](../verification/issue-406/RUN_RESULTS.md)と[テスト計画](../quality/TEST_PLAN.md#r23とplaywright)を照合し、導入時18件、#391 の旧13件置換、#401 固定版322件、#396 関連121件、#408 固定版の関連4 spec 106件の適用範囲を整理した。#409 で追加された spec と #411 統合後の32 spec の定義を確認し、後続の全件実行は未確認と記録。狭幅の既存未達と公開 CI の NOT RUN を記録。採用・検証中、4.5/5検証基盤を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#406](https://github.com/mikoto2000/Mederium/issues/406) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-11-30: 将来フェーズへの採用・登録指示を受領。採否「採用」/対応状況「未着手」。今回は通常CIまでとし、Computer Useは不可欠と判定して報告・許可を得た場合に限定する。

2026-12-19: 採用済みの通常UI向けPlaywright回帰を追加し、Fake 18件を確認。

- 2026-12-19: PR #181のマージ後に18件通過。Fake復旧シナリオで既存のReact描画中更新警告を観測した。

<a id="imp-038"></a>

## IMP-038 テーマの即時チャット表示

- 分類: UX
- 発生元: 2026-12-01ユーザー依頼
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R24/R03/R16
- 関連受け入れ条件: AC56
- 関連する改善項目: IMP-014、IMP-030、IMP-031、IMP-038〜040（今回の独立した採用範囲）
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#25](https://github.com/mikoto2000/Mederium/pull/25)

### 背景・問題

受理したテーマをすぐチャットへ見せ、上部の正常な適用待ちをなくしたい。

### 改善案

観察者通知と本人経験の公開を分離し、専用styleと受理→適用→公開の重複なし投影を行う。

### 採否・判断根拠

2026-12-01の「テーマを即時チャットへ、上部の適用待ちは不要、テーマと分かるstyle」という指示を採用し実装。住人の経験化時期の変更や実API/Computer Useの許可ではない。

### 現在の実装状況

PR #25でmain 966204c93297f8ab32b0fd8e24fc42b024f24e35へ通常マージし、CIとmain回帰が合格。turns::observer_timeline、driver snapshot、SimulationPanel、App。新schemaなし。 最新df50101の全40項目CI、main上のテーマ4件・画像4件・判断関連4件・UI69件・文書が合格。

### 実装・検証の根拠

turn_storage、UI simulation/service、スクロールCI。拒否の案内は維持。 [実行記録](../verification/observer-polish/RUN_RESULTS.md)、[受入条件](../quality/ACCEPTANCE_CRITERIA.md)、[UI仕様](../ui/UI_SPECIFICATION.md)。

### 残作業・未検証事項

今回の採用範囲の残作業なし。依頼者指定によりComputer Use/実機操作を省略。実機ファイル選択・他OS実機は未検証で、今回のCIによる受け入れ範囲外。実APIやZIP/P5の実装完了は含めない。

### 更新履歴

2026-12-01: ユーザー指示を受領し採用/実装着手、個別Red→Greenの後に検証中へ。登録/採否/実装/検証の状態を分け、main完了を先取りしない。



2026-12-01完了: 最新headの全40項目ローカルCIと差分/安全性自己レビューを確認し、PR #25を通常マージ。検証済みtreeとmain一致、main回帰合格。採否「採用」を維持し対応状況を「完了」へ。独立第三者レビュー/実機を実施済みと扱わない。

<a id="imp-039"></a>

## IMP-039 日常の会話を促す発話判断

- 分類: SPEC
- 発生元: 2026-12-01ユーザー依頼
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R25/R02/R06
- 関連受け入れ条件: AC57／AC113（後継の共通原則）
- 関連する改善項目: IMP-014、IMP-030、IMP-031、IMP-038〜040（今回の独立した採用範囲）
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#404](https://github.com/mikoto2000/Mederium/issues/404)（現行実績・残作業の棚卸し）、[#265](https://github.com/mikoto2000/Mederium/issues/265)（体験の再評価）
- 関連PR: [#25](https://github.com/mikoto2000/Mederium/pull/25)

### 背景・問題

誰も話さないターンが多く、発話のきっかけを増やしたい。

### 改善案

decision-v2で相づち/短い感想/質問/自発雑談を許容し、沈黙だけを理由に待ち続けない指示とする。

### 採否・判断根拠

2026-12-01の「誰もしゃべらないターンが多すぎる、発話判定をもう少し喋りやすく」という依頼に対し、判断プロンプトを改訂して実装。沈黙入力除外のIMP-030と元気による判断参加抽選見直しであるIMP-031は別方式のまま採否を変更しない。実モデルの発話率改善は評価待ち。

### 現在の実装状況

PR #25 で `decision-v2` を main `966204c` に統合。現行 `decision-v6` にも、相づち・短い感想・質問・自発雑談を促し、話さない・聞く・休む選択を許す指示がある。AC57 の3キーは導入時の契約。後継の共通原則は AC113／IMP-067 で追跡する。

### 実装・検証の根拠

[PR #25](https://github.com/mikoto2000/Mederium/pull/25) のローカル40項目と main の判断関連4件・UI 69件、[現行判断指示](../../crates/mederium-desktop/src/resource_decision_contract.rs)、[正常沈黙と失敗・中断を分ける試験](../../crates/mederium-engine/tests/resource_turn.rs)。導入前117〜146ターンは発話2・正常沈黙24・中断4・失敗0、正常沈黙24は判断済み全員 false。 [当時の検証](../verification/observer-polish/RUN_RESULTS.md) · [#404 の証拠](../verification/issue-404/RUN_RESULTS.md#imp-039)

### 残作業・未検証事項

後継の共通プロンプトを含む [本人の ver.2 評価](../verification/CONVERSATION_EXPERIENCE_V2.md) は31/40（自然さ2→4）。IMP-039 単独の改善幅は未評価。自然な発話のきっかけ、沈黙後の自律復帰、話題の多様性、断続観察での魅力は [#265](https://github.com/mikoto2000/Mederium/issues/265) で追跡する。

### 更新履歴

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#404](https://github.com/mikoto2000/Mederium/issues/404) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-12-01: ユーザー指示を受領し採用/実装着手、個別Red→Greenの後に検証中へ。登録/採否/実装/検証の状態を分け、main完了を先取りしない。




2026-12-01統合: PR #25を通常マージし全CI/main回帰合格。採否「採用」は維持。v2の実装検証と実モデルでの発話率評価を区別し、後者の観察待ちとして対応状況「検証中」を維持。

2027-01-02（#404）: [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の起票履歴を引き継ぎ、PR #25 の導入当時と現行 v6 の判断指示を照合し、正常沈黙の構造証拠と ver.2 の本人評価を区別。採用／検証中を維持。

<a id="imp-040"></a>

## IMP-040 手元画像による住人アイコン

- 分類: UX
- 発生元: 2026-12-01ユーザー依頼
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R26/R16
- 関連受け入れ条件: AC58
- 関連する改善項目: IMP-014、IMP-030、IMP-031、IMP-038〜040（今回の独立した採用範囲）
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: なし
- 関連PR: [#25](https://github.com/mikoto2000/Mederium/pull/25)

### 背景・問題

住人設定でアイコンを登録し、ラウンジ上部・発話左・管理住人カードへ表示したい。

### 改善案

PNG/JPEGを128px PNGへ変換してローカル保存。未設定はイニシャル、差し替え/削除可能。

### 採否・判断根拠

2026-12-01の当該ユーザー指示を採用し実装。画像の指定方法は「手元の画像を登録する（PNG・JPEG）」と回答済み。実APIやComputer Useの許可ではない。IMP-030の沈黙入力除外比較・IMP-031の元気による判断参加抽選見直しの採否は変更しない。

### 現在の実装状況

PR #25でmain 966204c93297f8ab32b0fd8e24fc42b024f24e35へ通常マージし、CIとmain回帰が合格。AgentDtoのoptional iconDataUrl、native avatar検証、AgentAvatar/AvatarPicker、3箇所表示。既存JSONへ後方互換追加。 最新df50101の全40項目CI、main上のテーマ4件・画像4件・判断関連4件・UI69件・文書が合格。

### 実装・検証の根拠

avatar unit/storage再起動、UI avatar、headless layoutのPNG/JPEG実変換とスクロール。実機ファイル選択は未検証。 [実行記録](../verification/observer-polish/RUN_RESULTS.md)、[受入条件](../quality/ACCEPTANCE_CRITERIA.md)、[UI仕様](../ui/UI_SPECIFICATION.md)。

### 残作業・未検証事項

今回の採用範囲の残作業なし。依頼者指定によりComputer Use/実機操作を省略。実機ファイル選択・他OS実機は未検証で、今回のCIによる受け入れ範囲外。実APIやZIP/P5の実装完了は含めない。

### 更新履歴

2026-12-01: ユーザー指示を受領し採用/実装着手、個別Red→Greenの後に検証中へ。登録/採否/実装/検証の状態を分け、main完了を先取りしない。

2026-12-01完了: 最新headの全40項目ローカルCIと差分/安全性自己レビューを確認し、PR #25を通常マージ。検証済みtreeとmain一致、main回帰合格。採否「採用」を維持し対応状況を「完了」へ。独立第三者レビュー/実機を実施済みと扱わない。


2026-12-02 G2回帰（IMP-040）: 旧画面のicon試験をG2へ移すと編集入口の欠落を検出。既存AvatarPickerをG2住人編集へ接続し、画像decode中の早期送信禁止/二重保存/削除/SOUL保全を確認した。全UI114件と実ResourceAppの10ブラウザーケースが成功。[C4b記録](../verification/resource-retirement/RUN_RESULTS.md)。採用/完了の旧実績は維持し、C4b全体の統合・人間の実機/全OSは未完了として区別する。

## 2026-12-01 AODによる採否・履歴の補足

IMP-030の入力除外は旧「試験採用」から「保留」へ変更する。問題調査は調査中で継続し、保留と混同しない。IMP-029/031/032は未決定のまま設計中、031/032の優先検討指示をP1へ反映。006/007の実装済み範囲を増やさず、033も未決定/未着手のまま。全40件のIDと過去履歴は保全する。

誤記訂正: 直前の039/040等の「IMP-031=全員falseのfallback」は誤りで、従来から元気による判断参加抽選見直しである。上記の現在値を訂正し、過去の文面と原因はGit履歴/この補足に残す。全員falseの強制発話は採用していない。既承認IMP-039のdecision-v2は今回自動撤回せず、追加の候補調整/有効性評価と区別する。

<a id="imp-041"></a>

## IMP-041 処理時間プロファイルログ

- 分類: FEATURE/PERFORMANCE
- 発生元: 2026-12-01ユーザー依頼 / #173
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5A / #173追補
- 関連要求: R15（関連）
- 関連受け入れ条件: AC70〜72
- 関連する改善項目: [IMP-005](#imp-005)、[IMP-006](#imp-006)、[IMP-007](#imp-007)、[IMP-030](#imp-030)、[IMP-032](#imp-032)
- 関連ADR: [ADR0018](../adr/0018-local-performance-profile.md)、[ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#173](https://github.com/mikoto2000/Mederium/issues/173)
- 関連PR: [#32](https://github.com/mikoto2000/Mederium/pull/32)、[#175](https://github.com/mikoto2000/Mederium/pull/175)

### 背景・問題

長時間稼働中のボトルネックを把握するため、何の処理にどれくらい時間がかかったかを継続記録し、事後分析できるようにしたい。診断用の既存イベント記録だけでは処理時間や並列実行の重なりを十分に確認できない。

### 改善案

通常版/DEV版の双方、Debug/Releaseの双方で、明示的に起動時有効化した場合に処理区間の開始・終了・経過時間を記録し、ローカルファイルに継続出力する。JSONLを第一候補とし、run/turn/span/parent span/agent/execution等の識別子、処理種別、単調時計基準の開始・終了オフセット、duration、結果（成功/失敗/中断等）を必要な範囲で記録する。実時間の参照点と単調時計の経過時間を区別する。ターン待機と実処理、並列処理とその合計を区別し、クリティカルパスを事後に追える構造を優先する。

計測対象の候補: ターン全体、待機、記憶読込/圧縮対象選択/要約生成、入力構築/トークン計数、LLM通信（取得可能な接続/応答開始/受信等）、住人別の判断/行動生成、発言権抽選、発話生成、予算予約/精算、SQLite読込/書込、snapshot取得/UI反映。非ストリーミング等で計測不能な区間を推定値や0で埋めない。詳細な区間名・粒度・ファイル配置・容量/rotationは実装調査後に決める。

追加LLM呼出し・乱数消費なし。既定OFF、起動引数（--profile）または環境変数（MEDERIUM_PROFILE=1）を有効化方法の候補とし、通常設定画面には追加しない。無効時は計時・文字列生成・ファイルI/O等を極力行わない。通常版Releaseの実利用環境で計測できることを重視し、通常版にDEV専用の内部診断・記憶閲覧・IMP-007診断writer等を解放しない。外部送信なし。プロンプト/応答本文、APIキー、認証情報、個別記憶等を記録しない。有限キュー・容量制限・欠損/書込失敗の明示を設計し、業務トランザクションやターン実行をログ書込で阻害しない。IMP-007と共通化できる出力基盤は最小限再利用するが、全診断ログの実装を待たず独立して利用できるようにする。専用可視化UIや外部テレメトリは初回の必須範囲に含めない。

### 採否・判断根拠

2026-12-01ユーザー「追加しましょう。今すぐにでも入れたい機能です」により採用し、Phase 4.5Aの優先着手対象とする。P1の中でも先行する。具体的なログ契約・実装方式は上記候補に基づいて設計する。2026-12-01後続ユーザー依頼により、DEV限定から通常版/DEV版のDebug/Releaseすべてで起動時オプトイン可能な方式へ変更する。実API試験の包括許可ではない。

### 現在の実装状況

#173の生成待機・タイムアウト記録と開発ビルド既定ONをPR #175で実装し、main `6c7983f`に統合した。偽通信、Debug/Releaseの設定、旧形式の集計とmain回帰を[追補の検証記録](../verification/performance-profile/ISSUE_173.md)に記録した。初回のWindows Alpha採用範囲は完了。実装PR #32をmain 0dc48c8f4310593ed0887ab985c501e427fbb841へ通常マージし、検証済みtreeとの完全一致とmainのRust全回帰/UI76件/製品境界/文書検査が成功。通常/DEV×Debug/Releaseの共通起動関数による実JSONL出力、既定OFF、有限queue/4MiBリング、欠損/障害隔離と型付き計装を検証した。実LLMや配布GUI操作/他OS/P6の保証へ拡張しない。

### 実装・検証の根拠

[ログ契約・使用方法・分析](../design/PERFORMANCE_PROFILE.md)、[TDD・最終CI・Fake baseline・main回帰・安全性自己レビュー](../verification/performance-profile/RUN_RESULTS.md)、[47項目の根拠SHA付き結果](../verification/performance-profile/CI_RESULTS.json)。PR #32 head8554c2bでRust/native等38項目成功、UI9項目は479f510から入力不変を確認して保持。初期の失敗/途中CIは最終合格と区別する。

### 残作業・未検証事項

#173の採用範囲はmain統合と回帰まで確認済み。実LLM・配布GUI exe操作・他OS実機・長時間ディスク障害の評価は未検証であり、今回の完了範囲外。UI描画/TTFT/接続単独/full scheduler待機は未計測。IMP-006/007全体とPhase B/Cは別範囲。最終文書PRの統合・worktree清掃は当該PRと作業記録で追跡する。

### 更新履歴

2026-12-01: ユーザーの採用・優先実装希望に基づき新規登録。採否「採用」/対応状況「未着手」。優先度P1、4.5Aで先行する。製品実装・PR・Issueは未実施。

2026-12-01後続承認: 実際の製品Release版での性能計測を希望するユーザー指示により、通常版も計測対象とする方針に変更。タイトルのDEV限定表記を解消し、IMP-007等の内部情報診断は従来のDEV限定を維持する。採用/未着手/P1は維持。



2026-12-01 Phase A着手: 今回の添付依頼が製品実装/PR/通常mergeを許可。採用を維持し対応状況を実装中へ。[ログ契約](../design/PERFORMANCE_PROFILE.md)と[Red/Green・性能・安全性](../verification/performance-profile/RUN_RESULTS.md)。環境変数起動/有限queue・固定リング/型付き計装を実装。最終4構成/CI/PR/回帰/清掃は未完了。旧登録時点の未実装記述は履歴。IMP-007全体は別範囲。


2026-12-01 Phase A受入: PR #32を通常マージし、main 0dc48c8のRust全回帰/UI76件/境界/文書と検証済みtree一致を確認。採否は採用を維持、対応状況を完了へ。R15/AC70〜72/ADR0018、通常Release共通起動の実ファイル出力と有限Fake基準値を根拠とする。独立第三者レビュー、実LLM品質、GUI操作や全OS保証は未実施として分離。

2026-12-18: ユーザーの #173 対応依頼により、通信開始からの生成待機・実効上限・終了理由、開発ビルドの既定ONを採用し実装。採否「採用」を維持し、追補の対応状況を「検証中」へ更新。

2026-12-18 検証完了: PR #175を通常マージし、mainのtreeが検証済みheadと一致することと、計測・実効上限・分析・UI・製品境界・文書の回帰を確認。採否「採用」を維持し、追補の対応状況を「完了」へ更新。

<a id="imp-042"></a>

## IMP-042 モデル確認の自動時刻・期限撤去・項目別再確認と修正案内

- 分類: SPEC/UX
- 発生元: 2026-12-01ユーザー実装修正依頼
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R28/R08/R16/R17/R22
- 関連受け入れ条件: AC64〜66
- 関連する改善項目: [IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-026](#imp-026)、[IMP-035](#imp-035)
- 関連ADR: [ADR0017](../adr/0017-fact-scoped-model-confirmation.md)
- 関連Issue: [#405](https://github.com/mikoto2000/Mederium/issues/405)（現行照合）、[#209](https://github.com/mikoto2000/Mederium/issues/209)（一覧・登録の案内）、[#210](https://github.com/mikoto2000/Mederium/issues/210)（形式確認）
- 関連PR: [#29](https://github.com/mikoto2000/Mederium/pull/29)（当時の統合・回帰）、[#56](https://github.com/mikoto2000/Mederium/pull/56)（旧料金契約の退役）、[#407](https://github.com/mikoto2000/Mederium/pull/407)（#405への紐付け）

### 背景・問題

料金・能力設定のGateClosedが、どの項目をどう変更すればよいか示さない。確認日時/期限を手入力し、期限切れや表示名・メモだけの編集でも全確認をやり直す仕組みが開始容易性と矛盾する。

### 改善案

native時刻を自動記録、期限入力/日数停止を撤去。保存済みfactsから変更範囲だけ確認し、エラーを画面/項目/操作付きで示す。

### 採否・判断根拠

[今回の明示依頼](../development/MODEL_CONFIRMATION_TASK.md)により採用・実装着手を許可。旧仕様を[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)の範囲で置換。実LLM/有料API利用許可ではない。

### 現在の実装状況

PR #29（`abd538d`）は Native 時刻・変更項目別の確認、移行0038、日時入力の撤去と修正案内を当時の料金・能力契約に統合。コード `0ce87ac` のローカル42項目とマージ後のモデル契約・保存/移行・UI回帰が成功した。その後、旧画面と旧料金契約は退役した。基点 `658d352` では日時・期限の手入力がなく、版変更で候補が失効し、対象と次の操作・修正を案内する。採用／検証中。

### 実装・検証の根拠

[#405 の証拠照合](../verification/issue-405/RUN_RESULTS.md)、[当時の検証とTDD](../verification/model-confirmation/RUN_RESULTS.md)、[PR #29 のマージ後報告](https://github.com/mikoto2000/Mederium/pull/29#issuecomment-7291316810)、[退役記録](../verification/resource-financial-core-retirement/RUN_RESULTS.md)、[旧保存規則](https://github.com/mikoto2000/Mederium/blob/d04f853d8f8a5bd828882a9472800439ab7ffde9/crates/mederium-desktop/src/model_contract_storage.rs)、[旧facts比較](https://github.com/mikoto2000/Mederium/blob/d04f853d8f8a5bd828882a9472800439ab7ffde9/crates/mederium-desktop/src/model_contract_storage/confirmation.rs)、[旧UI](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/ModelContractPanel.tsx)、[旧フォームのブラウザー回帰](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/scripts/test_model_confirmation.mjs)。

### 残作業・未検証事項

AC64〜66 の旧料金・個別時刻・移行と、現行の版変更・修正案内の適用範囲を文書で整合させる判断が残る。個別操作の承認と有効期限は別の契約。利用者の接続設定・データ、実機操作、実API・全OS、無通知の上流変更は未確認。

### 更新履歴

2027-01-02: [#405 の現行照合](../verification/issue-405/RUN_RESULTS.md)。PR #29 の統合・main回帰を確認し、旧料金・能力確認の証拠と退役後の版照合・修正案内を区別。残る文書判断と未確認事項を整理し、採用／検証中を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#405](https://github.com/mikoto2000/Mederium/issues/405) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-12-01: 利用者の明示修正依頼を登録し採用・着手。自動時刻のRed→Green、旧DB/receipt保全、変更項目別確認とUIの検証を進め、採否「採用」/対応状況「検証中」。

2026-12-01検証追補: コード0ce87acで全ローカルCI42項目成功、UI72件・保存/移行7件・モデル契約6件と実フォーム3シナリオも確認。失敗した検証プログラムDTOと料金エラーの見直しを記録。採否「採用」/対応状況「検証中」を維持し、実環境確認待ちと区別する。

<a id="imp-043"></a>

## IMP-043 元気の自律回復と世界単位トークン予算への再設計

- 分類: SPEC/FEATURE/UX
- 発生元: 2026-12-01ユーザー合意（Alpha体験評価と設計協議）
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: C0〜C5
- 関連要求: R29〜32（R05/R06/R08/R15/R16/R17/R18/R22/R25/R27等の後継影響）
- 関連受け入れ条件: AC77〜94
- 関連する改善項目: [IMP-006](#imp-006)、[IMP-007](#imp-007)、[IMP-017](#imp-017)、[IMP-028](#imp-028)、[IMP-030](#imp-030)、[IMP-031](#imp-031)、[IMP-032](#imp-032)、[IMP-039](#imp-039)、[IMP-041](#imp-041)、[IMP-042](#imp-042)、[IMP-044](#imp-044)、[IMP-048](#imp-048)
- 関連ADR: [ADR0020](../adr/0020-energy-and-world-token-cap.md)（0006/0015対象部分の後継、0010安全性維持）
- 関連Issue: なし
- 関連PR: [#36](https://github.com/mikoto2000/Mederium/pull/36)（C0設計）、[#37](https://github.com/mikoto2000/Mederium/pull/37)（C1隔離実装、通常merge0b76876）、[#38](https://github.com/mikoto2000/Mederium/pull/38)（CI/main記録）、[#39](https://github.com/mikoto2000/Mederium/pull/39)（C2通常merge5063764）、[#40](https://github.com/mikoto2000/Mederium/pull/40)（C2記録/cleanup）、[#41](https://github.com/mikoto2000/Mederium/pull/41)（C3a通常merge81e6606）、[#43](https://github.com/mikoto2000/Mederium/pull/43)（C3b-1通常merge2a74927）、[#53](https://github.com/mikoto2000/Mederium/pull/53)（G2保全・承認範囲の旧Native会計撤去、通常merge2c2dbfb）、[#45](https://github.com/mikoto2000/Mederium/pull/45)、[#47](https://github.com/mikoto2000/Mederium/pull/47)、[#49](https://github.com/mikoto2000/Mederium/pull/49)、[#51](https://github.com/mikoto2000/Mederium/pull/51)、[#55](https://github.com/mikoto2000/Mederium/pull/55)、[#57](https://github.com/mikoto2000/Mederium/pull/57)、[#58](https://github.com/mikoto2000/Mederium/pull/58)（C5統合・全CI/main回帰/cleanup済み）

### 背景・問題

改善前の元気は住人別活動予算（回数/トークン）の残量であり、消費に伴い判断参加率と発言権がともに低下する。長時間のながら観察で住人の活動が疎になり、沈黙・会話の固定化が起きる懸念がある。実料金は全接続先で取得できるとは限らない。ユーザーはテラリウムのお手入れのような緩やかな接点を持ちたいが、日課や施設管理ゲームにはしたくない。

### 改善案

#### 採用済みの基本方針

- 元気は住人の活動の持続力と回復を表す世界内の資源。入力＋出力トークン消費ベースへ統一し、回数方式を廃止する。世界のトークン予算は別の利用量キャップとして管理し、元気の回復では増えない。
- 金銭上限保護・料金表による金銭管理を廃止。実際のAPI利用料金は利用者が接続先サービスで管理する。トークン使用量は金額の代替指標に過ぎず、請求額の保証ではない。
- 住人の自律性を維持。強制発話・強制休息・GM・清潔度・空腹度・お手入れ専用アイテム等は追加しない。個別LLM判断と当選者の一発話生成を維持。一括判断/活動権先行抽選を採用しない。
- 管理用語は世界/場/住人。箱庭は観察体験、テラリウムは比喩。WORLD/SOUL不変化はIMP-044。

#### 住人の持続力評価・元気

住人作成時に本人設定のLLMでSOUL.mdのみを評価し、持続力を5段階で決定。社交性や発話欲求ではなく活動の持続力を評価する。判断材料なしは標準レベル3。正常評価後に最大容量を固定・永続化し、初期元気100%。再起動/モデル変更で再評価しない。将来のfull export/import・移動では決定値を保持する。通常ユーザーによる容量直接変更なし。評価理由はDEVのみ。新規作成時の評価は原則1回（失敗時は明示的な再試行可）、世界予算に計上、本人元気からは消費しない。接続未設定・世界予算不足・通信失敗・不正結果では評価保留とし、登録は可能、活動開始は不可。失敗を標準値の正常評価と混同しない。作成時に世界予算が未確定なら送信しない。

暫定内部容量（トークン相当、Alpha調整対象）:

| 持続力 | 最大容量 |
|---|---:|
| 1 | 60000 |
| 2 | 80000 |
| 3 | 100000 |
| 4 | 120000 |
| 5 | 140000 |

判断・発話・記憶整理の実使用トークンを本人元気と世界予算へ計上する。元気不足の住人はLLMを呼ばず現在の行動を維持し回復を待つ。休息/お手入れ中も元気と世界予算が足りれば毎ターン判断する。元気による確率的な参加抽選は廃止（IMP-031）。発言権の抽選は発話欲求×判断精算後の元気を維持。最大一発話、同一公開snapshot、独立した本人情報境界を維持。

本人への定性的な疲労入力を採用する。暫定境界は75%以上「元気いっぱい」、50%以上75%未満「普段どおり」、25%以上50%未満「少し疲れている」、25%未満「かなり疲れている」。数値・最大容量・回復率・世界予算・他者の元気はLLMへ渡さない。疲労表現による新たな会話反復もAlphaで検証する。

#### 世界の活気・回復

世界単位の3段階設定「世界の活気」=「のんびり」「ほどほど」（既定）「にぎやか」。ユーザーには回復率を開示・直接設定させない。内部数値はAlpha調整対象。ターン間隔・人格・世界予算は設定変更で変えない。変更時に元気を直接増減させない。

| 回復条件（各自の最大容量に対する割合） | のんびり | ほどほど | にぎやか |
|---|---:|---:|---:|
| 通常の非発話 | 2.5% | 5% | 10% |
| 自発的な休息・睡眠 | 7.5% | 15% | 30% |
| 自発的なお手入れ（本人） | 5% | 10% | 20% |
| 自発的なお手入れ（同じ場の他者） | 2.5% | 5% | 10% |
| ユーザーのお手入れ（世界全員） | 25% | 25% | 25% |

既存の判断JSONへ行動種別（NORMAL/REST/MAINTENANCE）を追加する案を採用。自然言語の休息/お手入れ内容はLLMがSOUL/WORLD/PLACE/現在の状況に基づき自由生成する。候補リストや専用LLMを追加しない。具体的な回復量はエンジンが計算する。行動継続時も確定した種別を保持し、未確定/不正結果で変更しない。記憶・他者入力に公開行動が反映されるIMP-032を維持する。

正常完了ターン末尾に回復。本人が発話しなければ、確定した行動種別に従い通常/休息/お手入れ本人のいずれか一つを適用（落選も含む）。元気不足で判断省略した在席者も最後の確定種別で回復する。未設定時は通常扱いを候補とする。発話者には本人の非発話回復なし。同じ場の他者の有効なお手入れ効果は発話者にも加算し、複数の提供者がいても周囲効果は一回分まで。上限は本人最大容量。不在者にはターン回復なし。個人の元気不足と世界予算不足を区別し、全員元気不足でも世界予算が許す正常な無推論ターンで回復できるようにする。世界休眠/一時停止/停止/アプリ終了中はターン回復なし。エラー・中断を正常非発話として回復しない。

ユーザーのお手入れは世界単位（不在の登録済み住人も含む）で各最大容量の25%を加算、上限100%。回数制限・専用アイテム・催促なし。住人自身のお手入れは場単位。お手入れによる世界予算の増額、追加LLM、感謝発話の強制、架空の経験生成は行わない。停止/一時停止/休眠中も管理操作として可能。ターン途中は安全境界で適用する設計を優先。

回復の端数処理（切捨て案）、確定処理との原子性、同一ターン/操作の二重回復禁止、個別失敗時の回復対象、未評価住人へのお手入れ、行動種別と本文/継続の検証、世界予算残量が並列要求を満たさない場合の公平な予約方式は実装設計で厳密化する。回復により同ターンの発言権抽選を変えない。既に送信した推論の消費は失敗・中断でも精算する。

#### 世界のトークン予算・休眠

- 世界ごとにユーザーがトークン上限と更新周期（日次/月次/自由=手動）を指定。日次を初期選択候補とするが固定しない。上限なしも明示選択可能（自由とは別）。開始前に設定を承認する。アプリ全体の追加キャップは設けない。
- 期間更新は未使用量を繰り越さず、新期間に設定容量を付与。既存の期間/時計/予約・精算・Unknown等の安全性を必要な範囲で維持する。途中で上限変更可能。上限なしでも利用量集計を継続。接続テストは世界予算と別扱い。
- 入出力トークンを集計。API報告値を優先、対応tokenizer、保守的推定の順で利用し、実測/推定/未確定を区別する。使用量不明をゼロにしない。安全な上界不明や送信後応答消失の場合は予約保持等の安全処理を維持。送信前予約、応答後精算で上限超過を可能な範囲で防ぐ。実績が予約を超えた場合も隠さず計上・新規送信停止。
- 次の推論の必要量を世界予算で確保できない場合は世界休眠。ターン進行・推論・自律回復を停止し、直前の行動を保持。全員を実際に眠らせるイベントや架空経験を生成しない。テーマ投入は受理し再開後に適用する。お手入れで休眠を解除しない。
- 日次/月次/手動の予算更新や上限変更で十分な予算が確保でき、休眠前の実行意図が維持されている場合に自動再開。明示停止/一時停止/アプリ再起動では勝手に開始しない。既存の安全guard・不明精算を迂回しない。世界が複数あっても予算を混在させない。

#### 通常版UI・利用量管理

世界設定にターン間隔、世界の活気、トークン上限有無/量/周期、残量通知設定を置く。住人別予算・金銭上限設定を廃止。観察画面の元気はゲージのみ（%・絶対数・内部回復率を通常表示しない）、現在の行動を維持。世界のお手入れ操作と控えめな予算残量表示、休眠状態の明示。予算説明は人数・ターン間隔・モデルに合わせてユーザー自身が調整し、費用は接続先で確認する旨を伝える。

世界ごとの残量アラートはユーザーが有効/無効と閾値を指定できる。残量20%を初期値候補、同じ予算期間/閾値で原則一度、通知によるターン停止なし、上限なしでは残量アラートなし。OS通知・設定範囲・再通知条件・通知権限は詳細設計で決定（OS通知は追加提案で必須化しない）。

通常版の利用量画面: 世界・期間・接続先/モデル別、入力/出力トークン、リクエスト回数、実測/推定/未確定の区別、上限/残量/消費率ゲージ、CSV出力。通常版で住人別・用途別の集計やグラフ、金額換算は不要。通常版CSVも内部診断情報を含まない公開範囲で出力する。内部はリクエスト単位の利用実績を保持し、将来の分析に備える。キャッシュ/推論トークン等はprovider報告がある場合に意味を保持し二重計上しない。

#### DEV診断・性能計測

IMP-006/007と連携し、まずDEV限定JSONLファイル出力で分析可能にする。専用分析画面は新規作成しない。持続力評価・最大容量、ターン開始/終了元気、実消費・回復種別/量、行動種別、本人への定性的疲労投影、元気不足による判断省略、発言権抽選重み/結果、住人別/用途別の推論使用量、世界予算の予約/精算・休眠/再開理由を記録する。逐次出力、rotation、欠損表示、秘密除外、追加LLM/RNGなし。通常版の運用情報とDEV内部情報を分離し、通常Releaseでも任意利用可能なIMP-041の処理時間ログに内面/記憶等を混入させない。

#### データ・実装範囲

正式リリース前なので旧データ移行・旧API/予算方式の互換・旧金銭会計の移行処理は不要。新しいデータベースでゼロから開始する。既存利用者ファイル・未コミット変更を自動削除しない。新仕様に必要な安全な予約/精算/永続化は維持する。複数場・本格的な生活シミュレーション、グラフ、金額換算は今回のスコープ外。既存のWORLD/PLACE/SOUL・記憶管理・会話・現在行動・BYOK等の無関係な機能は維持する。

### 採否・判断根拠

2026-12-01の一連のユーザー承認（優先6項目、世界予算、25%のお手入れ、世界の活気、SOUL評価、休息/お手入れ、定性的疲労、毎ターン判断、元気不足時回復、世界/場のお手入れ範囲、移行不要、通常画面/利用量/診断ファイル優先）により採用。内部容量・回復率・疲労境界は暫定値。優先度P1/Phase4.5は登録上の提案。具体的な実装契約・要求/AC/ADRは後続設計で決定し、登録のみを実LLM試験や無関係な機能の実装許可にしない。

### 現在の実装状況

Phase A/BとC0〜C5の許可された製品実装・機械検証はPR58通常merge60af83e/main回帰/専用worktree cleanupまで完了。通常App/Power/InspectorはG2、WORLD/SOUL確定後不変、独立World token予算/E/5段階持続力/3活気/個別判断と発言権抽選/原子回復/care/利用量・alert・CSV/Unknown・新ID復旧・Native超過承認を接続し、旧固定予算/金額core/schema/旧Native経路を撤去した。C5の限定DEVファイル/500正常Native Fake/ログ障害不変性/Debug・Release性能/Alpha計画も統合済み。生成品質・自然な生活リズムは未検証のため、項目全体は採用/検証中を維持する。実LLM/有料API0。

### 実装・検証の根拠

[C5の全65CI/main回帰/cleanup](../verification/resource-diagnostics/CI_RESULTS.json)と[実行記録](../verification/resource-diagnostics/RUN_RESULTS.md)。CI a8bbd28、文書のみ最終e532563、通常merge60af83e。main Rust444/ignored21・UI44・文書238・退役33・台帳12・ambient4成功、93成果物hashを保全し専用worktree/branchを通常削除。独立第三者レビュー未実施、自己レビュー。

### 残作業・未検証事項

この依頼で許可されたA/B/C0〜C5の製品実装・機械検証・全PR統合/main回帰/専用worktree cleanupに残作業なし。実LLMのAlpha品質、自然な生活リズム、暫定容量/回復率の妥当性、全OS/配布GUIは未検証。[有限Alpha計画](../verification/resource-diagnostics/ALPHA_PLAN.md)の実行は別の明示許可/有限予算と提供状況/metadata料金等の確認が必要。製品完了とAlpha品質を別判定し、無許可の実APIを実行しない。

### 更新履歴

2026-12-02 C5統合完了: 採否は採用を維持、対応状況は検証中。PR58通常merge60af83e・全65CI/main回帰/cleanupを確認して現在値を更新。統合前の現在欄/根拠/残作業は[履歴](IMPROVEMENT_BACKLOG_HISTORY_C5.md#premerge-imp-043)へ保全し、全DEV完成/実LLM品質と区別した。

2026-12-02 C5: 採用範囲を維持し、対応状況を検証中として限定実装/局所検証・最終CI前・未統合を区別した。変更前の現在欄/根拠/残作業/採用理由は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_C5.md#imp-043)へ保全。全DEV/実LLM品質を完了にしない。

PR57統合: 製品bb7230bの全48項目成功、文書のみ最終a513138を通常merge cfbe627。同tree mainのRust440/ignored21/UI44/文書232/退役境界33/台帳12/ambient4・通常cleanup成功。全48+browser24+main3ログをhash保全した。C4統合完了、C5へ継続し採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR57標準CI: 製品headbb7230bの全48項目成功（Rust440/ignored21/UI44/Native207、固定TLS12、通常/Inspector Debug・Release、画面12）。Unknown/独立精算/通信隔離を保ってNative超過確認と明示承認を通常画面へ接続。通常merge/main回帰/cleanupを最終確認しC5へ継続する。採否/対応状況は維持。[証跡](../verification/resource-overrun-review/CI_RESULTS.json)。

PR56統合: 最終9ea096aを通常merge58770a0、main Rust429/ignored21/UI41/文書231/退役境界33/台帳12/ambient4成功。全48+browser20+main3ログhash保全と通常cleanup完了。採否/対応状況は維持し、C4超過承認UI/C5へ継続。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

PR56標準CI: 製品465ce16574b58625bb37ff3909738510f58af8f9で全48項目が成功（Rust429/Native196/ignored21、UI41、TLS12、通常/DEV Debug/Release）。192退役ケースを元44 Git blobと照合。最終文書追補・通常merge/main回帰/cleanupとC4残部/C5は継続し、採否/対応状況は維持。[証跡](../verification/resource-financial-core-retirement/CI_RESULTS.json)。

2026-12-03 PR56 draft: 旧core/domain/SQL/schema残部を後継安全性の移植後に整理。現在の台帳・Unknown・通信保護を維持し192ケースを個別記録。標準CI/merge/main回帰/cleanup・超過承認UI・C5は未完了。

2026-12-03 C4b-4統合: PR55を通常merge b506bd3。全48 CIの製品コード6c2bf61と最終文書追補73a663aの製品同一性を確認し、同tree mainのRust611/UI41・文書229/退役境界21/台帳12/ambient4が成功。生ログ48+main3・ブラウザー20のhashを保全して専用worktree/local branchを通常削除した。旧財務/domain/schema残部・超過承認・C5は未完了。状態は043/031が採用/実装中、026が採用/一部実装済みを維持。[証跡](../verification/resource-core-retirement/CI_RESULTS.json)。

2026-12-03 現在欄の再照合: マージ済みG2製品切替とC4の実績・残作業へ現在欄/根拠を更新。採否/対応状況は変更しない。修正前の現在欄全文は[履歴専用保存](IMPROVEMENT_BACKLOG_HISTORY_2026-12-03.md#imp-043)へ保全した。

2026-12-02 C3b-2登録/招待: G2隔離基盤の自動参加を、現行Alphaと同じ別招待へ整合。Q52の将来の既定設定は未決のまま。サンプル/登録/renameと明示招待を検証し、全Rust708/ignored26・固定TLS11件/131 HTTP・Clippyが成功。製品入口/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2 Dormant/更新: PR45 draftでidle予算編集・Native入力変更時の再評価と明示手動更新を接続。既存intentだけを維持し、Pausedを開始しない。手動更新後も旧H549と通常guard閉鎖を確認。最新Native lib250/ignored26、固定TLS11件/131 HTTP、Clippyが成功。公開管理/製品入口・全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2 metadata: PR45 draftで固定モデル一覧GETを同じ停止中backendへ接続。LLM実行/能力契約の自動承認なし。取得claim/outcomeを分離し、未承認/応答喪失/不正情報/記録障害と同ID再送0を追加localhost2件/4 HTTPで確認、Clippy成功。製品入口/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2経路/中断: PR45 draftでNative経路確認を単一leaseへ接続。操作開始epochにより、登録事前確認中の電源/Pause後に送信を開き直すRedを修正した。Native lib245/ignored26、全resource固定TLS11件/131 HTTP、Clippyが成功。製品入口切替・全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-2継続: [PR45](https://github.com/mikoto2000/Mederium/pull/45) draftで登録確認から一回の評価・公開DTO・停止中設定/確認を局所検証。旧Unknown隔離解除後の新usage超過は違反revision別に隔離し、記録障害でもNative送信を閉じるRed→Green修正。Native lib240/ignored26、対象integration6、全resource固定TLS11件/131 HTTPとClippyが成功。[記録](../verification/resource-app-cutover/RUN_RESULTS.md)。製品入口切替/全CI・C4/C5は未完了で採用/実装中を維持。

2026-12-02 C3b-1統合: PR43通常merge2a74927。head56ac30bの全52 CI（流用0、Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）と同tree main Rust688/UI80・境界/資料/台帳が成功。自己レビューで時計の二重観測をRed→Green修正。製品切替C3b-2・C4/C5は未完了。採用/実装中を維持する。

2026-12-02 C3b細分化: 依頼3節に従い、PR43をC3b-1有限Memory/単一Driver統合として標準CIへ進める。確認/承認通信0・再起動receiptのみ・1025記録端点・生成1での途中段階保全・固定TLS lease/care境界を局所確認。登録/公開DTO/必要UIとApp/Power/Inspectorの原子的切替はC3b-2の別PRへ継続し、C4/C5も残す。要件・採用/実装中・実API別許可は維持。


2026-12-02 C3b有限workflow: PR43で明示復旧のhead確定と中断/再承認を局所確認。desktop lib232/ignored24、全resource固定TLS9件/119 HTTPとClippy/資料・境界・台帳が成功。通常World guardは閉じたまま。Driver/製品入口切替とC4/C5・最新52 CI/統合は未完了。採用/実装中を維持する。


2026-12-02 C3b継続: PR43で有限Memory承認と新予約まで局所検証。desktop lib229/ignored23、追加固定TLS2件/5 HTTP、Native Clippy/資料・境界が成功。全52 CI/merge/製品入口/長時間評価は未完了。採否「採用」・対応状況「実装中」は変更しない。


2026-12-01: ユーザーの設計合意を台帳へ登録。採用/未着手。IMP-031の採用と統合、IMP-028の後継、IMP-006/007/032との関連を明記。要求/AC/ADR改訂や実装は未実施。

2026-12-01 C0: 採否は採用を維持、対応を設計済みへ。登録/採用/実装許可は依頼正本、今回の実績は詳細設計のみ。cohort予約/Unknown/回復atomic/kind Keep/新世代/DEV分離を確定し、重大未決なしでC1へ進む。

2026-12-01 C1着手: 採用を維持し実装中へ。新resource domainは隔離・無依存、usage7/world7とClippyを確認。未マージの部分実装であり新製品完成や実品質を意味しない。[C1記録](../verification/world-token-budget/RUN_RESULTS.md)。

2026-12-01 C1会計追補: 採否/対応状況は採用/実装中を維持。上記19件+23件+38件の局所実績を追加し、数量証拠・超過review・有限復旧/接続確認の実装範囲と残工程を分離。旧起動経路を有効な新製品として扱わず、実LLMは未実行。

2026-12-01 C1自己レビュー追補: head71776beの標準local CI48件成功後、空のschema識別表がある外国DBの拒否不足を追加Redで検出・修正。SQL source不一致/未知の将来版の保持、upgrade途中失敗の全rollbackも加えて初期化・期間27件。最新headの標準CI再検証とmain統合は残工程として維持。

2026-12-01 C1統合: 採否/対応状況は採用/実装中を維持。追加拒否試験後の最新head141499eで48項目すべてを再実行し成功。PR37通常merge0b76876と同treeのmainでRust561/UI80/境界/文書/台帳12件を再確認。C1記録/cleanupとC2〜C5は残工程であり、新製品全体や実品質の完了へ読み替えない。

2026-12-01 C2着手: C1記録PR38を通常merge06488ee、main文書回帰・専用worktree/ローカル2branch削除まで完了。採用/実装中を維持し、C2専用worktreeで純domainの固定容量/元気予約・精算/定性的疲労を5件Red→Green。[C2記録](../verification/energy-system/RUN_RESULTS.md)。stamina/回復・care/native統合は未完了で、製品実行入口は旧のまま。

2026-12-01 C2継続: IMP-043の採用/実装中を維持。持続力candidateと事実の保存、固定容量/二重補充禁止、元気口座、care受理対象固定、活気を隔離実装。[PR39](https://github.com/mikoto2000/Mederium/pull/39)と[C2記録](../verification/energy-system/RUN_RESULTS.md)に証拠を追記。標準CI/統合は未完了、C3〜C5と実品質の完了へ読み替えない。

2026-12-01 C2統合: 採用/実装中を維持。自己レビューの再試行revision不足を追加Redで修正後、headad202b2の全標準48項目を再実行し成功（流用0）。PR39通常merge5063764と同一treeのmainでRust598/UI80/境界/docs/台帳12件が成功。[C2 CI manifest](../verification/energy-system/CI_RESULTS.json)と検証記録を正本とし、C3〜C5/実品質は残す。記録追補/cleanupは別記。

2026-12-01 C3着手: C2記録PR40通常mergef04e72eとmain文書回帰、専用worktree/所有2branchの削除まで完了。採用/実装中を維持。C3専用worktreeで厳密重み4/乱数2/新engine7/G2保存3/起動復旧2件が局所Green。[C3記録](../verification/resource-turn-integration/RUN_RESULTS.md)。製品入口/Native安全結合・正常commit/回復・C4〜C5は未完了。

2026-12-02 C3細分化: C3a内部基盤とC3b製品入口切替を分割。受入要件や実APIの別許可は変更せず、互換機能を追加しない。局所証拠は[C3a記録](../verification/resource-turn-integration/RUN_RESULTS.md)、残作業は[計画](../development/ENERGY_WORLD_TOKENS_PLAN.md)。C3aをC3全体/IMP-043完了と扱わない。

2026-12-02 C3a統合: PR41通常merge81e6606。head a5c4b46の標準52項目すべてと同一tree main Rust667/UI80/境界/docs/台帳が成功。新依存・実APIなし。採用/実装中を維持し、C3b/C4/C5を残す。

C3a統合前の現在値記録（履歴として保全、上記現在値を優先）:

2026-12-02現在: C3a内部基盤は専用PR41で43断面まで結合し、Native cohort/finite Memory/原子turn/単一Driver/管理・care境界/別probe/新ID Stamina再試行を局所検証済み。最新全52 CI/自己レビュー/merge/main回帰は未完了。製品入口は旧方式のまま。依頼が認める細分化でC3bへNative Memory復旧・登録時評価/公開DTO/必要UIとApp/InspectorのG2切替を残し、C4/C5も未完了。採用/実装中を維持する。

C0で[確定契約](../design/ENERGY_WORLD_TOKENS.md)、[全影響分類](../development/ENERGY_WORLD_TOKENS_IMPACT.md)、[C1〜C5計画](../development/ENERGY_WORLD_TOKENS_PLAN.md)、[受入試験表](../quality/ENERGY_WORLD_TOKENS_TEST_PLAN.md)を設計済み。製品の元気/予算は基点main e50fd35の旧方式で未切替。C1専用worktreeで純domain usage8/world7/model4、隔離SQLiteの設定/期間/時計・初期化27件、実行台帳38件を確認。原子cohort、immutable intent/claim、独立した通信/結果/usage、事実保存後の口座別精算/数量追記、Unknown保持、超過全量/修正契約review、有限一回の新ID復旧と独立接続確認を実装。head141499eの標準local CI48件と通常merge0b76876/main回帰は完了。隔離実装であり、Energy口座・新gateway/G2起動・通常UIは未接続。C1の記録/後片付けの実施結果は[PR38](https://github.com/mikoto2000/Mederium/pull/38)を参照。Aの計測とBの不変SOULは完了し利用可能。 C2専用worktreeでは純domain元気6件・行動/回復6件とstamina-v1契約5件・decision-v4契約4件が局所Green。持続力の一回永続確定、World+Energy原子予約/独立精算、有限新ID復旧、受理時対象固定のcare/活気保存を隔離実装し、保存12件/会計42件が局所Green。最新headad202b2の標準local CI48項目とPR39通常merge5063764/main598件・UI80件回帰は完了。記録追補/cleanupを進め、正常turn回復/安全境界と製品結合はC3。

<a id="imp-044"></a>

2026-12-02 C3b-2原子的切替: [PR45](https://github.com/mikoto2000/Mederium/pull/45)で通常App/30コマンド/ResourceApp/Powerとreadonly InspectorをG2へ接続。旧金銭・Requests・Mock/stepのIPCを廃止。実registry3件・Inspector2件・無通信fixture2件・有限計画3件が成功し、Debug WryのダミーOS鍵削除、G2 OS Bearer→固定localhost TLS、所有HWNDの通知と破棄を確認。計測区間を新経路へ接続した。現時点では全標準CI・Release Wry・マージ/main回帰は後続で、C4/C5を含む完了とは扱わない。採用/実装中を維持し、実LLM品質と実スリープは未検証。[断面22](../verification/resource-app-cutover/RUN_RESULTS.md)。

2026-12-02 C3b-2統合: [PR45](https://github.com/mikoto2000/Mederium/pull/45)をhead ad01b56指定で通常merge c999e96。App/Power/readonly Inspector/30コマンド/通常ResourceAppをG2へ原子的に切替済み。全52 CI（流用0、Rust717/ignored28、UI101、resource TLS12件/143 HTTP・Native5件）と同tree mainのRust717/UI101・資料/台帳が成功。実Wry Debug/Releaseのダミー鍵削除、G2 OS Bearer→固定TLS、所有HWND合成通知も成功。旧DBの互換処理/移行、実LLM/有料APIはない。[検証・main回帰](../verification/resource-app-cutover/RUN_RESULTS.md)・[manifest](../verification/resource-app-cutover/CI_RESULTS.json)。C4の活気/alert/usage/CSV/旧内部撤去とC5は継続し、一覧/詳細とも採用・実装中を維持する。実モデル品質/実tokenizer/実OSスリープの検証済みとは扱わない。

2026-12-02 C4断面1: C3b-2のPR45/46・main回帰・cleanup後、専用worktreeで活気3段階を通常設定へ接続した。単一lease/原子的receipt/同値保存でrevision維持/無料付与や自動開始なしを確認。資源設定3件・実registry3件・UI103件・Native全targets Clippyとbuildが成功。[局所記録](../verification/resource-operations-ui/RUN_RESULTS.md)。C4の通知/任意期間usage/CSV/旧撤去・最新全CIとC5は未完了、採用・実装中を維持する。実LLM/有料APIなし。

2026-12-02 C4断面2: [PR47](https://github.com/mikoto2000/Mederium/pull/47) draftで世界予算の永続残量通知を通常画面へ接続。実際のcap/閾値/有効設定変更だけで再armし、同値/周期編集・再起動・確認済みで重複しない。通知障害で実行意図/会計を失わず、巨大な期間別保留の表示集計もRed→Green修正した。Native全lib272/ignored28、実registry3・Inspector2・UI106・全Native/検証targets Clippy成功。[局所記録](../verification/resource-operations-ui/RUN_RESULTS.md)。通常観察UI/任意期間usage/CSV/旧撤去・最新全CIとC5は継続し、採用・実装中を維持する。実LLM/有料APIなし。

2026-12-02 C4断面3: PR47 draftで正常沈黙の公開欠落と余分な話者情報のRedを修正し、既存の連続正常沈黙集約をG2観察へ戻した。観察/管理のお手入れを一操作にし、世界の休眠・残量・予算設定導線とモデル準備の具体的修正案内を追加。公開projection3・UI108・Native/検証targets Clippyと実ResourceAppの標準/狭幅6操作ケースが成功。[記録](../verification/resource-operations-ui/RUN_RESULTS.md)。利用量/CSV/旧撤去・最新全CIとC5は継続し、採用・実装中を維持する。実LLM/有料APIなし。

2026-12-02 C4断面4: 通知の閾値判定を純粋なTokenBudgetへ集約し、Tauri/SQLite/時計から分離。domain世界予算8件・Native通知6件・domain Clippyが成功。保存/重複防止と通常表示は変更しない。[記録](../verification/resource-operations-ui/RUN_RESULTS.md)。利用量/CSV/旧撤去・全統合CIとC5は継続、採用・実装中を維持する。

2026-12-02 C4断面5: 生成前の入力計数にも世界・期間・利用区分をtransaction内で固定。帰属保存障害時のrollbackを含む2件、固定localhost TLS12件、Native Clippy成功。旧DB互換は追加しない。利用量検索/CSVは継続し、採用・実装中を維持する。[記録](../verification/resource-operations-ui/RUN_RESULTS.md)。

2026-12-02 C4断面6: 世界/UTC半開期間/接続・モデルの利用量検索と通常CSVを接続。未確定/通信種別/接続確認/判明分小計を分離し、要求時ID・名称を保持。Native利用量4件・保存port2件、UI110件・build、ブラウザー8件・Native Clippy成功。保存先はOS選択、renderer path拒否、CSV数式対策と情報allowlistを確認。全統合CI/旧撤去/C5は継続し、採用・実装中を維持する。[記録](../verification/resource-operations-ui/RUN_RESULTS.md)。

2026-12-02 C4断面7/分割: Known usageだけを使う精算復旧を通常入口へ接続。世界/元気の独立receiptとUnknownを保全し、quantity入力やHTTP再送なし。会計45件・Native排他/停止/電源1件・UI112件成功。C4a（PR47）を通常UI/運用、C4bを旧内部撤去へ細分化し、各worktreeで統合/回帰/cleanupを行う。C4全体/C5の残作業を維持し、採用・実装中のまま。[計画](../development/ENERGY_WORLD_TOKENS_PLAN.md)・[記録](../verification/resource-operations-ui/RUN_RESULTS.md)。

2026-12-02 C4a統合: PR47を通常merge860db2e。最新head8cc2dc6の標準53項目が成功し、Rust735/UI112・Native281/Inspector Debug/Release・固定localhost・資料/台帳・境界を検証。同tree mainもRust735/UI112・構造/文書/台帳12/ambient4成功。独立レビューなし、hosted停止によるローカルCI/自己レビュー代替を明記し、53ログhashを[manifest](../verification/resource-operations-ui/CI_RESULTS.json)へ保存。旧内部撤去/残る復旧導線・C5と実品質確認を残し、採用・実装中を維持する。

2026-12-02 C4b着手: C4aのsource/記録worktreeを通常cleanupし、専用codex/resource-retirementへ移行。G2のprofile lookup/ready定数を旧料金/旧HTTP層から切離し、境界2件のRed→Green・能力2件・binding5件・Native Clippy成功。安全試験の対応を[記録](../verification/resource-retirement/RUN_RESULTS.md)し、旧層撤去とC5を継続する。採用・実装中を維持し、互換/移行や実API利用は追加しない。

2026-12-02 C4b断面2: 旧UI撤去前にG2へ画像編集/サンプル編集の欠落とscroll競合を検出して修正。通常の通知有効/閾値設定も接続し、全UI114件・実画面10ケースが成功。旧証拠は撤去前commitのリンクで保全する。C4b全統合とC5は継続、採用・実装中を維持する。[記録](../verification/resource-retirement/RUN_RESULTS.md)。

2026-12-02 C4b断面3: G2/Inspectorから到達しない旧UI19 moduleと旧方式専用73試験を撤去。icon/沈黙の必要回帰はG2へ移し、現行41件・実画面10ケース・到達性3件・2 frontend build/分離が成功。過去の114/53項目の実績と現在の対象を区別し、現行標準は49項目。旧Rust/schema撤去・全統合・C5を残し採用・実装中を維持する。[記録](../verification/resource-retirement/RUN_RESULTS.md)。

2026-12-02 C4b断面4/5: Powerの旧Actor依存を分離し、対応表とG2の電源/停止/排他/会計/記憶の証拠を確認して旧Actor13 sourceを撤去。境界5件、Power unit2/所有HWND1、Native230/ignored22・全Native targets Clippy成功。共有storage全体の置換は行わず、旧Callerだけの補助関数を整理し、過去証拠は固定リンクへ保全した。旧会計/Memoryの残り・全統合・C5を残し、採用・実装中を維持する。[記録](../verification/resource-retirement/RUN_RESULTS.md)。

2026-12-02 C4b断面6/7: 世界tokenの利用可能量/確定超過/保留不足を区別し、Native計算の消費率を表示。投影/通知7件・UI41件・実画面10ケース成功。旧NativeGatewayを対応表の確認後に撤去し、現行NoNetworkと固定TLS12件・Native Clippy成功。PR49をC4b-1として統合し、共有storage/Memory/旧financial graph・超過承認・C5は次の断面へ残す。採用・実装中を維持する。[記録](../verification/resource-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-1統合: PR49を通常merge ed91f2e。最終head dbb2820の標準48項目が成功（Rust678/UI41、Native230、固定TLS12、通常/Inspector Debug/Release）。同tree mainのRust678/UI41・構造/文書/撤去境界6/台帳12/ambient4成功、source worktree/branchを通常cleanupし、全CIログhashと自己レビュー/独立レビュー未実施を[記録](../verification/resource-retirement/RUN_RESULTS.md)。旧会計/shared Memory/schema・Native超過承認・C5を残し、採用・実装中を維持する。

2026-12-02 C4b-2断面1: 記録PR50/main回帰・両worktree通常cleanup後、専用worktreeでG2の設定変更受付を旧金融commandから分離。先にG2へ移した重要回帰5件、依存境界Red→Green7件、管理/不変定義integration20件、既存G2管理2件・Native Clippy成功。元要求fingerprint/両revision/未反映SOUL固定/独立反映を維持する。旧会計/Memory等と全統合・C5を残し、採用・実装中を維持する。[記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-2断面2: 金融定義に置かれた共有の停止確認を、同じSQL/判定のままstorage境界へ分離。G2の28組合せと読取り専用を確認し、境界8件・全headless lib225/ignored21・Native registry3・Native Clippy成功。既存lease/電源/Unknown等を緩めず、旧storage全体やschemaを変更しない。残る旧会計/Memory・全統合・C5を維持し、採用・実装中のまま。[記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-2断面3: 本人経験の許可リスト/公開DTO/theme・receiptを旧turn adapterから分離。G2の5箇所の依存Redを解消し、境界9件・G2 turn7/管理5・payload3/player3・Native Clippy成功。通常の旧確率参加/固定元気/Mock口座を戻さず、旧金融/Memoryの残りと全統合・C5を継続する。採用・実装中を維持する。[記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-2断面4: Memoryの入力2 builderと要求型を、旧Native会計/Gatewayから独立した共有境界へ移動。依存Red→Green10件・現行Memory/有限復旧7件・payload3・Engine21・Native Clippy成功。本文と型定義の移動前一致を確認し、追加通信なし。PR51は共有境界までで統合し、旧金融/Memory/schema撤去・Native超過承認・C5を次へ残す。採用・実装中を維持する。[記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-2統合: PR51を通常merge82f7d72。最終head59a092eの標準48項目が成功（Rust684/UI41、Native231、固定TLS12、通常/Inspector Debug/Release）。同tree mainのRust684/UI41・構造/文書224/依存境界10/台帳12/ambient4も成功し、source worktree/branchを通常cleanupした。全ログhash/自己レビューと独立レビュー未実施を[記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。旧金融/adapter/schema・Native超過承認・C5を残し、採用・実装中を維持する。

2026-12-02 C4b-3断面1: 記録PR52/main回帰・両worktree通常cleanup後、専用worktreeで現行G2の記憶保全を確認。head更新失敗後もKnown精算/原文/受信candidate/旧headを保全し、実DBのreopenと明示fixture再開で追加生成0/計数0の確定を検証した。新規保全1件・Native Clippy成功。旧内部撤去・残る保全対応・全統合・Native超過承認・C5は継続し、採用・実装中を維持する。[記録](../verification/resource-memory-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-3追加承認: PR53の旧金融Native binding/receipt/会計修復/Memory nativeと専用試験の撤去を依頼者が明示承認。共通通信保護10ファイルのhash一致と、原文coverage/要約参照2件・head失敗/reopen1件を確認した。旧UIの未使用金額投影も撤去。IMP-043/026/031の採用・実装中を維持し、旧金融残部/Native超過承認/C5と、PR53の全CI/通常merge/main回帰/cleanupは現在進行中。[対応表](../verification/resource-memory-retirement/NATIVE_BINDING_MAPPING.md)。

2026-12-02 C4b-3統合: PR53を通常merge2c2dbfb。head632ca63の標準CI48/48（Rust628/UI41/Native196、固定TLS12、通常/Inspector Debug・Release）、同tree mainのRust628/UI41/構造・文書226/退役境界13/台帳12/ambient4が成功。共通通信保護を維持して承認範囲の旧Native会計経路を撤去し、旧専用59試験と新G2保全3件を区別した。採否は3件とも採用を維持し、対応状況はIMP-043/031が実装中、IMP-026が一部実装済みのまま。残る旧財務/共有Memory/旧schema、超過承認、C5を残作業として維持する。[検証と証跡](../verification/resource-memory-retirement/RUN_RESULTS.md)。

2026-12-02 台帳記録の訂正: PR53追加承認の履歴をIMP-047末尾から本項へ移し、本文を保全した。同履歴の「IMP-043/026/031の採用・実装中」は一括表現で不正確だった。現在値は一覧/詳細のとおり、採否は3件とも採用、対応状況は043/031が実装中、026が一部実装済み。今回も正式完了への変更はしない。関連PRとC4の対応フェーズを更新した。

2026-12-02 C4b-4着手: 依頼者の残作業継続指示により、現行G2へMemory保全6試験を移植。保存sourceの読込上限超過時に明示再評価のreviewも開けない不足をRedで確認し、古い本文を採用しないReevaluateだけmetadata照合へ修正した。Continueの上限/本文hash・停止/時計/予算/承認・旧原文/Unknown保持は維持。6件と既存有限復旧12件・Native Clippy成功。採用/実装中を維持し、旧層撤去と全統合/C5は未完了。[対応と検証](../verification/resource-core-retirement/RUN_RESULTS.md)。

2026-12-03 C4b-4 PR55の進捗: 共有Memoryの旧金額復旧/Mock入口/旧会計fallbackを撤去し、現行G2の巨大source再評価と欠損frontier保全を検証した。経路承認6試験と資格情報14試験をG2へ移し、旧入口の未使用をNativeコンパイルで確認してから単独撤去。共有HTTP/lease/取消/Unknown保全を維持し、library203 passed/21 ignored・Native/proof Clippy成功。残る旧財務/schema・超過承認・C5と全統合は未完了。IMP-043は採用/実装中、IMP-026/031の状態は変更しない。[局所記録](../verification/resource-core-retirement/RUN_RESULTS.md)。

2026-12-02 C4b-6: [PR57](https://github.com/mikoto2000/Mederium/pull/57)でNativeの同一固定model/改訂token契約から超過確認を作成し、停止/lease/Power/時計/source照合とack/receiptを原子的に実施する通常導線を追加。Unknown/全口座精算・通信隔離を維持し、上限入力や自動送信/再開なし。Native7/Driver4/台帳45/UI44・実画面12ケース成功。全CI/通常merge/main回帰/cleanup、C5診断/長時間/性能は残るため、採否と対応状況を維持する。[検証](../verification/resource-overrun-review/RUN_RESULTS.md)。

2026-12-03後続仕様合意: [IMP-048](#imp-048)が世界トークン予算の事前上界証明・予約・超過承認/復旧を置換する。累積計上量が上限未満なら送信し、結果による超過は許容、到達後の新規送信を世界全体で停止。接続先/モデル別の計上対象設定を追加。従来の元気消費/自律回復/持続力/活気/行動・世界休眠と再開・利用量記録は維持する。元気の送信gateにも厳密なtoken上界証明を要求しない後継契約を検討し、元気システム自体を再設計しない。旧予約等の記述と実装実績は履歴であり、新仕様の完成証拠ではない。採用/検証中を維持。

## IMP-044 WORLD.md・SOUL.mdの登録確定後の不変化

- 分類: SPEC
- 発生元: 2026-12-01ユーザー合意
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Phase B
- 関連要求: R01
- 関連受け入れ条件: AC73〜76
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-032](#imp-032)
- 関連ADR: ADR0019
- 関連Issue: なし
- 関連PR: [#34](https://github.com/mikoto2000/Mederium/pull/34)（実装・通常マージ済み）

### 背景・問題

初期要求R01ではWORLD/PLACE/SOULの登録・編集を許容している。住人の基本設定や世界の成り立ちを後から変更すると、蓄積された経験やSOUL由来の持続力評価との整合性が崩れ得る。観察者として住人の人生を尊重する方針に合わせて変更する。

### 改善案

WORLD.mdは世界の登録確定後、SOUL.mdは住人の登録確定後に不変とし、閲覧のみ可能にする。登録確定前のdraftは編集可能。PLACE.mdは引き続き編集可能。名前・アイコン・LLM接続設定等の管理情報の変更は許容し、MEMORY/現在行動/元気は従来どおり動的に変化する。SOUL由来の持続力評価は正常確定後固定（IMP-043）。別の基本設定が必要なら新規の世界/住人として作成する。UIだけでなくnative/backendの更新入口・取込・保存等でも不変性を保証し、将来のexport/importで定義を保持する。旧データ移行不要・新DB開始とするが、既存ファイルの自動削除は行わない。

### 採否・判断根拠

2026-12-01ユーザー「WORLD.md・SOUL.mdの編集禁止、採用しましょう」により採用。初期仕様を置換する後続変更であり、PLACEまで編集禁止とする指示ではない。優先度P1/Phase4.5は登録上の提案。

### 現在の実装状況

main c9c88fcでdomain/queue/共通保存/SQLiteの本文差替え拒否、登録後閲覧専用UI、サンプル登録前確認・修正を統合。PLACE/管理情報編集、履歴/個別経験/MemoryHead/現在行動の保持、file再起動を検証。Windows Alphaの採用範囲で完了。

### 実装・検証の根拠

[契約](../design/IMMUTABLE_DEFINITIONS.md)、[実行記録](../verification/immutable-definitions/RUN_RESULTS.md)、R01/AC73〜76/ADR0019。初期commit b50412aの登録後編集部分を今回置換。短いRed/Greenと実IPC/UI/native試験に加え、同head3b89ddfで全48工程成功、main c9c88fcでRust全回帰/UI80件/境界/文書に成功。CI manifestと未検証を実行記録へ記載。

### 残作業・未検証事項

今回範囲の残ACなし。ファイル取込/ZIPランタイム、別OS/実GUI、SOUL評価実装・品質は未実施であり今回完了に含めない。評価実装はC2の別範囲。追補記録統合と後片付けの実結果は追補PR/root作業記録で確認。

### 更新履歴

2026-12-01: ユーザーの明示採用により登録。採用/未着手。IMP-043の持続力評価と連携し、独立した仕様変更として追跡。

2026-12-01 Phase B着手: Aのmain15644fbから専用worktree。採否は採用を維持、対応を実装中へ。新しい定義本文は登録前に確認・修正可能、登録後は固定。

2026-12-01 Phase B受入: PR34を通常マージ、main c9c88fcの回帰と同一treeを確認。採否は採用を維持し、対応を完了へ。R01/AC73〜76/ADR0019。固定SOULの提供と、後続C2の評価実装・実品質を区別する。

<a id="imp-045"></a>

## IMP-045 発話本文への話者名の混入防止

- 分類: QUALITY/UX
- 発生元: 2026-12-01ユーザー不具合報告
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R03/R10/R11
- 関連受け入れ条件: AC67
- 関連する改善項目: [IMP-039](#imp-039)
- 関連ADR: [ADR0009](../adr/0009-platform-independence.md)（既存のドメイン分離）
- 関連Issue: [#404](https://github.com/mikoto2000/Mederium/issues/404)（現行実績・残作業の棚卸し）
- 関連PR: [#30](https://github.com/mikoto2000/Mederium/pull/30)

### 背景・問題

利用者の観察画面で、話者名「シオン」の下の本文にも「シオン:」が混入。表示はspeaker/textを既に分離しているが、生成textへ名前が入る。

### 改善案

発話promptで話者ラベルを禁止し、engineで先頭の本人名＋colonだけを一度除去。公開/経験へ同じ本文を渡す。

### 採否・判断根拠

2026-12-01の「セリフの欄に名前が滲みだしている」という画面付き不具合報告に基づき、当該不具合の修正を採用・着手。実LLM品質全般やIMP-030の採否/範囲を変更しない。

### 現在の実装状況

PR #30 で先頭話者ラベルの保存前正規化を main `15cb77b` に統合。現行 `utterance-v6` でも名前ラベルを禁止し、当選者名と一致する先頭ラベルを一度除去して本文を再検査する。正規化した本文を公開と在席者の経験に使い、通常画面では話者名と本文を別々に表示する。

### 実装・検証の根拠

[PR #30 の統合・回帰](https://github.com/mikoto2000/Mederium/pull/30#issuecomment-7292505439)（当時のローカル42項目、main の engine 12・保存7・発話指示1・UI 72件など）、[現行 engine 試験](../../crates/mederium-engine/tests/resource_turn.rs)、[公開・経験保存](../../crates/mederium-desktop/src/generation2/turns.rs)、[通常観察の表示](../../ui/src/ResourceObserver.tsx)。 [当時の検証](../verification/dialogue-speaker/RUN_RESULTS.md) · [#404 の証拠](../verification/issue-404/RUN_RESULTS.md#imp-045)

### 残作業・未検証事項

修正版を本人が操作して表示を確認した記録は未確認。公開済みの修正版表示またはオフライン合成表示で、見出しの話者名が1回、本文の先頭に余分な同名ラベルがないことを確認する。補正前の出力・混入率と全OSは未確認。旧履歴の一括変更・装飾付きラベルや多話者の解析は別課題候補。

### 更新履歴

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#404](https://github.com/mikoto2000/Mederium/issues/404) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-12-01: ユーザー不具合報告から採用・修正着手。採否「採用」/対応状況「検証中」を独立記録。先頭の本人ラベルだけ除去し通常の呼びかけ/引用は保全する範囲を確定。

2027-01-02（#404）: [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の起票履歴を引き継ぎ、PR #30 の統合・回帰と現行の本文検証・通常表示を照合し、元の不具合報告と修正版の本人表示確認を区別。採用／検証中を維持。

<a id="imp-046"></a>

## IMP-046 接続確認成功後の活動方式の誤判定修正

- 分類: QUALITY/UX
- 発生元: 2026-12-01ユーザー不具合報告
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R08/R17/R22
- 関連受け入れ条件: AC68
- 関連する改善項目: [IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-032](#imp-032)
- 関連ADR: [ADR0017](../adr/0017-fact-scoped-model-confirmation.md)（期限停止と区別）
- 関連Issue: [#405](https://github.com/mikoto2000/Mederium/issues/405)（現行照合）、[#340](https://github.com/mikoto2000/Mederium/issues/340)（予算管理廃止と利用量）、[#376](https://github.com/mikoto2000/Mederium/issues/376)（世界非依存の確認）
- 関連PR: [#30](https://github.com/mikoto2000/Mederium/pull/30)（当時の統合・回帰）、[#56](https://github.com/mikoto2000/Mederium/pull/56)（旧方式表示の退役）、[#348](https://github.com/mikoto2000/Mederium/pull/348)、[#396](https://github.com/mikoto2000/Mederium/pull/396)、[#407](https://github.com/mikoto2000/Mederium/pull/407)（#405への紐付け）

### 背景・問題

ユーザーから接続確認に成功しても黄色い案内を解除できず、token方式は確認できないとの報告。コードで方式証拠に通常Decision用4key検査を使い、接続確認用の有効な3key応答を不正扱いしてrequestsまでfalseにする回帰を確認した。

### 改善案

方式証拠をConnectionTest専用の閉じた3key検査に揃える。有効応答は回数方式を利用可能とし、未証明tokenの解放はしない。

### 採否・判断根拠

2026-12-01の画面付き解除不能の報告と成功後も残るとの確認に基づき、再現できた誤判定修正を採用・着手。同じ作業のPR #30で追跡。token方式の条件緩和や実API利用を含まない。

### 現在の実装状況

PR #30（`15cb77b`）は旧 ConnectionTest 専用3キー検査を統合し、合成 SQLite/localhost で方式保存・単回送信・再読込を確認した。C4b-5 の PR #56 で旧方式表示を退役した。基点 `658d352` で照合する現行の項目は、固定入力の応答、API形式の候補、能力の根拠と利用量の確定・保留。#340 で世界・観察仲間の予算管理を廃止し、#376 で世界・観察先を要求しない形式・応答確認と、世界非所属の記録参照を導入した。採用／検証中。

### 実装・検証の根拠

[#405 の証拠照合](../verification/issue-405/RUN_RESULTS.md)、[当時の検証記録](../verification/dialogue-speaker/RUN_RESULTS.md)、[PR #30 のマージ後報告](https://github.com/mikoto2000/Mederium/pull/30#issuecomment-7292505439)、[旧方式の証拠](https://github.com/mikoto2000/Mederium/blob/82bb6de005dfa7678f36203990c0498eb08790a5/crates/mederium-desktop/src/connection_methods.rs)、[旧Native接続回帰](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/connection_tests.rs)、[退役記録](../verification/resource-financial-core-retirement/RUN_RESULTS.md)、[#376 の合成検証](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)。

### 残作業・未検証事項

AC68 の旧方式に関する記述の履歴化は文書判断として残る。#340 のモデルフォームに残る旧予算表示、#376 の世界登録済み・観察先未選択での応答確認の実行結果は後続候補。世界切替の Native 試験で確認したのは保留中の API 形式確認の承認と照合までで、世界削除と切替後のモデル応答確認は同試験では未検証。実LLM・実利用者設定・実機操作・全OSは未確認。

### 更新履歴

2027-01-02: [#405 の現行照合](../verification/issue-405/RUN_RESULTS.md)。PR #30 の統合・main回帰を確認し、C4b-5で実施済みの旧方式退役と #340/#376 の後継範囲、実利用での未確認を反映。レビュー後に世界切替試験の確認範囲を訂正。採用／検証中を維持。

2027-01-02: 採用済み未完了項目の未起票棚卸しを実施。既存PR・関連Issueの実績を確認し、残作業・未確認範囲の整理を [#405](https://github.com/mikoto2000/Mederium/issues/405) に紐付けた。採否・対応状況は変更しない。起票は新規実装や実サービス実行の許可ではない。

2026-12-03 C4b-5後継整理: 旧現在欄は「connection_methodsの検査器を接続確認用に修正。通常SQLite回帰とlocalhostのnative成功/一回送信/metadata replay試験に方式保存のassertを追加しRed→Greenを確認。コード2fed5f6の全ローカルCI42項目成功。人間の実環境確認待ちのため検証中を維持。」、旧残作業欄は「最終統合/清掃はPR #30で追跡。利用者環境では再起動後に新しい明示接続確認が必要。token方式を確認できない自己管理接続は住人の活動予算をリクエスト回数に設定する。実LLM/人間の実機操作/全OSは未検証。」と記録していた。元の採否/対応状況は変更せず、後継G2のtoken専用契約と現在の範囲に現在欄を合わせ、旧sourceリンクを削除前SHAへ固定した。

2026-12-01: 接続成功後の解除不能のユーザー報告を追加調査し、新しい方式判定バグを登録・採用・修正着手。採否「採用」/対応状況「検証中」。IMP-045の発話修正も保持し、一つのPRで各IMPの根拠を分離。

2026-12-01検証追補（IMP-045/044）: コード2fed5f6で全ローカルCI42項目成功。通常UI72件、engine12件、保存7件、方式/gate回帰、native localhost、token証明matrixを含む。両項目の採否は採用、対応状況は人間の実環境確認待ちの検証中を維持。PR #30で統合/回帰/清掃を追跡。

<a id="imp-047"></a>

## IMP-047 連続する正常沈黙の観察表示集約

- 分類: UX
- 発生元: 2026-12-01ユーザー実装依頼
- 登録日: 2026-12-01
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R11/R16
- 関連受け入れ条件: AC69
- 関連する改善項目: [IMP-030](#imp-030)、[IMP-032](#imp-032)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)（既存の通常/DEV分離）
- 関連Issue: なし
- 関連PR: [#31](https://github.com/mikoto2000/Mederium/pull/31)

### 背景・問題

「場は静かだった。」が連続すると観察画面の会話履歴を占有する。ユーザーは現在の行動の導入と合わせて、正常沈黙のUI表示だけをまとめるよう依頼した。

### 改善案

隣接するSilenceRecordedをターン範囲付きの一行に集約し、継続時は終了ターンを更新。表示対象の公開イベントとターン欠落で区切る。再取得時も同じ履歴から再構成する。

### 採否・判断根拠

2026-12-01ユーザーの明示的な実装修正依頼を採用。UI表示のみを対象とし、IMP-030で保留中の沈黙入力除外は採用しない。公開履歴/個別記憶/LLM入力/経験ターン/DEV traceを保持する条件を守る。

### 現在の実装状況

React表示直前の純粋投影observationTimelineを追加。正常沈黙の一行化と範囲更新、任意公開イベント/欠落による区切りを実装。UIのRed→Greenを確認し、実ブラウザーの同じDOM行更新/再取得/再マウント/スクロール回帰を追加。コードd8db2a5で全ローカルCI42項目成功。UI76件・実画面5ケースも成功。人間の実環境確認待ちとして検証中を維持する。

### 実装・検証の根拠

[UI仕様](../ui/UI_SPECIFICATION.md)、[検証](../verification/silence-display/RUN_RESULTS.md)、[表示投影](../../ui/src/observationTimeline.ts)、[回帰](../../ui/tests/silenceDisplay.test.mjs)。

### 残作業・未検証事項

利用者の実履歴と全OSでの観察は未検証。通常画面の表示上の集約を受け入れ範囲とする。

### 更新履歴

2026-12-01: 依頼を採用・実装着手。表示集約のRed→Greenと実画面回帰を追加し、採否「採用」/対応状況「検証中」を独立記録。沈黙の内部イベント除外やLLM入力変更はしない。

2026-12-01検証追補（IMP-047）: コードd8db2a5の全ローカルCI42項目成功。表示76件、実画面5ケースで集約/同じ行の更新/公開イベント順序/再取得/再生成/閲覧位置を検証。時間枠不足の先行失敗を記録し、10秒の有限枠にした最新HEADで成功。採用/検証中を維持し、人間の実環境確認と区別する。

- 2026-12-19: main `f8b1c06` で採用範囲の検証を確認し、完了へ更新。UI単体で沈黙の連続・途切れ・異常・全履歴の順序と、Playwrightの観察ケースが通過。

- 2026-12-24: Issue #218 の別ブランチでページ境界をまたぐ正常沈黙の集約と、長い沈黙の読み進めを合成履歴で検証。 main 統合はレビュー後。 [関連検証](../verification/observation-paging/RUN_RESULTS.md)

<a id="imp-048"></a>

## IMP-048 通常版OpenAI互換API対応と世界トークン予算の事後計上・モデル別除外

- 分類: SPEC/FEATURE/QUALITY
- 発生元: 2026-12-03ユーザー不具合報告・後続仕様変更合意
- 登録日: 2026-12-03
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5（優先着手）
- 関連要求: R33（R17/R29〜32の該当部分を置換）
- 関連受け入れ条件: AC95〜100
- 関連する改善項目: [IMP-007](#imp-007)、[IMP-023](#imp-023)、[IMP-024](#imp-024)、[IMP-025](#imp-025)、[IMP-026](#imp-026)、[IMP-028](#imp-028)、[IMP-041](#imp-041)、[IMP-042](#imp-042)、[IMP-043](#imp-043)、[IMP-046](#imp-046)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)（ADR0020の該当範囲を置換）
- 関連Issue: なし
- 関連PR: [#60](https://github.com/mikoto2000/Mederium/pull/60)

### 背景・問題

利用者がローカルLLM（OpenAI互換API）でゲームを進行できないと報告。利用者提供のCodex報告では、認証なしLAN互換HTTPを模したテストで経路承認後も持続力評価前に停止し、Responses mockは持続力評価から正常沈黙まで通った。互換HTTPの発話までの検証は未達、実サーバー送信なし。未公開の専用branchのcommit cd16ef5に再現/対応案を残したとの報告があるが、GitHubから取得できず差分未確認。Windows資格情報テストのCredentialUnavailableも報告されており、別原因として区別する。

現行G2のENERGY_WORLD_TOKENS.mdでは凍結payloadに対する安全な入力上界とreasoningを含む総出力上限の証明を要求し、上限なし世界でも証明不能なら送信しない。旧回数方式廃止に伴い、この条件が通常版の汎用互換API利用を阻害する。金銭管理をユーザーへ委ねる方針に対して過剰な事前会計制約になっている。

### 改善案

#### 採用済みの製品仕様

- OpenAI互換API・ローカルLLMを通常版の正式な利用経路として扱う。認証なしの明示承認済みLAN接続も対象。専用のゲーム性評価モードやDEV限定の回避経路は作らない。
- 金銭管理は利用者が接続先サービスで行う。料金表/金銭上限/旧Requests方式は復活させない。
- 世界単位のトークン予算、日次/月次/自由（手動）、上限なし、残量アラート、休眠/再開を維持する。ただし送信可否は送信時点の累積予算計上量が設定上限未満かで判断する。次の要求が残量を超える見込みでも送信でき、応答後の計上で上限到達/超過したら以降の新規送信を禁止する。上限に等しい場合も禁止。厳密な実使用量の上限保証ではなく、上限到達後の新規送信禁止である。
- 送信前の予算予約/解除、予算目的の事前入力計数API必須、入力token上界の証明、reasoningを含む総出力上界の証明、上界違反専用の停止/承認/復旧を廃止する。上限なし世界も同様。通常推論を厳密なtoken計数能力の有無で拒否しない。元気側でも同じ厳密上界gateを残さない。コンテキスト調整等に必要な概算計数は別目的として維持できる。
- 並列処理は各新規送信の直前に最新の計上状態を確認する。上限到達前に送信済みの要求は予算理由でキャンセルせず完了・記録を許容し、複数要求分の超過も許容する。到達検知後は未送信の要求を送らない。上限超過分を切り捨てない。予算理由で未完了のターンを正常発話/沈黙/回復と捏造しない。
- 接続先・モデルの組み合わせごとに「世界のトークン予算に計上する」を追加。既定ON。OFFの場合も利用実績を記録し、元気消費は通常どおり行うが、世界予算には加算しない。ローカル/無料/定額を自動判定しない。変更は将来の送信に適用し、送信時設定を実行に固定して過去実績を遡及変更しない。
- 世界予算が上限に達したら、計上対象外モデルの住人を含む世界全体を休眠させる。計上対象外モデルを抜け道として送信しない。全モデルが対象外なら利用による予算消費はない（既存の計上量が上限に達している場合等を除く）。世界予算なしでも全モデルの利用量記録を維持する。
- 元気システムの目的/消費基準/持続力/定性的疲労/活気/回復/お手入れ/発言権の重み/個別判断を維持する。世界予算への計上除外は元気の消費除外ではない。事前予約への依存除去後の元気不足gateと一回の推論が残元気を超えた場合の扱いは詳細設計で確定する（元気残量の下限・回復の生存性、二重消費防止を検証）。
- 応答後にAPI報告usageを優先して使用量を記録し、取得できない場合は対応tokenizerまたはローカル推定を用いる。実測/推定/未確定を区別し、取得不能を0と偽らない。厳密な証明ができないことだけで停止しない。送信後応答消失等で使用量が不明の場合も事実を保持し、上界/予約由来の会計停止を再導入しない方針で、実用的な推定計上・後日訂正・重複防止の細則を設計する。結果消失の復旧/自動再送禁止と利用量不明の扱いは区別する。
- 通常UI/CSVでは全モデルの総利用量と世界予算計上量、計上対象設定・実測/推定/未確定の区別を適切に表示する。既存の世界/期間/接続先・モデル別、入力/出力/回数集計を維持。住人別・用途別はDEV。グラフ/金額換算/新規専用分析画面は不要。上限到達後に休眠し、送信済み要求による超過があり得る旨と料金はユーザー管理である旨を案内する。

#### 維持する安全性と実装上の留意

接続先の明示承認、認証/資格情報保護、経路検証、redirect/SSRF等の既存通信安全性、timeout、有限の並列数、入力サイズ/モデルcontextの実用的調整、最大出力指定（厳密総量証明は不要）、応答形式検証、同一executionの自動再送禁止、記憶/結果保全、永続化と二重計上防止、期間帰属、時計異常、明示停止/再起動の非自動開始、通常/DEV情報境界を維持する。予算予約専用の構造と、送信事実/lease/結果復旧/使用量台帳に必要な構造を混同して削除しない。

最新コードを調査して、旧上界契約/Native count/超過承認/予約schema・DTO・UI・テストの維持/簡素化/撤去を分類する。実装細則（使用量不明・期間をまたぐ送信・並列送信と計上の順序・ターン途中の休眠・元気不足/負残量・変更revision・新DB世代/既存履歴保全）は詳細設計で確定。既存ファイルを無断削除せず、現行G2データの互換/移行が必要かは今回の変更に対して別途明示する。過去の旧G1移行不要の合意を既存G2データの自動破棄許可に転用しない。

### 採否・判断根拠

2026-12-03ユーザーの「送信時点で越えてなければ送信可能、送信した結果超過したらそれはしょうがない」「モデルに『トークン計算に利用しない』」「世界全体の休眠が良い」との合意、および登録・Codex依頼の明示指示により採用。通常版での互換API利用を優先し、ゲーム性評価専用modeは採用しない。IMP-043の元気と世界予算の分離は維持し、事前予約等の契約のみ後継変更とする。P1/4.5優先着手は登録上の提案。実API試験の許可ではない。

### 現在の実装状況

[PR #60](https://github.com/mikoto2000/Mederium/pull/60) を通常マージし、製品の統合先は main `9c0fb51`。通常版の持続力評価・意思判断・発話と記憶要約を事後計上に切り替え、元気は確定残量が正なら送信できる。確定した世界の消費が上限に達すれば休眠し、実行意図と上限の条件がそろえば再開する。モデル別設定は送信の実行記録に固定し、利用実績、世界計上、元気、CSV、残量アラート、DEV 診断に反映する。

旧世界・元気の予約テーブル、旧上界違反専用の承認と復旧を稼働 DB と製品経路から撤去した。移行前の SQLite に旧監査データを保全し、既存の確定残高、送信・精算・推論結果、記憶、保存済み接続隔離を引き継ぐ。記憶のコンテキスト容量計測と明示的な接続確認は維持する。

### 実装・検証の根拠

[IMP-048 実行記録](../verification/imp-048/RUN_RESULTS.md)。

通常版の認証なし互換 HTTP モックで、持続力評価・意思判断・発話生成・公開履歴への保存を通過した。500 ターンの実行で記憶要約、事前計数 0 件、上限到達後の休眠を確認した。Responses の持続力評価は Fake 回帰で確認した。設計の参照先は [ADR0021](../adr/0021-postpaid-world-token-cap.md)、[ENERGY_WORLD_TOKENS](../design/ENERGY_WORLD_TOKENS.md)、[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)、[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。

### 残作業・未検証事項

承認された検証範囲は Fake とループバックの HTTP/TLS モック。実 LLM・利用者 LAN・有料 API での運用検証は別途明示承認が必要。既存の接続隔離の安全な確認手順は [LLM_INTEGRATION](../design/LLM_INTEGRATION.md#既存の接続隔離と世界予算) に記録した。

500ターンのループバック回帰で観測された TCP 接続確立のタイムアウトと、その追加調査は #329 で追跡する。 [#329 の検証記録](../verification/issue-329/RUN_RESULTS.md#500ターン合成-http)

### 更新履歴

2026-12-03: ユーザー合意を登録。採用/未着手。IMP-023/024/026/043に後継関係を追記。旧実装証跡・既存採否/対応状況を保持。製品コード・正式要求/ADR/AC・Issue/PRは今回未変更。

2026-12-03: 採用維持、設計中へ移行。最新mainと先行再現テストを照合し、R33 / AC95〜100 / ADR0021を追加。製品実装・全受け入れ条件の検証は継続。

2026-12-03: PR #60 をドラフト作成。応答変換のみ Red → Green を確認。設計中を維持し、通常版の送信・公開会話統合は未検証。

2026-12-03: 採用を維持し実装中へ更新。PR #60 で計上設定と使用量表示、送信直前の上限確認を追加。AC95〜100 の全体合格は未確認。

2026-12-03: 通常版の認証なし互換 HTTP モックと 500 ターンの検証実績を追加。旧契約の撤去、全体 CI、レビュー・マージは未完了。採用・実装中を維持。

2026-12-03: 旧上界違反の専用承認画面と IPC を撤去し、G2 移行で旧承認を別 DB に保全。ユーザー承認に従い標準ローカル CI をマージ判定に使用する。

2026-12-03: 旧版の予約付き再試行を撤去。新規の事後計上実行が世界・元気の予約行を作らないことを通常版 HTTP モックで確認。旧予約テーブルの撤去と標準ローカル CI の全工程合格が残っている。

2026-12-03: PR #60 の製品ヘッド `ff2e3cc` で標準ローカル CI 65 工程が合格。通常マージ `9c0fb51` と同一のファイル内容を確認し、マージ後の main 回帰にも合格した。AC95〜100 の判定を実行記録に追加し、採用を維持して対応状況を完了へ更新した。

2026-12-31: #329 で通常版の長時間合成回帰を再実行し、途中の TCP 接続確立タイムアウトを記録した。既存の製品仕様と実装は採用／完了。 [#329 の検証記録](../verification/issue-329/RUN_RESULTS.md#500ターン合成-http)

## IMP-049 WORLD.md・SOUL.mdの誤記訂正と不変性制約の簡素化

- 分類: SPEC/UX/FEATURE
- 発生元: ユーザー要望・Alpha体験評価 A-6
- 登録日: 2026-12-04
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R34（R01の本文不変性部分を置換）
- 関連受け入れ条件: AC101〜104
- 関連する改善項目: [IMP-044](#imp-044)
- 関連ADR: [ADR0022](../adr/0022-stopped-definition-correction.md)（ADR0019の後継）
- 関連Issue: なし
- 関連PR: [#62](https://github.com/mikoto2000/Mederium/pull/62)

### 背景・問題

ユーザー要望・Alpha体験評価 A-6の指摘を、main `b5b8d52` の仕様と実装に照らして確認した。

### 改善案

登録済み本文を通常は閲覧専用とし、明示的な停止中に差分と注意事項への同意を経て本文だけを更新する。利用者が訂正範囲を判断する。既存の原子的保存と競合制御を活用し、本文変更禁止のDB triggerとアプリの専用制約を撤去する。訂正履歴は保存しないというユーザー決定を反映する。記憶・持続力・元気・利用実績と凍結済み入力を維持し、次回の新規推論に反映する。

### 採否・判断根拠

2026-12-04のユーザー依頼で、妥当性を確認した範囲の採用と実装着手が承認された。

### 現在の実装状況

専用ブランチで本文変更禁止trigger 4件を削除するマイグレーションを追加。WORLD.mdは停止中の訂正、変更前後の表示と同意、revision・操作コンテキスト検査を製品経路に追加。SOUL.mdも同じ経路で訂正できる。domainとDBの本文固定・専用エラーを撤去し、管理queueは訂正履歴を残さないよう本文の差し替えを扱わない。

### 実装・検証の根拠

現行mainの静的照合。通常の初期化経路を使うSQLite本文更新と再オープンの回帰テストで、変更前の失敗とマイグレーション追加後の成功を確認。保存済みWORLD・SOULを持つ旧スキーマ相当fixtureでも移行、trigger撤去、SQL更新、再オープン後の保持を確認。immutable_definitions の6件が成功。WORLD.mdのnative保存・古いrevisionと操作コンテキストの拒否、Fakeブラウザーで停止条件・取消・同意と保存を確認。製品全体の回帰は未実施。

対応項目別の記録は[Alpha体験評価の対応と検証](../verification/alpha-review/RUN_RESULTS.md)。

### 残作業・未検証事項

WORLD・SOULを停止中に訂正し、旧schemaの移行、再起動後の保持と次回推論の本文を確認。旧IMP-044の採用・実装履歴を保持する。

### 更新履歴

- 2026-12-04: 採用／設計中で登録。
- 2026-12-04: trigger撤去の実装着手に伴い、実装中へ更新。
- 2026-12-04: WORLD.mdの停止中訂正と確認UIを実装。SOUL.mdは継続。
- 2026-12-04: SOUL.mdを共通訂正経路に追加し、後継ADRと受け入れ条件を記録。検証中に更新。
- 2026-12-04: PR #62を作成。固定SHAの標準ローカルCIと統合確認を実施中。
- 2026-12-04: PR #62の最終SHAで標準ローカルCI全65工程、通常マージ後のmain回帰を確認し、採用範囲を完了へ更新。


## IMP-050 初回準備と住人の設定案内

- 分類: UX/QUALITY
- 発生元: Alpha体験評価 A-1〜A-5
- 登録日: 2026-12-04
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R01/R16/R17
- 関連受け入れ条件: AC39/AC46（既存関連）
- 関連する改善項目: [IMP-048](#imp-048)
- 関連ADR: なし
- 関連Issue: [#65](https://github.com/mikoto2000/Mederium/issues/65)
- 関連PR: [#62](https://github.com/mikoto2000/Mederium/pull/62)、[#76](https://github.com/mikoto2000/Mederium/pull/76)

### 背景・問題

Alpha体験評価 A-1〜A-5の指摘を、main `b5b8d52` の仕様と実装に照らして確認した。

### 改善案

サンプル登録後から観察開始までの次の操作、nativeの開始不可理由、住人の準備状態、接続設定の反映状態を案内する。接続先のモデル一覧で取得できた容量・最大出力を候補とし、選択したモデルへ自動入力する。未取得項目は手入力し、両上限を必須とする。出典は任意。厳密な上界証明、仮の設定値、独自モデルDBは導入しない。

### 採否・判断根拠

2026-12-04のユーザー依頼で、妥当性を確認した範囲の採用と実装着手が承認された。

### 現在の実装状況

初回の準備案内、サンプル登録後の次の操作、住人カードのモデル未選択・持続力未評価を表示する。無効な観察・開始操作に理由を表示した。モデル登録でAPI値の自動入力、未設定項目の案内と手入力、出典なしの保存に対応。

初回登録後も準備画面で接続設定に進める。モデル一覧にない必須上限には入力欄ごとの確認先を示す。

### 実装・検証の根拠

npm test 43件、Fakeブラウザー回帰12件成功。通常モデル設定を出典なしで保存・読込するRustテストで変更前の失敗と変更後の成功を確認。

対応項目別の記録は[Alpha体験評価の対応と検証](../verification/alpha-review/RUN_RESULTS.md)。

### 残作業・未検証事項

初回準備、無効理由、住人別準備、モデル一覧からの自動入力と未取得値の手入力を通常版で確認。外部プロバイダーごとの実データは未検証。利用者は初回専用フローを見送り、Issue #65 の対象を登録後の導線とモデル必須値の案内に確定した。

### 更新履歴

- 2026-12-04: 採用／設計中で登録。
- 2026-12-04: 初回案内と住人カード表示を実装し、一部実装済みに更新。
- 2026-12-04: A-5の後続確定方針を反映。両上限を必須に保ち、API値の利用と出典の任意化を実装・検証。
- 2026-12-04: PR #62を作成。固定SHAの標準ローカルCIと統合確認を実施中。
- 2026-12-04: PR #62の最終SHAで標準ローカルCI全65工程、通常マージ後のmain回帰を確認し、採用範囲を完了へ更新。
- 2026-12-05: #65 の登録直後の遷移を Chromium で再現。修正後はテスト用 Native サービスで広幅・狭幅を含む全14ケースが通過。登録時の外部送信は0件。R01/R16/R17、AC39/AC46。
- 2026-12-05: PR #76 の標準ローカルCI全65工程が成功。マージ後の main `7d18b7c` で UI 単体44件、Chromium 14件、文書検査と台帳12件が成功した。Chromium は元のチェックアウトでタイムアウトしたため、同じマージコミットの専用 worktree で再実行した。


## IMP-051 期間設定と会話間隔の入力案内

- 分類: UX/QUALITY
- 発生元: Alpha体験評価 A-7/A-8
- 登録日: 2026-12-04
- 優先度: P2
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R01/R33
- 関連受け入れ条件: AC95〜100（関連）（既存関連）
- 関連する改善項目: [IMP-048](#imp-048)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#62](https://github.com/mikoto2000/Mederium/pull/62)

### 背景・問題

Alpha体験評価 A-7/A-8の指摘を、main `b5b8d52` の仕様と実装に照らして確認した。

### 改善案

タイムゾーン選択と新規設定の既定値を改善する。既存設定を保全し、会話間隔の範囲、旧データの扱いと現在の保存先を案内する。

### 採否・判断根拠

2026-12-04のユーザー依頼で、妥当性を確認した範囲の採用と実装着手が承認された。

### 現在の実装状況

期間のタイムゾーンは現在値を優先し、新規は端末タイムゾーンを既定とする。主な候補、会話間隔の1〜86,400秒の範囲、旧データの保全を案内。

### 実装・検証の根拠

npm test 43件、ローカルChromiumのFakeブラウザー回帰10件が成功。復旧導線は追加の回帰で変更前の失敗と変更後の成功を確認。

対応項目別の記録は[Alpha体験評価の対応と検証](../verification/alpha-review/RUN_RESULTS.md)。

### 残作業・未検証事項

既存タイムゾーンを保持し、新規設定の既定・入力候補・会話間隔の案内を通常版に反映。旧保存データは従来どおり保全する。

### 更新履歴

- 2026-12-04: 採用／設計中で登録。
- 2026-12-04: 入力案内と復旧導線の修正を記録。
- 2026-12-04: PR #62を作成。固定SHAの標準ローカルCIと統合確認を実施中。
- 2026-12-04: PR #62の最終SHAで標準ローカルCI全65工程、通常マージ後のmain回帰を確認し、採用範囲を完了へ更新。


## IMP-052 観察の停止・再開と最新位置への復帰

- 分類: UX/QUALITY
- 発生元: Alpha体験評価 B-1〜B-4
- 登録日: 2026-12-04
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16
- 関連受け入れ条件: AC39/AC46（既存関連）
- 関連する改善項目: [IMP-047](#imp-047)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#62](https://github.com/mikoto2000/Mederium/pull/62)

### 背景・問題

Alpha体験評価 B-1〜B-4の指摘を、main `b5b8d52` の仕様と実装に照らして確認した。

### 改善案

通常停止の確認、処理中の停止経路、再開ラベル、過去ログ閲覧時の新着と最新位置への復帰を整える。

### 採否・判断根拠

2026-12-04のユーザー依頼で、妥当性を確認した範囲の採用と実装着手が承認された。

### 現在の実装状況

専用ブランチで通常の停止確認、一時停止からの再開ラベル、新着件数と最新位置への復帰を実装。処理中の停止は独立して使用でき、通常稼働中の重複表示を整理。

### 実装・検証の根拠

npm test 43件、ローカルChromiumのFakeブラウザー回帰10件が成功。復旧導線は追加の回帰で変更前の失敗と変更後の成功を確認。

対応項目別の記録は[Alpha体験評価の対応と検証](../verification/alpha-review/RUN_RESULTS.md)。

### 残作業・未検証事項

停止確認、処理中の即時停止経路、再開ラベル、新着と最新位置への復帰をFakeブラウザー回帰で確認。

### 更新履歴

- 2026-12-04: 採用／設計中で登録。
- 2026-12-04: 通常停止・再開・最新位置のUIを実装し、一部実装済みに更新。
- 2026-12-04: 入力案内と復旧導線の修正を記録。
- 2026-12-04: PR #62を作成。固定SHAの標準ローカルCIと統合確認を実施中。
- 2026-12-04: PR #62の最終SHAで標準ローカルCI全65工程、通常マージ後のmain回帰を確認し、採用範囲を完了へ更新。


## IMP-053 画面の操作案内とエラー復旧

- 分類: UX/QUALITY
- 発生元: Alpha体験評価 B-5〜B-11
- 登録日: 2026-12-04
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16/R18/R24
- 関連受け入れ条件: AC39/AC46/AC56（既存関連）
- 関連する改善項目: [IMP-038](#imp-038)、[IMP-048](#imp-048)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#62](https://github.com/mikoto2000/Mederium/pull/62)

### 背景・問題

Alpha体験評価 B-5〜B-11の指摘を、main `b5b8d52` の仕様と実装に照らして確認した。

### 改善案

フォームの初期フォーカスとエラー表示を整理し、利用量の補足、お手入れ、話題の種の適用時点を案内する。表示の読みやすさを確認し、nativeエラーから必要な復旧操作に到達できるようにする。

### 採否・判断根拠

2026-12-04のユーザー依頼で、妥当性を確認した範囲の採用と実装着手が承認された。

### 現在の実装状況

専用ブランチでnativeエラー表示、復旧セクションへの移動とフォーカス、消費率・お手入れ・話題の種の案内、文字数表示を実装。フォームダイアログの最初の編集可能な項目にフォーカスを移し、背面のコマンドエラーの重複表示を抑制。

### 実装・検証の根拠

npm test 43件、ローカルChromiumのFakeブラウザー回帰10件が成功。復旧導線は追加の回帰で変更前の失敗と変更後の成功を確認。

対応項目別の記録は[Alpha体験評価の対応と検証](../verification/alpha-review/RUN_RESULTS.md)。

### 残作業・未検証事項

復旧導線、接続隔離中の公開状態、操作案内と表示の回帰を確認。支援技術による読み上げは未計測。

### 更新履歴

- 2026-12-04: 採用／設計中で登録。
- 2026-12-04: 入力案内と復旧導線の修正を記録。
- 2026-12-04: PR #62を作成。固定SHAの標準ローカルCIと統合確認を実施中。
- 2026-12-04: PR #62の最終SHAで標準ローカルCI全65工程、通常マージ後のmain回帰を確認し、採用範囲を完了へ更新。

## IMP-054 持続力評価の設定案内と登録モデルの削除

- 分類: UX/FEATURE
- 発生元: 利用者からの画面付き報告
- 登録日: 2026-12-05
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16/R28/R33
- 関連受け入れ条件: AC46/AC66/AC95
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-053](#imp-053)
- 関連PR: [#66](https://github.com/mikoto2000/Mederium/pull/66)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)

### 背景・問題

LAN接続先に公式用のResponses設定を保存できた。持続力評価を実行すると、どの設定を直せばよいか分からない共通のエラーとなった。登録したモデルを管理画面から削除する手段もなかった。

### 改善案

利用可能なAPI形式をモデルの設定時に示し、既存の非対応設定には修正する項目と操作を表示する。登録の削除時には接続名とモデルIDを確認する。

### 採否・判断根拠

2026-12-05の利用者報告に基づき、既存の互換APIの対応範囲を保った設定案内と、利用者によるモデル登録の削除を対象とした。

### 現在の実装状況

公式Responsesへの対応をNative側で判定し、保存と読込で同じ条件を使う。外部送信の無効化・経路の未承認・世界の予算未設定には個別の案内を返す。停止または一時停止中の未使用モデルは登録一覧と住人の選択肢から削除できる。使用中は住人名と選択の解除方法を表示する。

### 実装・検証の根拠

Rustのモデル設定・評価準備の回帰で旧設定の拒否を確認。削除の回帰では現在と反映待ちの割り当て、古いrevision、削除後の再割り当て、履歴の保全を検証した。Chromiumの2画面幅で登録、API形式の初期値、削除のキャンセルと確定を確認した。新規依存はない。削除はローカルのトランザクションで行い、認証情報・経路承認・過去の実行や精算を変更しない。

[PR #66](https://github.com/mikoto2000/Mederium/pull/66) の `9f1a87e` で標準ローカルCI全65工程に合格。通常マージ後のmain `4415f7a` でRustワークスペース、UI単体44件、Chromium回帰12件、製品境界と文書検査に再合格した。

### 残作業・未検証事項

利用者の接続先への送信と実モデルの応答品質は未検証。

### 更新履歴

- 2026-12-05: 画面報告を受けて採用。設定の案内と登録削除を実装し、ローカルのNative・画面検証を実施。
- 2026-12-05: PR #66の通常マージとmain回帰を確認し、採用範囲を完了とした。
- 2026-12-05: 後続の [IMP-055](#imp-055) で通常推論の互換Responses対応を追加。今回の制限と検証結果は履歴として保持。

## IMP-055 LANなどの互換Responsesで持続力評価と会話

- 分類: SPEC/FEATURE
- 発生元: 利用者の実装依頼
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R33
- 関連受け入れ条件: AC95
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-054](#imp-054)
- 関連PR: [#68](https://github.com/mikoto2000/Mederium/pull/68)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)

### 背景・問題

通常推論を事後計上に切り替えた後も、互換Responsesは公式URLの条件で送信が止まっていた。

### 改善案

接続先が対応する場合に設定からResponsesを選び、承認済み経路で持続力評価と会話を実行する。

### 採否・判断根拠

2026-12-05の利用者依頼で、互換Responsesによる通常推論を採用した。

### 現在の実装状況

設定画面で互換Responsesを選択できる。通常推論は事後計上し、記憶の計数にはローカル概算を使う。公式の入力計数を選んだ設定にのみ、公式URLを確認する。

### 実装・検証の根拠

模擬HTTPサーバーと正式な登録・持続力・会話パイプラインで、承認、送信形式、応答、使用量、元気を確認した。Chromiumの2画面幅で互換Responsesの選択と保存が通った。経路承認・資格情報の適用、使用量の保存と再送防止は既存の送信処理を共用する。新規依存はない。

PR #68 の `9b7811d` で標準ローカルCI全65工程に合格。マージ後のmain `55f5a93` でRustワークスペース、UI単体44件、Chromium回帰12件、製品境界と文書検査が成功した。

### 残作業・未検証事項

利用者のサーバーと実モデルの応答は未検証。

### 更新履歴

- 2026-12-05: 依頼に基づき採用。API形式の選択と通常推論の条件を更新した。
- 2026-12-05: PR #68の通常マージとmain回帰を確認し、採用範囲を完了とした。

<a id="imp-056"></a>

## IMP-056 通常観察画面の会話ログ表示領域の拡大

- 分類: UX
- 発生元: 2026-12-05ユーザー体験評価
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16
- 関連受け入れ条件: AC109
- 関連する改善項目: [IMP-027](#imp-027)、[IMP-032](#imp-032)、[IMP-033](#imp-033)、[IMP-052](#imp-052)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#85](https://github.com/mikoto2000/Mederium/pull/85)

### 背景・問題

2026-12-05の利用者の画面付き体験評価。会話ログがウィンドウの高さの約3分の1にとどまり、上部のアプリ名・キャッチコピー・状態・住人情報が縦方向の領域を占めている。ウィンドウタイトルとアプリ内ヘッダーの情報も重複する。

### 改善案

利用者要望: 通常観察画面の会話ログを広げ、ウィンドウタイトルと重複するアプリ内ヘッダーを廃止する。AI提案: バージョンはアプリ情報等へ移し、ナビゲーション・観察状態・予算情報を集約、正常時の操作結果通知を一時表示とし、住人の名前・元気・現在の公開行動を維持しつつコンパクト化する。会話ログに残りの縦方向の領域を割り当て、リサイズに追従させる。通常画面の改善であり、IMP-033の小型表示モードとは別に扱う。

### 採否・判断根拠

2026-12-06、v3 の既存画面更新に際し利用者が IMP-056・057 の両方を採用し、製品への反映を許可した。

### 現在の実装状況

登録済み箱庭の重複ヘッダーを除き、住人のアイコン・名前・元気・公開行動をコンパクトなカードに表示。会話ログに残りの高さを割り当て、操作を下端に配置する。 main 8aaf3a0 へ統合した。

### 実装・検証の根拠

Chromium の通常観察（架空データ）で表示領域 1166×737 px のログ高は約448 px、500×555 px では約212 px。履歴閲覧位置と新着追従、停止・テーマ・お手入れの操作を確認した。 [画面仕様](../ui/UI_SPECIFICATION.md)。

### 残作業・未検証事項

Windows Alpha の採用範囲は検証済み。macOS・Linux 実機および実LLM利用時の体験は未検証。

### 更新履歴

- 2026-12-05: 利用者の体験評価と登録依頼に基づき、未決定／未着手で登録。
- 2026-12-06: v3 製品反映依頼と採用回答に基づき採用／検証中。実装・受け入れ試験を PR #85 に追加。
- 2026-12-06: 製品 [PR #85](https://github.com/mikoto2000/Mederium/pull/85) を通常マージ。最終 head fd137fc の標準ローカルCIは65工程成功。main 8aaf3a0 で Rust ワークスペース454件成功（既定除外21件）、UI単体45件・Chromium 16ケース・製品ビルド・文書検査・台帳12件が成功した。 Windows WebView2 158.0.4370.61 でサンプル登録、箱庭の開閉・場の選択、観察への移動と5タブを確認し、採用／完了に更新。

- 2026-12-24: Issue #218 の別ブランチで500×555、500×832、1182×832で有限窓を使った内部スクロールと予算・操作の表示を比較。 main 統合はレビュー後。 [関連検証](../verification/observation-paging/RUN_RESULTS.md)

- 2026-12-24: Issue #218 の独立レビュー指摘に対応。高さ変更でログが最下部へ補正されても、閲覧中の範囲と読み位置を保つよう修正。 専用ブランチの再レビュー待ち。 [関連検証](../verification/observation-paging/RUN_RESULTS.md#独立レビュー指摘の修正ac3)

<a id="imp-057"></a>

## IMP-057 次ターン開始までの残り時間の控えめな表示

- 分類: UX
- 発生元: 2026-12-05ユーザー体験評価
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16
- 関連受け入れ条件: AC110
- 関連する改善項目: [IMP-001](#imp-001)、[IMP-051](#imp-051)、[IMP-052](#imp-052)、[IMP-056](#imp-056)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#85](https://github.com/mikoto2000/Mederium/pull/85)

### 背景・問題

2026-12-05の利用者体験評価。観察中、次のターンがいつ始まるのか分かりにくい。利用者は残り時間の表示を希望し、強調は不要と明示した。

### 改善案

利用者要望: 次ターン開始までの残り時間を、通常のステータスと同程度の控えめな表示で確認できるようにする。AI提案: 観察状態の近くに通常の文字サイズ・色で「次のターンまで 02:14」のように表示し、強調色・点滅・プログレスバー等は使わない。処理中は「ターン進行中…」等に切り替え、一時停止・停止・エラー時は実際の状態と矛盾しない表示とする。スケジューラーの実際の待機情報を参照し、UI独自の予定を作らない。

### 採否・判断根拠

2026-12-06、v3 の既存画面更新に際し利用者が IMP-056・057 の両方を採用し、製品への反映を許可した。

### 現在の実装状況

通常の観察状態に、スケジューラーの待機残時間またはターン進行中を表示する。経過を単調時計で描画し、各 snapshot で同期する。 main 8aaf3a0 へ統合した。

### 実装・検証の根拠

差し替え時計のスケジューラー試験で期日前・到達後・処理中・一時停止・休眠時の投影を検証。Chromium で秒更新、処理開始時と一時停止時の解除、表示操作の追加通信ゼロを確認した。 [画面仕様](../ui/UI_SPECIFICATION.md)。

### 残作業・未検証事項

Windows Alpha の採用範囲は検証済み。macOS・Linux 実機および実LLM利用時の体験は未検証。

### 更新履歴

- 2026-12-05: 利用者の体験評価と登録依頼に基づき、未決定／未着手で登録。
- 2026-12-06: v3 製品反映依頼と採用回答に基づき採用／検証中。実装・受け入れ試験を PR #85 に追加。
- 2026-12-06: 製品 [PR #85](https://github.com/mikoto2000/Mederium/pull/85) を通常マージ。最終 head fd137fc の標準ローカルCIは65工程成功。main 8aaf3a0 で Rust ワークスペース454件成功（既定除外21件）、UI単体45件・Chromium 16ケース・製品ビルド・文書検査・台帳12件が成功した。 Windows WebView2 158.0.4370.61 でサンプル登録、箱庭の開閉・場の選択、観察への移動と5タブを確認し、採用／完了に更新。

<a id="imp-058"></a>

## IMP-058 クリップボードからの住人アイコン設定

- 分類: UX
- 発生元: 2026-12-05ユーザー要望
- 登録日: 2026-12-05
- 優先度: P2（案）
- 採否: 未決定
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R26（関連）
- 関連受け入れ条件: AC58（関連）
- 関連する改善項目: [IMP-040](#imp-040)
- 関連ADR: なし
- 関連Issue: [#281](https://github.com/mikoto2000/Mederium/issues/281)
- 関連PR: なし

### 背景・問題

ユーザーはクリップボードの画像を直接貼り付けて住人アイコンを設定したい。画像を一度ファイルとして保存する手間を省きたい。

### 改善案

ユーザー要望: クリップボードからの画像貼り付けによるアイコン設定を可能にする。

AI提案: 既存のAvatarPickerを拡張し、貼り付けボタンおよびアイコン設定欄にフォーカスした状態でのCtrl+V（OS標準の貼り付け操作）を候補とする。既存のファイル選択、128px PNG変換、画像検証、プレビュー・保存・削除の経路を再利用する。画像がない場合や読み取り・変換に失敗した場合は案内し、既存アイコンを破壊しない。クリップボードの読み取りは利用者の明示操作時に限定し、監視や外部送信は行わない。WORLD.md・SOUL.md等の通常のテキスト貼り付けを妨げない。画像編集やトリミングの新機能は対象外。

### 採否・判断根拠

2026-12-05の利用者要望とバックログ登録依頼に基づく。P2はAIの優先度案。2026-12-28の #281 実装依頼で、共有アイコン欄にフォーカスして Ctrl+V を押す方式の実装と限定検証に着手した。正式採否の判断は引き続き未決定。

### 現在の実装状況

#281 専用ブランチの新規登録・既存住人の編集に、PNG・JPEG の貼り付けとプレビューを実装した。ファイル選択と同じ画像検証・128px PNG 変換を通り、フォーム確定時に既存の保存経路を使う。読込み中の二重操作、失敗時の画像保持、閉じる際の取消も対象。main への統合前。

### 実装・検証の根拠

[操作と検証記録](../verification/issue-281/RUN_RESULTS.md)。ヘッドレス Chrome では合成の貼り付けイベントを使い、新規登録と設定保存のコマンド、変換中の操作抑止、無効画像・取消時の保全を既存サービスの Fake で確認した。Native の合成回帰では、画像検証、SQLite 再オープン時の画像保持、住人定義と定義専用ワールドセットの両方で画素と住人への対応を確認した。

### 残作業・未検証事項

Windows 通常デバッグ版の WebView2 で、実画像をコピーして Ctrl+V で貼り付け、確定・製品再起動後の保持から、住人定義／定義専用ワールドセットの往復まで確認する。Rust ワークスペース全体の回帰、独立レビュー、PR・main 統合・統合後回帰を残す。貼り付け専用ボタンの要否と新規 R・AC の採番は統合時に判断する。

### 更新履歴

- 2026-12-05: ユーザー要望と登録依頼に基づき未決定／未着手で登録。

- 2026-12-28: クリップボードからのアイコン設定を起票。実装着手は別途。
- 2026-12-28: 後続の実装依頼により Ctrl+V 方式を専用ブランチへ実装。ヘッドレス Chrome で新規登録・既存編集・保全を確認し、未決定／検証中に更新。
- 2026-12-28: 関連 Native 42件と狭幅 Chrome の合成貼り付け2件が成功。Windows の実クリップボードと通常版 WebView2 の確認が残るため、対応状況は検証中。

<a id="imp-059"></a>

## IMP-059 世界・場・人物の設定本文の文字数上限撤廃

- 分類: SPEC/UX
- 発生元: 2026-12-05ユーザー要望
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後
- 関連要求: R42
- 関連受け入れ条件: AC123
- 関連する改善項目: [IMP-049](#imp-049)、[IMP-048](#imp-048)、[IMP-053](#imp-053)
- 関連ADR: なし
- 関連Issue: [#156](https://github.com/mikoto2000/Mederium/issues/156)、[評価経路の追補 #268](https://github.com/mikoto2000/Mederium/issues/268)、[CLI 分離後の構造回帰 #320](https://github.com/mikoto2000/Mederium/issues/320)
- 関連PR: [#157](https://github.com/mikoto2000/Mederium/pull/157)

### 背景・問題

詳細な人格設定を入力する際に、製品独自のSOUL.mdの入力上限が不要との利用者要望があった。後続の利用者指示により対象を世界・場・人物の設定本文すべてへ拡大する。モデルの容量上限に起因するエラーは、その時点で通知されればよいという意向である。

### 改善案

ユーザー要望: 世界（WORLD.md）、場（PLACE.md）、人物（SOUL.md）の設定本文に対するMederium独自の文字数上限を撤廃する。モデル容量超過時には原因を通知する。

AI提案・具体化候補: 入力・登録・編集・保存・ファイル読み込みに共通して製品上の文字数制限を撤廃し、上限カウンター・警告・入力制御を整理する。設定本文の自動切り詰め・自動要約は行わず、推論失敗やモデル変更でも原文を維持する。登録・保存と推論可能性の判定を分離し、既存の容量確認で超過が事前に判明した場合は送信せず案内し、APIが容量超過を返した場合にも原因を通知する。持続力評価・通常ターン等の対象経路を確認し、同じ容量超過による無条件の再試行を避ける。既存の予算管理・記憶管理・情報境界・安全性確保のための技術的制約は維持する。IMP-049の停止中訂正等の既存編集条件は変更しない。技術的制約を名目に同等の製品文字数上限を残さないよう、制約の目的と必要性を確認する。

### 採否・判断根拠

2026-12-05の利用者要望と2026-12-17のIssue #156対応依頼に基づき、3種類の定義の上限撤廃と容量超過案内を採用し着手。優先度は案のまま。一般的なフォームエラー改善や新たなファイル取込機能は含めない。

### 現在の実装状況

PR #157 で直接入力・サンプル・停止中訂正・場の編集・保存・再読込と評価経路の上限を撤廃。登録原文と推論の制約を分離し、送信前と接続先での容量超過を区別する。[送信境界](../design/IMMUTABLE_DEFINITIONS.md)を参照。通常版の任意ファイル読込は未提供。モックのSOUL読込とDEVの定義検査も整合させた。

#268 の専用ブランチでは通常評価の単一・比較に原文各 1 MiB、コンパクト計画 8 MiB と用途別の保存・読取上限を実装した。通常版の登録・保存に対する R42 の採用範囲は PR #157 の完了根拠を引き継ぐ。#268 の統合状況とローカル合成検証は追補に記録する。[#268 の検証](../verification/issue-268/RUN_RESULTS.md)

### 実装・検証の根拠

3f2751b と ee6d2b4、PR #157 の追加回帰。診断用の住人と応答を記憶特性・H1に合わせ、500ターンと再起動、ローカルTLS 14件で記憶保全・未確定利用を確認。旧上限での失敗から、長文のSQLite再オープン、Chromiumサンプル登録、両評価の実行作成前停止、Fakeの容量拒否1回とUnknown維持を確認。安全性レビューでは送信承認、予算・精算、編集条件、記憶保全、固定エラーと資格情報の秘匿、補正対象外を確認。新規依存・DB移行なし。

### 残作業・未検証事項

最終HEADのローカルCI・PRレビュー・main統合と回帰の結果はPR #157で追跡。実プロバイダー、全OS、利用者本人の入力による再現は未検証。#268 は独立レビュー・通常 CI・main 統合後の回帰を待つ。過去の[自由入力のレビュー](../verification/prompt-injection/SECURITY_REVIEW.md)と[IMP-076](#imp-076)の全体判定は変更しない。

[#269](https://github.com/mikoto2000/Mederium/issues/269) は #268 の本文・計画上限を比較計画の取込でも共有する。取込の実装、検証、独立レビューの状況は [#269 検証記録](../verification/issue-269/RUN_RESULTS.md) に記録する。

CLI 分離で参照されなくなった旧評価 UI の撤去、現行 CLI の原文保全と上限の回帰、独立レビューと統合状況は [#320 の検証記録](../verification/issue-320/RUN_RESULTS.md) で追跡する。

### 更新履歴

- 2026-12-05: SOUL.mdの入力上限撤廃要望を世界・場・人物の設定本文全体へ拡大し、登録依頼に基づき未決定／未着手で登録。
- 2026-12-12: 暫定セキュリティレビューと後続計画を参照に追加。採否・対応状況の更新なし。
- 2026-12-17: 長いSOULを入力した住人登録で「入力内容を確認してください。」と表示されるとの利用者報告。 [UIのmaxLength=65536](../../ui/src/ResourceEditors.tsx)（UTF-16コード単位）と [domainの64 KiB制限](../../crates/mederium-domain/src/configuration.rs)（UTF-8バイト）の不一致を静的に確認した。入力全文・実行履歴は未確認のため個別エラー原因は未確定。利用者の依頼により [#156](https://github.com/mikoto2000/Mederium/issues/156) を作成し紐付けた。採否・対応状況・優先度は維持。製品コード変更・実モデル検証なし。
- 2026-12-17: #156対応依頼を受け、採用・検証中（P4後、R41/AC119、PR #157）。旧制限の不一致を合成データで再現し、保存と送信を分離。
- 2026-12-17: PR #157 の上記仮番号は main で先に確定した世界削除（IMP-080）の番号と重なったため、IMP-059 の新規要求に R42・AC123 を割り当てた。

- 2026-12-19: PR #157のmain統合を照合し、基点5ddba56で長い定義の保存・再読込と固定背景の容量超過を含むRust回帰4件、Fakeの初期設定・観察回帰を確認。実プロバイダーと全OSの範囲は別扱い。

- 2026-12-27: #243 の準備中に見つかった比較 16 KiB 境界を #268 に紐付けた。利用者は有限上限を見直して原文で評価する方針を選択。専用ブランチで実装し、既存の採否と PR #157 の完了判定を引き継いだ。
- 2026-12-27: #269 の比較計画 v1 取込に R42 / AC123 の長文と原文の境界を適用。既存の採否・完了判定は維持し、取込固有の受入・統合状況を #269 側で追跡する。
- 2026-12-31: #320 の未参照評価 UI 撤去に伴い、構造検査と評価契約の回帰記録を追加。IMP-059 の採否は採用、対応状況は完了を継続。

<a id="imp-060"></a>

## IMP-060 箱庭管理画面の分割とフラットな5タブ構成

- 分類: UX
- 発生元: 2026-12-05ユーザー体験評価・採用決定
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16
- 関連受け入れ条件: AC46/AC90
- 関連する改善項目: [IMP-027](#imp-027)、[IMP-052](#imp-052)、[IMP-053](#imp-053)、[IMP-056](#imp-056)、[IMP-057](#imp-057)
- 関連ADR: なし
- 関連Issue: [#71](https://github.com/mikoto2000/Mederium/issues/71)
- 関連PR: [#78](https://github.com/mikoto2000/Mederium/pull/78)、[v3 UI #85](https://github.com/mikoto2000/Mederium/pull/85)

### 背景・問題

利用者の画面付き体験評価では、世界・場・住人・予算・接続・復旧が単一の箱庭管理画面に縦に並び、住人の増加によって下部の設定へアクセスしづらい。横方向の余白も大きい。利用者はタブ分割、観察と同じ階層への配置、設定項目のdetailsによる折りたたみ廃止を希望した。

### 改善案

採用するトップレベルのナビゲーションは「観察｜箱庭｜住人｜利用量｜設定」の5項目とし、従来の「箱庭の管理」という中間階層を廃止する。各項目の主な責務は以下のとおり。

- 観察: 会話ログ、参加中の住人、現在の公開行動、開始・停止・一時停止、テーマ投入、お手入れ。
- 箱庭: 世界・場の設定、既存の誤記訂正、世界の活気。
- 住人: 住人一覧、新規登録、設定・アイコン・誤記訂正、入退場、持続力評価。
- 利用量: 世界のトークン予算、利用実績、期間設定・更新、CSV保存。
- 設定: LLM接続・モデル管理、既存のデフォルト設定、利用実績と復旧、アプリ情報。

設定項目をHTMLのdetails/summary等による折りたたみの内部に隠す構成を廃止する。接続・モデル等の設定群と復旧入口を見出しや通常のセクションとして表示し、必要な操作に折りたたみの展開を要求しない。既存の明示的な確認ダイアログや安全上の承認手順の撤廃は対象外。エラーや未確定処理から該当する復旧箇所に直接移動できる既存導線を維持する。

AI提案・具体化候補: 住人一覧は画面幅に追従するコンパクトなカードグリッドとする。ナビゲーションを固定し、起動時は観察を初期画面とする。画面切替でシミュレーションの実行状態を変えない。IMP-056のヘッダー廃止・余白整理と整合させるが、別項目の採否や着手を自動変更しない。新たな設定機能の追加は対象外とし、既存機能の再配置を基本とする。

2026-12-05の追加合意: 5タブを維持し、観察・箱庭・住人を左寄せ、利用量・設定を右寄せする。世界内の体験と現実側の管理を視覚的に分離する。選択時の視認性・操作性は同等とする。箱庭は左の世界→場ツリーと右の選択対象詳細の2ペイン構成とし、世界・場を別のトップレベルタブにしない。観察は選択した世界・場、住人と利用量は選択した世界、設定はアプリ共通のスコープとする画面構成案を採用する。複数世界・複数場の作成・同時進行・場間移動等の製品実装は先行しない。単一世界・単一場でも同じ画面構造を使えるようにする。ツリーの展開は設定項目のdetails/summary廃止とは別のナビゲーション操作。レビュー資料: [全画面ワイヤーフレーム v3](../ui/wireframes/mederium-review-v3.html)（架空データ・通信なし・製品機能ではない）。

### 採否・判断根拠

2026-12-05に利用者が提案された5タブの名称・分類を「それで行きましょう」と承認し、設定のdetails化も廃止するよう明示したため、この構成と折りたたみ廃止を採用する。具体的なレイアウト・カード寸法等は設計で決める。P1はAIの優先度案。登録・採用と実装着手は区別する。

### 現在の実装状況

通常版で5タブを左右に配置し、箱庭を世界→場ツリーと詳細の2ペインにした。住人カード、利用量、共通設定を分け、予算と復旧を直接開ける。v3 に合わせ、場の在席者・定義、住人登録、利用量比較表への導線を追加した。

### 実装・検証の根拠

UI単体44件と Chromium の16ケースが成功。住人24人・実測390pxと1166pxでナビゲーションを検証し、500pxと1166pxで保存・復旧・観察ログを確認した。保存・招待・承認は既存のサービスを通る。[画面仕様](../ui/UI_SPECIFICATION.md)を参照。

### 残作業・未検証事項

実プロバイダーの品質と他OSの実機は未検証。

### 更新履歴

- 2026-12-05: 利用者の5タブ構成の承認と設定のdetails化廃止指示を受け、採用／未着手で登録。

- 2026-12-05: 実装タスク管理用のIssue #71を作成し関連付けた。採用／未着手を維持。

- 2026-12-05: 箱庭の世界・場ツリー＋詳細ペインと左右分離ナビゲーションを利用者合意に基づき採用範囲に追記。HTMLレビュー資料を登録。JavaScript構文、Chromiumでの5タブ切替・左右配置と幅390pxのナビゲーション非オーバーフローを確認（HTML文字列をブラウザーに読み込む方式）。全画面操作試験・製品実装は未実施。採用／未着手を維持。
- 2026-12-05: Issue #71 の製品実装と回帰試験を追加し、採用／検証中に更新。
- 2026-12-05: PR #78 の標準ローカルCI全65工程が成功。マージ後の main 3736dbdd でRustワークスペース、UI単体44件、Chromium 16件、文書検査、台帳12件が成功し、採用範囲を完了とした。5タブとタブ往復時の履歴の閲覧位置を確認した。Windows の WebView2 158 で1182px・500pxともに一時停止、新着案内、最新への移動が成功した。
- 2026-12-06: 既存画面の v3 反映を PR #85 で追加。5タブの採用範囲・完了判定は PR #78 の記録を継承する。追加差分の検証・統合結果は [PR #85](https://github.com/mikoto2000/Mederium/pull/85) で追跡する。会話履歴検索と初期設定ウィザードは今回の対象外。
- 2026-12-06: v3 差分を main 8aaf3a0 に統合し、上記の標準CIとマージ後回帰を確認。Windows WebView2 の箱庭画面で幅1182pxに対してツリー342px、幅390pxで132pxを実測し、両幅で横方向のはみ出しなし。

## IMP-061 ローカル互換接続の復旧と持続力評価の再試行

- 分類: QUALITY/FEATURE
- 発生元: 利用者の画面報告と実装依頼
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R16/R33
- 関連受け入れ条件: AC46/AC95
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-055](#imp-055)
- 関連PR: [#70](https://github.com/mikoto2000/Mederium/pull/70)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)

### 背景・問題

互換接続で持続力評価の応答が失われると接続が保留になる。従来の接続確認が公式Responsesの入力計数を前提にしたため、ローカル接続では管理画面から復旧できなかった。

### 改善案

承認済み接続先へ固定の挨拶を1回送り、利用量と応答を確認してから、対象住人の再評価を別途承認できるようにする。

### 採否・判断根拠

2026-12-05の依頼でローカルの互換ResponsesとChat Completionsを採用し、実装に着手した。

### 現在の実装状況

「利用実績と復旧」から接続先、1回の生成、今回の上限を確認する。正確な事前計数のないモデルでは、登録したコンテキスト容量を接続確認専用の口座に確保し、出力には登録済み最大出力を指定する。利用量の欠落や上限超過では接続の保留を維持する。既存の公式計数経路は引き続き使える。接続復旧後の持続力評価は本人のSOULを使い、新IDで明示的に実行する。

### 実装・検証の根拠

ループバックの両API形式で評価の応答喪失、接続確認の利用量欠落、別の確認の成功、再評価を検証。旧評価の未確定利用と確認時の未確定保留を保持し、確定した確認の費用は世界に計上しない。接続確認には固定本文、保存済み経路の再照合、単回の送信権を使用する。新しい依存関係はない。

PR #70 の `df4cf06` で標準ローカルCI全65工程が成功した。マージ後のmain `9fabbba` でRustワークスペース、UI単体44件、Chromiumの画面回帰14件、起動・製品境界・文書の検査が成功した。通常版のWindows実行ファイルをビルドし、既存の通常版と同じ開発用の箱庭を参照することを確認した。

### 残作業・未検証事項

利用者のサーバーでの推論、実モデルの応答品質、他OSは未検証。

### 更新履歴

- 2026-12-05: 報告画面を確認。互換接続の確認が拒否される回帰テストを先に追加し、接続復旧と承認付き再評価を実装。
- 2026-12-05: PR #70のマージとmain回帰を確認。互換2形式の接続復旧と承認付き再評価を完了とした。

<a id="imp-062"></a>

## IMP-062 発話本文ベースの元気消費とバランス調整

- 分類: SPEC/QUALITY
- 発生元: 2026-12-05ユーザー体験評価・採用決定
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R35
- 関連受け入れ条件: AC105〜108
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-048](#imp-048)、[IMP-059](#imp-059)
- 関連ADR: [ADR0023](../adr/0023-public-speech-energy.md)、ADR0020/0021
- 関連Issue: [#73](https://github.com/mikoto2000/Mederium/issues/73)
- 関連PR: [#79](https://github.com/mikoto2000/Mederium/pull/79)

### 背景・問題

Alpha体験で元気の減少が非常に速いと利用者が報告した。IMP-043の設計では判断・発話・記憶整理の入出力トークンを本人元気へ計上するため、発話しなくても消費し、人格設定や履歴の長さにも依存する。元気を世界内の活動資源として扱い、API利用量とは分離したい。

### 改善案

採用方針: 元気の消費は正常確定した公開発話本文のトークン数のみとする。入力、判断、記憶整理、内部推論、JSON・メタデータ、現在の行動描写は今回の消費対象外。世界トークン予算と利用量の既存計上契約（IMP-048の計上対象設定を含む）は維持する。持続力3の住人が満タンから回復なしで標準的な発話を5回程度連続すると元気が尽きることを暫定調整目標とする。発話回数による固定消費にはしない。

AI具体化案: 標準発話長80トークン、1トークンあたり元気1を仮定し、持続力1〜5の最大容量を240/320/400/480/560とする初期候補。実際の発話本文の計数結果（既存ログ等、追加の有料API試験は別途承認）から妥当性を確認し、5回程度という利用者の目標を優先する。既存の持続力比率、活気別回復率、お手入れ、疲労境界、発言権抽選の元気比による重みは原則維持する。計数はローカルで行い、追加API呼び出しなし。正常確定時に一度だけ消費し、残量超過発話は切り詰めず0で下限処理する案。元気0では発話抽選対象外とし、判断・行動・回復を妨げない案について現行gateと整合を確認する。既存住人は持続力・元気残存割合を維持して新容量へ換算する案を設計時に確認する。

利用者要望: バランスパラメーターを変更しやすいプログラム構成とする。既存の定義・依存箇所を調査し、適切に分離済みなら維持する。分散していれば持続力別容量、発話消費係数、活気・行動種別別回復率、お手入れ回復率、疲労境界を一箇所の型付きパラメーター定義へ集約し、計算ロジックと分離する。異なる値を単体テストで使用可能にする。外部設定ファイル・GUI・汎用設定基盤の新設は必須としない。行動の消費・回復方式そのものの再設計は独立した後続項目で扱い、今回は変更しない。

### 採否・判断根拠

2026-12-05の利用者による発話本文のみの消費方針、持続力3で連続発話5回程度の暫定目標、調整容易な構成、Issue作成依頼を受け採用とする。具体的な標準発話長80・容量400等は試算に基づくAI案であり固定仕様ではない。P1は優先度案。

### 現在の実装状況

正常確定した公開発話本文のUTF-8バイト数を4で割り、切り上げた概算トークン数に応じて本人の元気を一度だけ消費する。持続力3・満タン・回復なしでは、基準長46の発話5回で元気0になる。元気0の間も必要な記憶整理と判断を続け、回復後には発言権を得られる。世界予算と利用実績、旧版の個人口座・未確定利用・復旧履歴は保全した。

### 実装・検証の根拠

変更前に再現した、無効な判断だけで住人の元気が減る回帰をテストで固定した。Windows・SQLiteの8件で公開・残量更新の同時確定、ロールバック、再確定時の二重消費防止などを確認した。ローカルTLSの模擬試験12件と500ターンのオフライン試験が成功し、元気を使い切った住人は回復後の31ターン目に再び発話した。保存する消費明細はターン・住人・概算トークン数・消費前後の残量に限る。

### 残作業・未検証事項

実モデルによる長時間のAlpha体験評価と、行動による元気消費・回復を導入するかの判断は[Issue #74](https://github.com/mikoto2000/Mederium/issues/74)で追跡する。

### 更新履歴

- 2026-12-05: 発話による元気消費と5回程度の調整目標、パラメーター集約を採用／未着手として登録。

- 2026-12-05: 実装タスク管理用のIssue #73を作成し関連付けた。持続力3で連続5発話程度の調整目標をIssueにも明記した。採用／未着手を維持。
- 2026-12-05: #79をドラフトとして提出。計数方法と元気0での記憶整理は[未決事項](OPEN_ISSUES.md)に記録。標準CIと統合は未完了。

- 2026-12-05: 採用済みの消費対象と調整目標をR35・AC105〜108・ADR0023に記録。計数方式と元気0での記憶整理は判断待ち。
- 2026-12-05: 利用者がUTF-8のバイト数÷4切り上げ、元気0での必要な記憶整理と判断の続行を確定し、DB・復旧・回帰の変更を承認した。
- 2026-12-05: 同一ターンの失敗・中断・再確定・書き込み失敗を含むWindowsのSQLite回帰8件が成功。旧DBの未確定口座と新しい公開時消費を別に検証し、固定SHAの標準CIを開始した。新規依存・実LLM呼び出しはない。
- 2026-12-05: PR #79の標準ローカルCI全65工程が成功。マージ後のmain 93fed85cでRustワークスペース、UI単体44件、Chromium 16件、文書検査、台帳12件が成功し、採用範囲を完了とした。

<a id="imp-063"></a>

## IMP-063 行動による元気消費・回復の再検討

- 分類: SPEC/QUALITY
- 発生元: 2026-12-05ユーザー体験評価・保留決定
- 登録日: 2026-12-05
- 優先度: P2（案）
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 未定
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-032](#imp-032)、[IMP-062](#imp-062)
- 関連ADR: なし
- 関連Issue: [#74](https://github.com/mikoto2000/Mederium/issues/74)
- 関連PR: なし

### 背景・問題

利用者は発話に加えて現在の行動も元気消費へ反映する案を検討した。ただし、行動描写の長さと実際の活動量には相関があるとは限らず、ゆっくり休む様子を詳しく描写しただけで元気を大量に消費するのは不自然である。発話方式の変更と同時に行動消費を導入すると、Alpha体験での変化の原因を切り分けにくい。

### 改善案

当面はIMP-062（Issue #73）の発話本文のみの消費を試す。行動の開始・変更・継続による追加消費はなしとし、既存の非発話・休息・お手入れ等の回復方式を維持する。

将来の比較候補（AI提案・未採用）として、行動による消費なしの維持、行動強度に応じた消費、行動内容に応じた回復・純増減の調整を挙げる。既存の行動判断で活動強度を扱う案もあるが、追加LLM呼び出しや本格的な生活シミュレーションは前提としない。行動描写のトークン長をそのまま活動量とする方式は、上述の問題から推奨しない。具体的な分類・数値は未決定。

### 採否・判断根拠

2026-12-05の利用者判断により、まず行動消費なしで試し、Alpha評価結果を待つ。Issueは忘れないための検討タスクとして作成するが、実装着手を意味しない。保留解除・採用・具体仕様の決定には別途判断が必要。P2はAIの優先度案。

### 現在の実装状況

今回の変更は未着手。先行するIMP-062も登録時点で未着手。行動消費なしという比較条件はIMP-062の実装後に評価するものであり、現行製品で実現済みとは扱わない。

### 実装・検証の根拠

利用者とのAlpha体験評価・設計協議およびIMP-043/062の記録。今回は台帳登録と検討Issueの作成のみ。コード調査・実装・実LLM検証は実施していない。

### 残作業・未検証事項

IMP-062の実装後、自然な会話継続、住人ごとの消費差、疲労と自発的休息、回復後の会話復帰、行動内容と元気の整合、お手入れへの依存、行動消費を追加する必要性をAlpha体験で評価する。評価結果をもとに現状維持・追加検討・採用の判断を行う。それまでは着手しない。必要性が認められなければ不採用も選択可能。

### 更新履歴

- 2026-12-05: 発話方式の変更後のAlpha体験評価待ちとして保留／未着手で登録。

- 2026-12-05: 検討事項の追跡用Issue #74を作成し関連付けた。先行するIssue #73の実装後のAlpha評価待ちとし、保留／未着手を維持。

- 2026-12-19: 公開発話で元気を消費する現行方式を基準に、行動消費は保留維持を提案。IMP-087と変更条件を混在させず、会話継続と回復の評価を先に行う。

<a id="imp-064"></a>

## IMP-064 ユーザーのお手入れの適用タイミング明確化と即時反映

- 分類: SPEC/UX
- 発生元: 2026-12-05ユーザー合意
- 登録日: 2026-12-05
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: 4.5
- 関連要求: R30
- 関連受け入れ条件: AC86
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-057](#imp-057)、[IMP-062](#imp-062)
- 関連ADR: なし（既存ADRとの整合を設計時に確認）
- 関連Issue: [#75](https://github.com/mikoto2000/Mederium/issues/75)
- 関連PR: [#77](https://github.com/mikoto2000/Mederium/pull/77)

### 背景・問題

ユーザーによるお手入れ操作の効果発動タイミングについて利用者から確認があった。既存設計は処理中に管理queueへ受理し、ターン終了・取消後の安全境界で適用、停止・休眠中は即時境界で適用可能としている。次ターン待機中には次のターンを待つことなく元気が回復する体験が望ましい。現行実装で遅延が生じているかは未確認であり、不具合と断定しない。

### 改善案

採用方針: ユーザーによるお手入れは、次ターン待機中（実行中のターンがない安全境界）なら即時に適用し、元気表示も反映する。ターン処理中（推論を含む）は現在のターンが終了した直後の最初の安全境界で適用し、次ターンの開始を待たない。失敗・中断時も既存契約に従い終了処理後の安全境界で適用する。停止・一時停止・休眠中の安全境界では即時適用する。待機中の操作でターンを起動したり間隔をリセットしたりしない。

既存の25%回復、最大容量での上限処理、世界の登録済み持続力評価済み住人（不在含む）への適用、受理時の対象確定、未評価者の扱い、command IDによる二重適用防止、トランザクション・receipt・排他を維持する。世界トークン予算、会話、経験、MEMORY、実行意図を変更しない。住人の自発的なお手入れの回復契約は対象外。AI補足案: 処理中に受理された操作と適用完了をUIで区別し、ゲージは確定済みの値を表示する。既存表示で十分なら新UIは追加しない。

### 採否・判断根拠

2026-12-05に利用者が待機中の即時回復・処理中のターン終了直後の回復に合意し、Issue作成を希望したため採用とする。P1はAIの優先度案。現行コードが既に満たしていれば不要な変更を行わず、仕様・検証の確認を優先する。

### 現在の実装状況

既存の ResourceDriver は待機中に排他を取得して適用し、処理中は対象を固定して終了直後にキューを消化する。通常画面はコマンド完了時とポーリングで確定済みのゲージを取得する。

### 実装・検証の根拠

Windows のドライバー試験で待機・停止・一時停止・休眠、同一ID再操作、次回予定と世界予算を検証。Chromium の広幅・狭幅で適用後のゲージを確認した。詳細は scheduler_contracts.rs と resource-ui.html の回帰試験に記録。追加依存・外部送信はない。

### 残作業・未検証事項

採用した適用タイミングの受け入れは完了。実モデルによる体験評価は未実施。

### 更新履歴

- 2026-12-05: 利用者合意に基づき採用／未着手で登録。

- 2026-12-05: 実装タスク管理用Issue #75を作成し関連付けた。採用／未着手を維持。
- 2026-12-05: #75 の既存動作を確認し、受け入れ条件と回帰試験を追加。採用／検証中。
- 2026-12-05: PR #77 の標準ローカルCI全65工程が成功。通常マージ後の main `6f0df51` で Rust ワークスペース、UI単体44件、Chromium 14件、文書検査、台帳12件を確認し、採用範囲を完了とした。

<a id="imp-065"></a>

## IMP-065 独立した会話履歴画面の廃止

- 分類: SPEC/UX
- 発生元: 2026-12-06ユーザー決定
- 登録日: 2026-12-06
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R16
- 関連受け入れ条件: AC109
- 関連する改善項目: [IMP-052](#imp-052)、[IMP-056](#imp-056)、[IMP-060](#imp-060)
- 関連ADR: なし
- 関連Issue: なし
- 関連PR: [#180](https://github.com/mikoto2000/Mederium/pull/180)

### 背景・問題

利用者は今の住人を観察できれば十分であり、独立した会話履歴画面は不要と判断した。過去の発言を網羅することや既読・未読の管理を観察の目的としない。

### 改善案

独立した会話履歴画面O02とその遷移入口、専用検索・発話者/種別/ターン範囲フィルター・ページングUIを廃止する。観察画面O01内の既存ログ閲覧・最下部の場合のみ自動追従・過去閲覧中の位置保持・最新位置への復帰は維持する。専用画面の廃止はデータ削除ではない。公開イベントの保存、住人の経験・記憶、推論入力、利用量、永続化、DEV診断を変更しない。既読位置・未読管理の新設も行わない。既存機能の利用範囲を調査し、専用UIのみに不要となった経路だけを整理する。

### 採否・判断根拠

2026-12-06の利用者の明示的な廃止決定を採用とする。IMP-060の完了実績は維持し、後続変更として独立管理する。P1はAIの優先度案。

### 現在の実装状況

現行の通常版の観察ナビゲーションと設定・管理画面を確認した。O02の専用コンポーネント、経路、検索画面はなく、会話は観察画面の `ResourceObserver` に表示される。独立履歴の古い仕様を履歴扱いに改訂した。既存の公開履歴や記憶・永続化は製品コード上そのまま。

### 実装・検証の根拠

[レビュー用ワイヤーフレーム v4](../ui/wireframes/mederium-review-v4.html)。v3を保全し、O02の参照がv4内に残らないことを静的に確認した。製品コードの調査・変更、ブラウザー操作試験は未実施。

観察の通常幅・狭幅を含む画面操作回帰を実施し、公開会話の閲覧位置と最新位置への復帰を確認した。

### 残作業・未検証事項

main統合と採用範囲のFakeブラウザー回帰を完了。実LLM、他OS、利用者データは未検証。

### 更新履歴

- 2026-12-06: 利用者決定を採用／未着手として登録し、レビュー用ワイヤーフレームv4を追加。

- 2026-12-19: 利用者依頼により対応し、観察画面の回帰を確認。

- 2026-12-19: PR #180をmainへ統合し、観察画面内の過去閲覧、位置保持、最新位置への復帰と、独立履歴への入口がないことをFakeブラウザー回帰で確認した。

- 2026-12-28: [#275](https://github.com/mikoto2000/Mederium/issues/275) で通常観察 O01 内の公開履歴検索を実装候補として追加した。独立画面 O02 の廃止の完了記録を継承し、検索の検証状況は [#275 の記録](../verification/issue-275/RUN_RESULTS.md)に記載する。

- 2026-12-28: #275 の独立レビューを受け、公開行動の保存時の名前を検索・履歴表示へ反映し、世界切替中の遅延応答を合成 Chrome で再確認した。#291 統合済み main で関連回帰を実行。#275 は独立再レビュー待ち。[検証結果](../verification/issue-275/RUN_RESULTS.md#独立レビュー指摘の修正と-291-統合回帰)

- 2026-12-24: Issue #218 の別ブランチで同じO01内で公開会話を追加取得し、タブ復帰・新着後に読み位置と最新への導線を検証。 main 統合はレビュー後。 [関連検証](../verification/observation-paging/RUN_RESULTS.md)

- 2026-12-24: Issue #218 の独立レビュー指摘に対応。リサイズ後も過去閲覧を維持し、Endキーで最下部へ移動したときに追従を再開することを確認。 専用ブランチの再レビュー待ち。 [関連検証](../verification/observation-paging/RUN_RESULTS.md#独立レビュー指摘の修正ac3)

<a id="imp-066"></a>

## IMP-066 観察の準備からモデルの応答を確認

- 分類: UX
- 発生元: 2026-12-09ユーザー依頼
- 登録日: 2026-12-09
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R16/R17/R33
- 関連受け入れ条件: AC111/AC112
- 関連する改善項目: [IMP-023](#imp-023)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連Issue: [#88](https://github.com/mikoto2000/Mederium/issues/88)
- 関連PR: #88 の関連PRで追跡

### 背景・問題

観察再開時に同じモデルの案内が住人ごとに出て、利用実績の表から対象を探す操作が必要だった。

### 改善案

準備理由から接続先・登録モデルごとに1つの入口を表示し、同じ登録モデルを使う参加住人の名前を添える。設定の送信先承認とモデルの応答確認を呼び分ける。

### 採否・判断根拠

2026-12-09の依頼に基づき、登録済み箱庭の応答確認導線を採用。持続力の再評価は既存復旧画面へ案内する。

### 現在の実装状況

観察の準備と設定で既存のモデル応答確認ダイアログを共有し、結果の再読込後に準備状況を更新する。main 反映と回帰は関連PRへ記録する。エラー停止後は準備不足の有無にかかわらず、観察画面から参加中の設定済みモデルの応答確認へ進める。

### 実装・検証の根拠

Native の公開スナップショットと Chromium 仮サービスで、接続先の区別、取消、失敗時の未確定履歴、成功後の復旧案内、明示開始を検証する。安全性レビューでは、画面の追加が既存の承認・送信・精算・送信IDを変更せず、公開情報が既登録のモデルIDに限られることを確認する。依存追加なし。

### 残作業・未検証事項

実モデルでの応答確認と他OSは未検証。

### 更新履歴

- 2026-12-10: 利用者の報告を受け、エラー停止時の応答確認への直接導線を復旧。確認・送信承認・観察開始は従来の手順を使用。
- 2026-12-10: 観察の準備理由をボタンとは別の行に移し、停止時の操作ボタンを同じ高さに揃える。
- 2026-12-09: #88 の実装着手を受け採用。機械検証とmainの統合確認に向け検証中。

- 2026-12-19: main `10e7e29` で採用範囲の検証を確認し、完了へ更新。準備画面からモデル別に応答確認でき、同一接続・モデルの住人をまとめ、同名別接続は分離する。復旧、再読込、自動再開の禁止、停止後の応答確認をFakeで再確認。

<a id="imp-067"></a>

## IMP-067 会話と行動の共通プロンプトと体験評価 ver.2

- 分類: SPEC/QUALITY
- 発生元: 2026-12-09ユーザー依頼
- 登録日: 2026-12-09
- 優先度: P0/P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R25/R27
- 関連受け入れ条件: AC57/AC87/AC113
- 関連する改善項目: [IMP-039](#imp-039)、[IMP-032](#imp-032)、[IMP-030](#imp-030)、[IMP-009](#imp-009)、[IMP-010](#imp-010)、[IMP-074](#imp-074)、[IMP-075](#imp-075)
- 関連ADR: なし
- 関連Issue: [#89](https://github.com/mikoto2000/Mederium/issues/89)、[#90](https://github.com/mikoto2000/Mederium/issues/90)
- 関連PR: [#92](https://github.com/mikoto2000/Mederium/pull/92)（実装・検証）

### 背景・問題

体験評価 ver.1 で、同趣旨の発話の反復、人格・口調の同質化、話題の停滞を観察した。

### 改善案

判断と発話に共通の9原則を追加して試す。発話の要否、反復抑制、人格・関係性、自発性と、自然な沈黙を評価する。

### 採否・判断根拠

2026-12-11、利用者が [体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md) を確定し、共通システムプロンプトの改善を正式採用。現行のプロンプトとシミュレーション機構でターン500まで観察する。

### 現在の実装状況

Native の decision-v5 / utterance-v5 に共通指示を実装。[#92](https://github.com/mikoto2000/Mederium/pull/92) で main `9aa304b` にマージし、機械検証とマージ後回帰を記録した。利用者のターン135〜319の評価は31/40（中間31/40、ver.1 19/40）。

### 実装・検証の根拠

[プロンプト契約](../design/PROMPT_SPECIFICATION.md)、[体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md)。凍結ペイロードのロール・版・共通原則とワークスペースを検証する。安全性レビューでは既存の投影、沈黙の選択、発話本文契約、送信許可、上限と会計を維持。依存追加なし。

[Issue #222 の評価器](../experiment-evaluation/EXPERIENCE_EVALUATION_RESULTS.md)で既存8指標を保持し、固定公開成果物の読取と根拠付き集計を合成検証した。IMP-067の採用・検証中は維持し、実モデルでの評価と独立校正を残す。

### 残作業・未検証事項

AIのP0案としてキャラクター固有の口調の維持を追記。人格の違いは表れ始めたが、「ふふ」「ねぇ」「よぉ」などの同質化が残る。人格と口調を分けた評価も候補。利用者は課題を登録し、追加実装を保留した。

対応状況「検証中」は [#90](https://github.com/mikoto2000/Mederium/issues/90) の8指標での比較と条件の照合、および残存課題の確認を指す。元ログと実際の適用ビルドは未確認。ターン500で #89 の8指標を継続し、口調、自然な沈黙、話題の多様性、関係性、約束の再登場などを確認して次の施策を判断する。

[自由入力の対応計画](../verification/prompt-injection/PLAN.md) で、住人間の不自然な指示の伝播と人格の変化がどの程度持続するかを Alpha の生成品質として扱う。長期観察は [Issue #116](https://github.com/mikoto2000/Mederium/issues/116) を参照し、アプリの境界を検証する [IMP-076](#imp-076) と判定を分ける。場の実装と住人の描写の整合性は [IMP-095](#imp-095) で追跡する。

### 更新履歴

- 2026-12-09: #90 の依頼に基づき試験採用として着手し、利用者回答によりマージまでに限定。体験評価は未実施。
- 2026-12-11: ターン319までの ver.2 を確定し正式採用。[#90](https://github.com/mikoto2000/Mederium/issues/90) の受け入れ条件に未確認があるため、対応状況は検証中を維持。
- 2026-12-12: 暫定セキュリティレビューと後続計画を参照に追加。採否・対応状況の更新なし。
- 2026-12-24: #222 の合成検証を根拠に追加。既存8指標を引き継ぎ、採用・検証中を維持。

<a id="imp-068"></a>

## IMP-068 利用実績と復旧の分離・明細のページング

- 分類: UX
- 発生元: 2026-12-10ユーザー体験評価・採用決定
- 登録日: 2026-12-10
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R36
- 関連受け入れ条件: AC114
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-048](#imp-048)、[IMP-053](#imp-053)、[IMP-060](#imp-060)、[IMP-061](#imp-061)、[IMP-066](#imp-066)
- 関連ADR: なし
- 関連Issue: [#93](https://github.com/mikoto2000/Mederium/issues/93)
- 関連PR: [Issue #93の実装PR](https://github.com/mikoto2000/Mederium/issues/93)

### 背景・問題

利用者提示の設定画面では「利用実績と復旧」に確定済みリクエスト明細が大量に並び、モデル応答確認やアプリ情報へのアクセスが悪化する。実績確認と障害復旧の目的は異なる。

### 改善案

利用量タブに世界単位のトークン予算、利用量集計、検索、明細、CSV保存を集約する。明細は有限件数のページングとし、10件初期値・5/10/20件選択を具体化候補とする。期間・接続先・モデルの既存検索条件、判明分の入力/出力/合計、リクエスト数、実測/推定/未確定の区別を保持する。条件変更時は先頭ページに戻し、CSVは表示ページではなく検索対象全体を対象とする。既存ページングがあれば再利用する。

設定タブの復旧には現在対応が必要な処理のみ表示し、対象なしの場合は「復旧が必要な処理はありません。」程度の一行表示とする。対象の原因と必要操作を明示し既存の復旧・確認・承認へ接続する。正常確定済みの明細は並べない。復旧判定は既存Native契約を使い、未確定を0や正常として扱わない。モデル応答確認の通常入口を対象登録モデルの管理欄へ移し、IMP-066/Issue #88の観察準備からの直接導線も維持する。送信先承認と応答確認の区別、明示承認、会計、新IDによる再試行、安全境界を維持する。

新規タブ、設定のdetails/summary折りたたみ、料金換算や分析ダッシュボードは追加しない。保存済み実績・記憶・会計を変更しない。

### 採否・判断根拠

2026-12-10に利用者が分離・ページング・応答確認移設を承認し、Issue化とワイヤーフレーム更新を依頼した。P1と具体的なページサイズはAI案。

### 現在の実装状況

通常版の利用量で10件を既定とし、5・10・20件を選択できる。設定では復旧操作が必要な項目を表示し、応答確認の入口を登録モデルに追加した。

### 実装・検証の根拠

[ブラウザー試験](../../ui/tests/fixtures/resource-ui.html)で、既定件数のRed、検索・ページ移動・件数変更・空結果とCSV、正常100件と精算対象の共存、操作後の空状態、狭幅、観察からの応答確認を検証する。既存Nativeの精算状態と接続準備判定を再利用し、送信・承認・会計経路は既存のまま。依存追加なし。

### 残作業・未検証事項

実LLM、他OS、利用者データでの試験は対象外。

### 更新履歴

- 2026-12-10: 利用者承認に基づき採用／未着手として登録。レビュー用ワイヤーフレームv5を追加。

- 2026-12-10: Issue #93を作成し、レビュー用ワイヤーフレームv5と関連付けた。採用／未着手を維持。

- 2026-12-10: Issue #93の実装とAC114の検証に着手。

- 2026-12-19: main `bdf840c` で採用範囲の検証を確認し、完了へ更新。利用実績の検索・ページ切替・未確定表示・復旧の分離・CSVの範囲をFakeとNative報告試験で確認。

<a id="imp-069"></a>

## IMP-069 接続先ごとの生成リクエスト全体タイムアウト

- 分類: QUALITY/UX
- 発生元: 2026-12-10ユーザー依頼
- 登録日: 2026-12-10
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R38
- 関連受け入れ条件: AC116
- 関連する改善項目: [IMP-034](#imp-034)
- 関連ADR: なし
- 関連Issue: [#95](https://github.com/mikoto2000/Mederium/issues/95) / [#172](https://github.com/mikoto2000/Mederium/issues/172)
- 関連PR: [#98](https://github.com/mikoto2000/Mederium/pull/98) / [#179](https://github.com/mikoto2000/Mederium/pull/179)

### 背景・問題

自己管理のLAN接続先で判断リクエストが2度全体タイムアウトになった。成功回は送信開始から次の住人の送信開始まで106秒かかり、この間隔にはアプリ側の処理も含まれる。失敗回のサーバー処理時間と上限延長の効果は未計測。

### 改善案

接続先ごとに120〜600秒の整数で通常生成HTTPの全体上限を設定する。未設定時は500秒。保存済みの値を優先する。変更は停止中に保存し、次の送信から適用する。自動再送は追加せず、通信・精算の不明状態と復旧条件を維持する。

### 採否・判断根拠

2026-12-10に接続先ごとの設定と既定120秒を採用。後続依頼で製品実装に着手した。2026-12-19に、DGX SparkとDeepSeek V4.1 Flash 1214の組み合わせで生成時間が安定しないという利用者の報告を受け、既定を500秒に変更する方針を採用した。

### 現在の実装状況

接続先詳細で保存でき、発話判断・会話や行動の生成・記憶整理・持続力評価・記憶特性評価に適用する。設定を経路・モデルの確認版から独立させる。利用明細は適用上限、観測できた経過時間、通信の固定分類を実行IDとともに表示する。

### 実装・検証の根拠

接続先別設定、範囲外、既存値の読み込みと競合、150秒の仮想応答、送信件数と停止、固定localhostの生成経路を検証する。観測値は数値と既存の固定分類に限定する。Tokioの既存依存にテスト時のみ仮想時刻機能を有効化。ライセンスと製品依存は従来どおり。

### 残作業・未検証事項

DGX SparkとDeepSeek V4.1 Flash 1214での完了率と待ち時間は未計測。実LLM評価の実施は別承認の範囲とする。

### 更新履歴

- 2026-12-10: 採用／設計中として登録し、Issue #95に採用方針と設計を記録。後続の実装依頼を受けて製品対応に着手。

- 2026-12-19: #172で未設定時の生成全体上限を500秒にする変更に着手。実機での完了率は未検証。

- 2026-12-19: PR #179をmainへ統合。未設定500秒、明示120秒・180秒の優先、専用応答確認との分離を確認した。マージ後のRust関連3件、偽TLS1件、UI54件が通過。

<a id="imp-070"></a>

## IMP-070 発話判断の検証エラーの詳細を実行履歴に保存

- 分類: QUALITY
- 発生元: 2026-12-10ユーザー依頼
- 登録日: 2026-12-10
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R37
- 関連受け入れ条件: AC115
- 関連する改善項目: [IMP-034](#imp-034)、[IMP-007](#imp-007)、[IMP-067](#imp-067)
- 関連ADR: [ADR0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#94](https://github.com/mikoto2000/Mederium/issues/94)
- 関連PR: [#97](https://github.com/mikoto2000/Mederium/pull/97)

### 背景・問題

HTTP成功後の発話判断が契約違反の場合、従来は共通分類の PurposeContract までしか識別できなかった。

### 改善案

発話判断のバリデータが最初の違反を型付きで返す。固定コードと既知フィールド名を実行IDに関連付け、利用量とDEV診断の両方で追跡する。

### 採否・判断根拠

2026-12-10の利用者依頼で本文を保持しない診断方針を採用し、Issue #94の実装に着手した。先にmainへ登録された利用実績・復旧の分離がIMP-068を使用しているため、本項目にはIMP-070を割り当てる。

### 現在の実装状況

最初の失敗条件をSQLiteに保存し、通常版の利用明細とDEVの実行スナップショットへ投影する。従来記録の詳細は空のまま読み込み、過去の粗い分類から違反条件を推測しない。

### 実装・検証の根拠

[パーサーの固定分類試験](../../crates/mederium-desktop/tests/resource_decision_contract.rs)と既知usage付きlocalhost TLSの失敗ターンを検証対象とする。違反値・未知キー名・本文・パーサー例外・認証情報を保存せず、通信・利用・精算・再送の経路から診断書き込みを分離した。依存追加なし。

### 残作業・未検証事項

利用者の過去の不正結果を後から分類することと、実LLMによる発生率の評価は未実施。

### 更新履歴

- 2026-12-10: 採用／設計中として登録し、Issue #94に採用方針とテスト計画を記録。後続の実装依頼を受け、IMP-070として着手。

- 2026-12-19: main `10e7e29` で採用範囲の検証を確認し、完了へ更新。Rustの保存・再読込・不採用時精算の回帰が通過し、Fake利用量一覧で分類とターンIDの表示を再確認。

<a id="imp-071"></a>

## IMP-071 発話判断の限定補正

- 分類: QUALITY
- 発生元: 2026-12-10ユーザー採用・実装依頼
- 登録日: 2026-12-10
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R39
- 関連受け入れ条件: AC117
- 関連する改善項目: [IMP-067](#imp-067)、[IMP-069](#imp-069)、[IMP-070](#imp-070)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連Issue: [#94](https://github.com/mikoto2000/Mederium/issues/94)（診断基盤）
- 関連PR: 作業ブランチ `codex/decision-correction` で追跡

### 背景・問題

発話判断で同じ行動本文のまま種別を変更すると、HTTP成功・精算済みでもターンが停止する。

### 改善案

通常の観察開始で許可された活動の範囲で、失敗を確定する前に同じターン・同じ入力で対象住人の判断だけを各1回補正する。固定指示と新実行IDを使う。

### 採否・判断根拠

利用者が同一ターンでの方式を採用し、`ActivityKindOnlyChange` に限って個別承認なしの補正を許可した。Unknownや終端済みターンの既存復旧は従来の承認・予約条件に従う。

### 現在の実装状況

Nativeの判断フェーズに補正を追加し、初回と補正の実行リンクを永続化する。通常判断の指示は既に継続時のnullペア、変更時の両項目、種別だけの変更禁止を含むため、通常版の `decision-v5` は維持する。補正分は `decision-v5-activity-kind-correction-v1` を使い、体験評価 ver.2 では初回と補正を分けて集計する。

### 実装・検証の根拠

[Nativeターン処理](../../crates/mederium-desktop/src/resource_turn_runner.rs)、[模擬HTTPの試験](../../crates/mederium-desktop/src/resource_driver/tests/registration_contracts.rs)、[情報境界](../design/DIAGNOSTIC_TRACE_FORMAT.md)。追加依存なし。

### 残作業・未検証事項

実モデルでの補正成功率・利用者データ・他OSでの試験は未実施。

### 更新履歴

- 2026-12-10: 利用者レビューにより採用し、専用worktreeで実装着手。

## IMP-072 発話判断の出力上限到達に対する限定補正

- 分類: QUALITY
- 発生元: 2026-12-10ユーザー採用・実装依頼
- 登録日: 2026-12-10
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R40
- 関連受け入れ条件: AC118
- 関連する改善項目: [IMP-069](#imp-069)、[IMP-070](#imp-070)、[IMP-071](#imp-071)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連Issue: [#102](https://github.com/mikoto2000/Mederium/issues/102)
- 関連PR: [#103](https://github.com/mikoto2000/Mederium/pull/103)

### 背景・問題

ターン230はHTTP 200、176.607秒、出力5,000（全て推論）、`Truncated` で停止した。保存済み記録に終了理由がないため、原因は確定していない。

### 改善案

既存の単回補正に固定指示と判定根拠を追加し、設定・送信許可・会計契約を継続する。

### 採否・判断根拠

利用者が、上限到達を識別できる場合の同一ターン内補正を採用した。自動で回復できた場合は利用者の介入を求めない。

### 現在の実装状況

SQLiteに終了根拠と送信上限の固定factを追加し、[PR #103](https://github.com/mikoto2000/Mederium/pull/103) を main `ce2493b` に通常マージした。補正を登録した場合は既存の診断リンクで件数と結果を集計できる。

### 実装・検証の根拠

[応答解析](../../crates/mederium-desktop/src/resource_response.rs)、[ターンの模擬接続試験](../../crates/mederium-desktop/src/resource_driver/tests/registration_contracts.rs)、[診断仕様](../design/DIAGNOSTIC_TRACE_FORMAT.md)。模擬接続先での回復条件と、[観察の自律継続性の評価](../quality/SIMULATION_EVALUATION.md)や[会話体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md)における実モデルの測定を区別する。

マージ前に構造化応答の単体試験3件、模擬接続先17パターン、既存の補正リンクを含むSQLite移行を検証。標準ローカルCI65項目を検証済みhead `e02144c` で通過した。製品Rust463件、診断版248件、模擬500ターン、UI、Clippy、情報境界、文書・台帳を含む。通常マージ後のmainでは検証済みheadと同一のツリーであることを確認し、`cargo test --workspace --locked --offline` の463件、`npm test` の46件、製品境界・文書・台帳検証を再実行した。追加依存なし。差分の自己レビューで計数根拠、送信ガード、別ID・独立会計、本文を保存しない境界を確認した。

### 残作業・未検証事項

実モデルでの回復成功と利用者の体験品質は別の評価として未検証。過去のターン230の終了理由は未確認。有料API・実データでの試験は別の許可を要する。

### 更新履歴

- 2026-12-10: 採用し、Issue #102 と専用worktreeで実装・検証に着手。
- 2026-12-10: PR #103 の標準CI・通常マージ・main回帰を確認し、R40 / AC118 の限定実装を完了。


<a id="imp-073"></a>

## IMP-073 記憶整理プロンプトの簡素化と生成量の評価

- 分類: QUALITY
- 発生元: 2026-12-11ユーザー採用・実装依頼
- 登録日: 2026-12-11
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R23
- 関連受け入れ条件: AC55
- 関連する改善項目: [IMP-036](#imp-036)、[IMP-069](#imp-069)
- 関連ADR: [ADR0016](../adr/0016-summary-targets-and-generation-limits.md)
- 関連Issue: [#109](https://github.com/mikoto2000/Mederium/issues/109)
- 関連PR: [#110](https://github.com/mikoto2000/Mederium/pull/110)、[Phase 3c 検証 #121](https://github.com/mikoto2000/Mederium/pull/121)

### 背景・問題

長時間稼働中に必要となる記憶整理で、生成のタイムアウトが続き、観察に手動復旧が必要になったためP1を提案する。先行調査の対象量は推定4,759、努力目標2,380、送信時の総出力上限50,000トークン。成功4件ではAPI報告の総出力3,081〜6,312、推論1,925〜4,859トークン。タイムアウトした3件で接続先の記録上の生成量は10,272、10,194、15,667トークン。推論と要約の内訳は不明で、300秒に延長しても完了しなかった。推論強度、推論予算、temperature、top_pの明示指定はなかった。

### 改善案

要約指示を外側に集約し、残す情報と圧縮対象を明確化する。圧縮率は努力目標とし、本人の主観と記憶の連続性を保つ。

### 採否・判断根拠

利用者はプロンプト変更を採用した。指示の重複、指示の複雑さ、圧縮目標に対する過剰な検討は仮説で、生成量が増えた原因は未確定。最小の変更で効果を比較できるよう、推論強度・出力上限・タイムアウト等の変更は保留する。[プロダクト原則24〜29](PRODUCT_PRINCIPLES.md)。

### 現在の実装状況

記憶整理の計数・送信を v2 に統一した。v1 の生成経路と旧ジョブ向けの復旧分岐は廃止し、確定済みの記憶と過去の利用履歴を保持する。内側の説明文をシステム指示に集約し、既存の素材・計算式と生成条件を継続する。失敗時の記憶保全、承認・送信・Unknown・会計を既存経路で処理する。

### 実装・検証の根拠

[変更前後のプロンプトと互換性](../design/MEMORY_SUMMARY_PROMPT.md)、[R23 / AC55 の検証対応](../quality/REQUIREMENTS_TRACEABILITY.md#r23--ac55--imp-036)。Responses と Chat Completions の既存 v2 ワイヤSHAと、Nativeの計数・生成・復旧に対する回帰テストを置く。依存追加なし。ローカルCI・差分レビュー・main回帰の結果は関連PRで追跡する。

### 残作業・未検証事項

[Alpha比較計画](../quality/SIMULATION_EVALUATION.md#記憶整理プロンプトの比較評価-imp-073)に記憶品質、生成量、所要時間、観察停止・手動復旧の評価を残す。Phase 3c の比較候補は長期の肥大化改善の基準を満たさず、製品は現行指示を継続する。サイズ制御と重要記憶の保持の両立は Phase 3e で検討する。観測できない内訳は不明として扱う。[用途別推論設定と後続計画](../design/PURPOSE_REASONING.md#後続計画)。

記憶整理後の指示の定着・伝播、整理前後の人格・会話品質は [自由入力の対応計画](../verification/prompt-injection/PLAN.md) の Alpha 評価に接続する。送信承認・世界予算・有限の追加生成と元記憶保全の回帰は [IMP-076](#imp-076) で管理する。

2026-12-13のPhase 3e-3b比較では、現行 `summary-capacity-v1` に本人受取の省略と根拠のない関係補完が残った。v3候補は初回整理で本人受取を改善したが、再統合で根拠のない履行断定と受取の省略が発生し、進行条件で停止した。現行版の維持を推奨し、当時は候補の正式採否を保留した。[第1ラウンドの判定と出典](../../verification/memory-comparison-phase3e3b/SUMMARY_PROMPT_V3_RESULTS.md)。

2026-12-13の利用者判断で、現行 `summary-capacity-v1` を維持し、v2・v3を不採用としてプロンプト比較を終了した。両候補は初回の本人受取を改善した一方、再統合では既存誤情報が残り、出典のない履行断定や状態更新の低下が発生した。指示追加の効果は整理段階によって異なった。現行版の受取省略・根拠のない関係補完は既知課題として残す。[採否と理由](../../verification/memory-comparison-phase3e3b/SUMMARY_PROMPT_DECISION.md)。

### 更新履歴

- 2026-12-11: 利用者がプロンプトのみの改善を採用。Issue #109で着手し、実モデルの比較計画を作成。
- 2026-12-12: Phase 3c の候補を不採用とし、比較用コードを #121 に保持。現行 v2 を維持し、サイズ制御は Phase 3e、推論の製品設定は Phase 3d とした。
- 2026-12-11: 未リリース期間の利用者判断により v1 との送信分岐と旧ジョブ用の復旧を廃止。v2 の生成条件と履歴を保全。
- 2026-12-12: 暫定セキュリティレビューと後続計画を参照に追加。採否・対応状況の更新なし。
- 2026-12-13: [PR #138](https://github.com/mikoto2000/Mederium/pull/138) のv3候補の停止判定と既知課題を追記。採否・対応状況の更新なし。
- 2026-12-13: 容量方式のv1維持・v2/v3不採用を確定。旧候補とG1/G2の資料は保存。IMP-073全体の採否・対応状況の更新なし。

2026-12-12設計訂正: 短期・長期の記憶容量は住人固有とし、作成時の SOUL.md の評価で決定する。世界のLLM利用トークン予算と分離する。12,000／6,000推定トークンは比較基準の候補。Phase 3e-2 の実装着手と Phase 3e-3 の製品検証は、[訂正後の設計と利用者判断](../design/memory-capacity/DECISIONS.md)の確認後に進める。今回の訂正では製品コード・実験基盤を変更していない。

2026-12-12設計確定: [D1〜D7とR5〜R7](../design/memory-capacity/DECISIONS.md)を反映。初期5段階換算表と住人別の移行暫定値を採用。正式な換算値はPhase 3e-3で確認する。評価方式は追補のR5決定を参照。旧案 #127 は #128 に置き換えて未マージで終了。

2026-12-12 Phase 3e-2着手決定: R5は方式Aを正式採用し、持続力評価から独立した記憶特性評価を追加する。方式Cは将来候補。正式な換算値と実モデルの品質検証はPhase 3e-3に残す。

Phase 3e-2の住人別容量・方式Aの製品差分をレビュー用ブランチで作成。決定的な試験結果と残件は実装PRで追跡し、実モデルの評価状況は維持する。

- 2026-12-19: main `10e7e29` で採用範囲の検証を確認し、完了へ更新。Rustの互換Responses隔離fixtureで同一ターンの対象住人だけを限定補正する回帰が通過。

<a id="imp-074"></a>

2026-12-12レビュー追補: [PR #132](https://github.com/mikoto2000/Mederium/pull/132) の R8〜R11 で評価の承認と再起動時の精算表示、技術的圧迫による整理の対象選定、有限再生成の保全を確認する。品質評価・比較検証・採否判断は [Phase 3e-3a〜3e-3c](../design/memory-capacity/PLAN.md) で行う。

2026-12-12検証準備: PR #132 をマージ。住人の記憶特性について [Phase 3e-3a の素材・採点基準とオフライン検証](../../verification/memory-traits-phase3e3a/README.md) を用意した。実モデルによる妥当性確認は承認待ち。連続整理の比較と正式な採否判断は後続工程。

2026-12-12追補: [Phase 3e-1 基本設計・静的評価](../design/memory-capacity/README.md)の設計と試験値を承認。製品反映は Phase 3e-2、正式な既定値・品質の検証は Phase 3e-3。


2026-12-12確定: 合成30素材×3反復の主要評価をPASSとし、記憶特性評価プロンプトv2を正式採用。既存容量と換算表は維持する。実SOUL・他モデルでの評価と新旧整理方式の比較は未実施。[採用記録](../../verification/memory-traits-phase3e3a/ADOPTION.md)

2026-12-13 H1暫定導入の利用者判断。今後の通常整理はH1を既定とする方針を決めた。現在は最新mainの[実装設計と移行計画](../design/memory-capacity/H1_PROVISIONAL_ADOPTION.md)のみで、実装、利用者による実機評価、正式採用は未完了。関連は [研究PR #138](https://github.com/mikoto2000/Mederium/pull/138) と R23／AC55。E11-C1の正式な主観評定、E11-C2およびE9は保留する。

2026-12-13 H1製品実装を専用のドラフトPR #149で検証中。新規観察は空の記憶から開始する。旧観察を持つ世界は保全停止し、利用者DBのリセット、実機での意味品質・運転継続の評価、正式採用は保留する。 [実装・検証結果](../design/memory-capacity/H1_PROVISIONAL_IMPLEMENTATION.md)

2026-12-13 独立レビューで計数済み予約と明示復旧のH1固有の不整合を確認した。実装は検証中。空のDBから始める方針に変更し、旧観察の移行・選択的リセットをマージ条件から外した。 [独立レビューと利用開始手順](../design/memory-capacity/H1_PROVISIONAL_INDEPENDENT_REVIEW.md)

2026-12-13 R4〜R8の修正をドラフトPR #149に反映し、独立再レビュー待ち。H1は引き続き暫定導入の検証中。 [指摘対応報告](../design/memory-capacity/H1_PROVISIONAL_REVIEW_RESPONSE.md)

2026-12-16 R5の残課題を修正し、独立最終レビューはGO。R4〜R8はCLOSED。PR #149でマージ準備完了とし、利用者によるクリーンスタート、正式採用と研究評価は引き続き保留。 [最終独立レビュー](../design/memory-capacity/H1_PROVISIONAL_FINAL_REVIEW.md)

## IMP-074 行動描写の定型化

- 分類: QUALITY
- 発生元: 2026-12-11体験評価 ver.2（AI提案・利用者登録判断）
- 登録日: 2026-12-11
- 優先度: P1（案）
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 未定
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-032](#imp-032)、[IMP-030](#imp-030)、[IMP-067](#imp-067)
- 関連ADR: なし
- 関連Issue: [#90](https://github.com/mikoto2000/Mederium/issues/90)（評価追跡）
- 関連PR: なし（製品実装）

### 背景・問題

戌亥の「肘をついたまま」「くすっと笑って」などが頻出。先行集計の「肘をついたまま」を含む発言は5件から22件（未検証の報告値）。

### 改善案

状態の継続と描写の反復を区別し、同じ状態を毎回説明する定型描写を減らす。

### 採否・判断根拠

会話内容の反復や公開行動の表示と区別して、描写に対する品質課題として登録する。 利用者は課題の登録と継続観察を決定し、施策の採用・実装をターン500の評価まで保留した。優先度はAIの提案値。

### 現在の実装状況

観察に基づく品質候補。追加対応は未着手。

### 実装・検証の根拠

[体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md) の観察事例。元ログと内部状態の照合は未実施。

### 残作業・未検証事項

ターン500で定型描写が増えるか、発話中の描写と公開行動の変化を区別して観察する。

### 更新履歴

- 2026-12-11: 利用者の判断により登録。採否は保留、対応状況は未着手。

- 2026-12-19: 製品変更の保留を維持。IMP-030の保存出力の評価表で、発話中の描写と公開行動の反復を分けて調査する案。

<a id="imp-075"></a>

## IMP-075 場と住人の経過時間の認識

- 分類: QUALITY
- 発生元: 2026-12-11体験評価 ver.2（AI提案・利用者登録判断）
- 登録日: 2026-12-11
- 優先度: P2（案）
- 採否: 保留
- 対応状況: 調査中
- 対応フェーズ: 未定
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-011](#imp-011)、[IMP-051](#imp-051)、[IMP-067](#imp-067)
- 関連ADR: なし
- 関連Issue: [#90](https://github.com/mikoto2000/Mederium/issues/90)（評価追跡）
- 関連PR: なし（製品実装）

### 背景・問題

1ターン3分の仮定では飲み物の用意に14ターン（42分）かかる。場の時間と住人の描写に乖離がある可能性がある。

### 改善案

場の時間と住人の時間感覚の整合を観察する。

### 採否・判断根拠

設定画面の間隔入力とは別に、住人の振る舞いに出る時間認識の課題として登録する。時間仕様の変更は保留。 利用者は課題の登録と継続観察を決定し、施策の採用・実装をターン500の評価まで保留した。優先度はAIの提案値。

### 現在の実装状況

観察に基づく品質候補。追加対応は未着手。

### 実装・検証の根拠

[体験評価 ver.2](../verification/CONVERSATION_EXPERIENCE_V2.md) の観察事例。元ログと内部状態の照合は未実施。

### 残作業・未検証事項

実際の間隔・停止時間・LLMへの時間情報の有無を確認可能な範囲で区別し、ターン500で描写の自然さを評価する。

### 更新履歴

- 2026-12-11: 利用者の判断により登録。採否は保留、対応状況は未着手。

- 2026-12-19: 保留維持を提案。UIの待機時間と箱庭内の出来事の経過を区別し、世界内時刻を追加する前に具体例を集める。

<a id="imp-076"></a>

## IMP-076 自由入力と記憶整理のセキュリティ境界の回帰確認

- 分類: QUALITY/SECURITY
- 発生元: AIによる暫定セキュリティレビュー・2026-12-12利用者の資料整理と計画登録依頼
- 登録日: 2026-12-12
- 優先度: P0（案）
- 採否: 未決定
- 対応状況: 未着手
- 対応フェーズ: Phase 3e 開発中の確認・main 統合後の専用レビュー
- 関連要求: R06/R14/R17/R23/R27/R33/R39/R40（既存契約）
- 関連受け入れ条件: AC39/AC55/AC59〜63/AC95〜100/AC117/AC118（関連）
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-059](#imp-059)、[IMP-061](#imp-061)、[IMP-066](#imp-066)、[IMP-067](#imp-067)、[IMP-070〜072](#imp-070)、[IMP-073](#imp-073)
- 関連ADR: [ADR0016](../adr/0016-summary-targets-and-generation-limits.md)、[ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連Issue: 専用の実装修正Issueはなし。[#94](https://github.com/mikoto2000/Mederium/issues/94) と [#102](https://github.com/mikoto2000/Mederium/issues/102) は既存の診断・補正、[#109](https://github.com/mikoto2000/Mederium/issues/109) と [#116](https://github.com/mikoto2000/Mederium/issues/116) は記憶整理と生成品質の関連項目
- 関連PR: [#127](https://github.com/mikoto2000/Mederium/pull/127)、[#128](https://github.com/mikoto2000/Mederium/pull/128)（登録時点の Phase 3e 実装と設計訂正）

### 背景・問題

自由入力と住人の発話が経験・要約として後続生成へ渡る。記憶整理や容量変更に伴う経路の差で、送信・予算・情報境界・確定済み記憶への影響が変わり得る。コンテキスト超過や不正応答が観察の停止につながる場合もある。これらは後続検証の論点で、今回の限定照合では新たな重大欠陥を確認していない。

### 改善案

既存回帰を再利用し、用途別の承認と世界予算、有限の追加生成・復旧、出力拒否時の状態・利用量、domain 行動上限、記憶への指示の定着、通信と秘密保護を接続して確認する。意味上の誘導や人格変化は既存の Alpha 評価へ接続する。初回配布候補の XSS は既存のリリースゲートで扱う。

### 採否・判断根拠

利用者は資料の整理と計画登録を依頼した。P0 は同意・予算・秘密保護に関わる検証の優先案。個々の対策や仕様変更の採否は検証結果を受けて判断する。

### 現在の実装状況

横断レビューと回帰の追加は未着手。行動上限と transport の既存実装、および用途別ゲートの一部は静的に照合した。関連項目の採否・実装・受け入れ状況はそれぞれの台帳を参照する。

### 実装・検証の根拠

[暫定レビュー・元指摘の一覧](../verification/prompt-injection/SECURITY_REVIEW.md)、[着手・完了条件と検証手順](../verification/prompt-injection/PLAN.md)、[Phase 4 自己レビュー](../verification/phase-4/SECURITY_REVIEW.md)、[通常版 UI 自己レビュー](../verification/playable-ui/SECURITY_REVIEW.md)。

### 残作業・未検証事項

Phase 3e 開発中に採用された実装の同意・予算・記憶の保全と追加生成を確認する。容量・整理の設計と製品実装が main に統合され、その SHA と受け入れ証跡が揃った時点で専用レビューに着手する。各確認事項の合否、不具合の登録、残余リスク、利用者判断と初回配布条件を記録して完了とする。修正が必要になった場合は根拠と影響を示し、別の実装タスクへ登録する。

### 更新履歴

- 2026-12-12: AI の暫定レビューを突合し、利用者依頼により検証計画を未決定／未着手として登録。

<a id="imp-077"></a>

## IMP-077 macOS・Linux の OS キーストア対応

- 分類: FEATURE/SECURITY
- 発生元: 2026-12-12ユーザー要望・[#130](https://github.com/mikoto2000/Mederium/issues/130)
- 登録日: 2026-12-12
- 優先度: 未定
- 採否: 未決定
- 対応状況: 一部実装済み
- 対応フェーズ: 未定
- 関連要求: R09
- 関連受け入れ条件: AC09（関連）
- 関連する改善項目: なし
- 関連ADR: [ADR0009](../adr/0009-platform-independence.md)、[ADR0012](../adr/0012-phase-zero-evidence-and-gates.md)
- 関連Issue: [#130](https://github.com/mikoto2000/Mederium/issues/130)
- 関連PR: なし（製品実装）

### 背景・問題

現行 Alpha で LLM の API キーを保存できるのは Windows の資格情報マネージャーのみ。macOS と Linux の資格情報操作は `CredentialUnavailable` を返すため、キーが必要な接続先を利用できない。

### 改善案

macOS の Keychain と Linux の Secret Service を既存の資格情報アダプターに接続する。接続先ごとにキーの登録・更新・削除を行い、送信時は Rust 側で読み出す。ストアがロック中・利用不可・アクセス拒否の場合はエラーを案内し、平文へフォールバックしない。

### 採否・判断根拠

利用者が対応を要望し、Issue と台帳への登録を依頼した。後続の #130 依頼で OS 資格情報アダプターの実装と隔離検証に着手した。macOS・Linux の製品提供は G6 の判定を要し、採否・優先度・対応フェーズは未決定。

### 現在の実装状況

専用のローカルブランチに macOS Keychain と Linux Secret Service のアダプターを実装した。独立レビューを受け、Linux の一操作内のコレクション範囲と、macOS・Linux の再起動後の世代とストアの対応を修正候補に反映した。Windows は既存のストア設定と保存形式を使用する。main への統合および macOS・Linux の通常シェルの解放は保留。

### 実装・検証の根拠

[資格情報アダプター](../../crates/mederium-desktop/src/credentials.rs)、[セキュリティ設計](../design/SECURITY.md)、[対象別の合成検証と残件](../verification/issue-130/RUN_RESULTS.md)。

### 残作業・未検証事項

隔離した実機で macOS・Linux の永続 CRUD、正常な未登録とロック・拒否・未提供、Windows の基準版からのダミー互換を確認する。実 WebView と保存領域の漏洩検査、Linux 通常シェルの依存問題への対処、G6、修正候補の独立再レビュー・CI・main 統合後の回帰が残る。

### 更新履歴

- 2026-12-12: 利用者の依頼により [#130](https://github.com/mikoto2000/Mederium/issues/130) を未決定／未着手として登録。
- 2026-12-30: #130 の実装・検証依頼により、3 OS の資格情報アダプターをローカル候補に反映。採否は未決定、対応状況は一部実装済み。 [検証記録](../verification/issue-130/RUN_RESULTS.md)
- 2026-12-31: 初回候補 `7b37e349` の独立レビューで Linux の格納先と操作範囲の不一致を確認。修正候補で同一コレクションの CRUD と削除確認を実装し、独立再レビューに引き継ぐ。 [検証記録](../verification/issue-130/RUN_RESULTS.md)
- 2026-12-31: 候補 `14340de` の独立再レビューで、再起動をまたぐ既定ストアの変更時に別ストアの不存在を採用する問題を確認。世代別のストア識別値と削除確認を永続化した修正候補を用意した。 [検証記録](../verification/issue-130/RUN_RESULTS.md)
- 候補 `0669dee9` の独立レビューでアダプターの限定先行統合を確認し、利用者が先行 PR・マージと #130 の継続を承認した。G6 と macOS・Linux の製品提供判断は引き続き未達・未決定。 [先行統合の範囲と検証](../verification/issue-130/RUN_RESULTS.md)

<a id="imp-078"></a>

## IMP-078 SOULの記述量と長期記憶力の評価を切り分ける

- 分類: QUALITY
- 発生元: 2026-12-12利用者登録依頼・Phase 3e-3b
- 登録日: 2026-12-12
- 優先度: 未定
- 採否: 未決定
- 対応状況: 未着手
- 対応フェーズ: 未定
- 関連要求: R23（関連）
- 関連受け入れ条件: AC55（関連）
- 関連する改善項目: [IMP-073](#imp-073)
- 関連PR: [#138](https://github.com/mikoto2000/Mederium/pull/138)

### 背景・問題

実SOULの単発評価1件で長期記憶力5・根拠ありとなった。SOULには過去のエピソードや好み等が豊富だが、本人の長期記憶力を最高段階とする十分な根拠は確認できなかった。背景、思い出、好み、人物関係の豊富さを、本人の長期記憶力と取り違えた可能性がある。

### 改善案

記述量・背景の豊富さだけを変えた合成対照ペアで、根拠不足なら標準評価を維持できるかを確かめる。記憶力を明示した対照ケースも含める。

### 採否・判断根拠

利用者は仮説の登録と当該評価の保留を承認した。原因と対策の採否は未決定。個人のSOUL本文、回答本文、推論過程を追加保存せずに調査設計をレビューする。

### 現在の実装状況

現行の評価プロンプト、パーサー、換算表を使用。再評価・容量補正は未着手。

### 実装・検証の根拠

[Phase 3e-3b パイロット](../../verification/memory-comparison-phase3e3b/PILOT_RESULTS.md)で単発の評価結果と保留理由を記録。

### 残作業・未検証事項

仮説の切り分け、再現性、モデル差、影響範囲は未検証。対照試験の条件と利用枠の承認後に調査する。

### 更新履歴

- 2026-12-12: 利用者依頼で観測結果と原因仮説を登録。採否は未決定、対応は未着手。

<a id="imp-079"></a>

## IMP-079 DEV feature 有効時の通信テスト整合・受信待ちの有限化

- 分類: QUALITY
- 発生元: 2026-12-12利用者登録依頼・Phase 3a最終回帰・[#139](https://github.com/mikoto2000/Mederium/issues/139)
- 登録日: 2026-12-12
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Phase 3a 後続（Phase 3bの開始条件外）
- 関連要求: 未採番
- 関連受け入れ条件: 未採番
- 関連する改善項目: [IMP-005](#imp-005)、[IMP-037](#imp-037)
- 関連ADR: なし
- 関連Issue: [#139](https://github.com/mikoto2000/Mederium/issues/139)
- 関連PR: [#137](https://github.com/mikoto2000/Mederium/pull/137)（発見時の統合回帰）、[#140](https://github.com/mikoto2000/Mederium/pull/140)（登録の原記録）、[#142](https://github.com/mikoto2000/Mederium/pull/142)（実装と検証）

### 背景・問題

Phase 3a のマージ後の main `1d47fb7` で DEV 全ライブラリを試した際、14件の失敗と1件の無期限待機を確認した。通常製品用のソケット試験と DEV の予約必須の契約が混在し、C5 の比較 fixture にも開始に必要な容量が欠けていた。

### 改善案

通常製品はループバックで実際の HTTP を確認し、DEV は RawWire と署名・最終予約付きの HTTPS fixture を使う。受信と応答に期限を設け、構成ごとの試験手順を定義する。

### 採否・判断根拠

登録時の採否は未決定。利用者からの #139 対応依頼により、試験 fixture と CI 工程の改善を採用し着手した。Phase 3b の開始条件には含めない。

### 現在の実装状況

互換応答 fixture、送信拒否時の有限待機、C5 の比較データ、全 DEV ライブラリを対象にする CI 定義を実装した。

### 実装・検証の根拠

Windows 通常 workspace 491件、通常 Tauri 253件、DEV 全ライブラリ278件、Native パイプ15件が成功した。再現、除外条件、承認・予約と通常版の境界レビューを記録した。[検証記録](../experiment-harness-phase3a-regression/DEV_FIXTURE_TESTS.md)。

### 残作業・未検証事項

GitHub Actions は手動無効。Windows のローカル検証を受け入れ根拠とする。実 LLM、有料 API、Windows 以外の実機は検証対象外。

### 更新履歴

- 2026-12-12: 利用者依頼で [#139](https://github.com/mikoto2000/Mederium/issues/139) と IMP-079 を未決定／未着手として登録。Phase 3b の開始条件外とした。
- 2026-12-13: 利用者の対応依頼を受け、検証基盤の変更を採用。IMP-079 の登録内容を #140 から取り込み、並行案件の ID 078 は予約済みとして扱った。#142 の対象構成で受け入れ検証を完了した。

<a id="imp-080"></a>

## IMP-080 世界の削除と新しい世界の作成

- 分類: FEATURE/UX
- 発生元: 2026-12-17ユーザー要望・AI提案・登録依頼
- 登録日: 2026-12-17
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Alpha世界管理
- 関連要求: R41
- 関連受け入れ条件: AC119〜122
- 関連する改善項目: [IMP-017](#imp-017)、[IMP-043](#imp-043)、[IMP-048](#imp-048)、[IMP-049](#imp-049)、[IMP-068](#imp-068)
- 関連ADR: なし（[ライフサイクル設計](../design/WORLD_DELETION.md)）
- 関連Issue: [#155](https://github.com/mikoto2000/Mederium/issues/155)
- 関連PR: [#161](https://github.com/mikoto2000/Mederium/pull/161)

### 背景・問題

現行 Alpha は1データストア1世界・1場で、作成済みの世界を製品UIから削除できない。別の世界観や住人の組み合わせで観察をやり直す際、アプリ共通のLLM接続設定を維持しながら新しい世界を作成する手段がない。

### 改善案

- 世界設定画面に「世界を削除する」を設け、世界名、削除・保持の範囲、不可逆性を示し、利用者の明示確認を求める。
- 明示停止中かつ安全な処理境界に限定する。通信中、未完了ターン・ジョブ、未適用管理操作、未精算、予約、Unknown 等がある場合は拒否し、理由と必要な対応を案内する。承認・精算・隔離・停止の既存契約を維持する。
- WORLD/PLACE、所属住人、記憶・経験、会話・行動履歴および世界固有状態を削除対象とする。アプリ共通の接続先、登録モデル、認証情報、アプリ設定および確定済み利用実績は保持する。
- 削除後は世界未作成状態に戻り、新規作成へ案内する。新世界には新IDを付与し、旧世界の記憶・状態・復旧入力・古い操作・利用実績を誤って引き継がない。自動送信・自動観察再開は行わない。
- Native で安全条件を再検証し、ターン開始・設定更新等との排他、二重操作防止、原子性、途中失敗時のロールバックを確保する。

複数世界の同時保持・切替、アプリ全体の初期化、バックアップ/インポート/エクスポートの新規実装は対象外。既存の本文訂正機能は維持する。

### 採否・判断根拠

登録時は候補。2026-12-17に利用者が、明示確認後の不可逆な世界削除の製品実装と隔離DBでの検証を承認した。P1は登録時の案。採用範囲は一世界の削除と新規登録で、本文訂正は引き続きIMP-049の別操作。

### 現在の実装状況

明示停止・世界ID・設定版・操作世代を照合する削除と、削除後に別IDで新しい世界を登録する導線を実装。確定済み実績は旧世界IDで検索できる。接続設定・資格情報・接続隔離を維持し、不安全な状態では削除を拒否する。

### 実装・検証の根拠

[ライフサイクル設計](../design/WORLD_DELETION.md)、[ネイティブの削除境界](../../crates/mederium-desktop/src/generation2/world_deletion.rs)、[隔離DB回帰](../../crates/mederium-desktop/src/generation2/world_deletion_tests.rs)、[Fakeブラウザ回帰](../../ui/tests/fixtures/resource-ui.html)。会計に結び付くIDと期間参照を保持し、現在の世界から読み出す定義・状態とは分離した。依存追加なし。ブラウザ18ケース、UI単体54件、削除Rust3件、Tauri IPC4件が成功。v51からv52への合成データ移行で世界本文と過去実績を保全し、旧版復元fixtureの移行回帰でも確認した。

### 残作業・未検証事項

検証は隔離DBとFakeのIPCに限定。実利用者DB、実資格情報、実LLM、有料APIは未検証。モデル一覧取得でUnknownが残る場合は削除を拒否し、Unknownの確認手段は後続課題。

### 更新履歴

- 2026-12-17: 利用者の登録依頼により [#155](https://github.com/mikoto2000/Mederium/issues/155) と IMP-080 を未決定／未着手として登録。優先度はP1案とした。
- 2026-12-17: 不可逆な世界削除の実装と隔離DB検証の明示承認を受け、R41・AC119〜122と削除・保全の境界を追加。

- 2026-12-19: PR #161はmain統合済み。基点5ddba56で隔離SQLiteの削除・ロールバック・再起動・古い操作の拒否3件と通常版IPC4件が通過。Playwrightの初期設定シナリオで取消・削除・新規登録と旧利用実績の参照を確認。

## IMP-081 接続先ごとの設定範囲を明示

- 分類: UX
- 発生元: 2026-12-17ユーザー要望
- 登録日: 2026-12-17
- 優先度: 未設定
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Alpha設定改善
- 関連要求: R08/NFR02
- 関連受け入れ条件: AC46
- 関連ADR: なし
- 関連Issue: [#153](https://github.com/mikoto2000/Mederium/issues/153)
- 関連PR: [#158](https://github.com/mikoto2000/Mederium/pull/158)

### 背景・問題

「接続とモデル」で、セクション全体の操作と個々の接続先の操作を見分けづらかった。

### 改善案

接続先名から末尾のモデル操作までを、枠と余白のあるカードにまとめる。

### 採否・判断根拠

2026-12-17の対応依頼により、個別接続先の境界が分かる表示を採用し、実装に着手した。

### 現在の実装状況

接続先の見出しをカードのアクセシブル名に使い、接続先の情報と操作をカード内に表示する。共通の追加操作はカードの外に配置する。

### 実装・検証の根拠

[画面の実装](../../ui/src/ResourceConnections.tsx)、[ブラウザ回帰](../../ui/tests/fixtures/resource-ui.html)。修正前はカードの見出し対応と枠の検査に失敗。修正後は500pxで1件、1182pxで2件の枠・余白・操作の所属を含む18ケースと、UI単体53件が成功した。差分レビューで既存の送信・認証操作の呼出し順と公開情報に変更がないことを確認した。追加依存なし。

### 残作業・未検証事項

FakeサービスとWindows Chromeで検証した。個別OSのTauri実機表示と実API通信は今回の確認範囲外。

### 更新履歴

- 2026-12-17: #153の対応依頼により採用・着手し、PR #158で枠と余白の表示、回帰の証拠を記録した。

- 2026-12-19: PR #158はmain統合済み。基点5ddba56のPlaywrightの接続設定フローで、500pxと1182pxの接続先カードと共通操作の境界を再確認。

## IMP-082 接続設定の失敗原因と対処の案内

- 分類: UX
- 発生元: 2026-12-17ユーザー要望
- 登録日: 2026-12-17
- 優先度: 未設定
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Alpha設定改善
- 関連要求: R08/NFR02
- 関連受け入れ条件: AC46
- 関連ADR: なし（既存の資格情報境界を利用）
- 関連Issue: [#154](https://github.com/mikoto2000/Mederium/issues/154)
- 関連PR: [#159](https://github.com/mikoto2000/Mederium/pull/159)

### 背景・問題

「送信先を承認」と「モデル一覧を取得」に失敗したとき、設定画面の通知だけでは原因と次の確認箇所を判断しづらかった。

### 改善案

確認できた原因を有限のコードでアプリへ伝え、操作名と次の確認・操作を表示する。原因不明時は、その旨と確認できる設定を示す。

### 採否・判断根拠

2026-12-17の対応依頼により、両操作の原因別案内と秘密情報の非表示を採用し、実装に着手した。

### 現在の実装状況

送信経路の確認・承認ではDNS・ネットワーク・経路変更・期限など、モデル一覧取得では承認の不足、資格情報、到達・応答・認証拒否などを案内する。確認できないエラーは固定の案内を表示する。IPCと画面の通知には固定コードと既定の文言を使用する。

### 実装・検証の根拠

[設定画面](../../ui/src/ResourceConnections.tsx)、[経路の観測](../../crates/mederium-desktop/src/resource_driver/operations/routes.rs)、[一覧取得](../../crates/mederium-desktop/src/resource_driver/operations/model_list.rs)、[ブラウザ回帰](../../ui/tests/fixtures/resource-ui.html)。修正前は対象4点で失敗し、修正後のFakeブラウザ回帰18ケースで原因別の文言と未知エラー文字列の非表示を確認した。UI単体53件、製品ビルド、製品境界検査が成功した。ネイティブ回帰はFake DNSと固定ループバックHTTPで、経路変更・HTTP 401・失敗記録・IDの再送拒否を照合する。

差分レビューでAPIキー、外部応答本文、生のエラー文字列を通知に使わず、経路と資格情報の承認要件、GETの単発実行、保存される送信証跡を維持していることを確認した。追加依存なし。

### 残作業・未検証事項

実接続先や実APIキーを使った確認、他OSのTauri実機表示は未検証。

### 更新履歴

- 2026-12-17: #154の対応依頼により採用・着手し、PR #159で原因別の案内と回帰を記録した。

- 2026-12-19: PR #159はmain統合済み。基点5ddba56のPlaywrightの接続設定フローで、承認・一覧の原因別案内と未知の外部エラー文字列の非表示を再確認。

## IMP-083 定義名とテキストファイル表記の統一

- 分類: UX/SPEC
- 発生元: 2026-12-09ユーザー要望
- 登録日: 2026-12-17
- 優先度: 未設定
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: Alpha定義管理
- 関連要求: R01/R34/R10
- 関連受け入れ条件: AC73～76/AC102
- 関連する改善項目: [IMP-044](#imp-044)、[IMP-049](#imp-049)
- 関連ADR: [ADR0011](../adr/0011-portable-markdown-archive.md)
- 関連Issue: [#87](https://github.com/mikoto2000/Mederium/issues/87)
- 関連PR: [#160](https://github.com/mikoto2000/Mederium/pull/160)

### 背景・問題

画面とサンプルの拡張子が混在しており、定義本文にMarkdown記法が必要という印象を与えていた。

### 改善案

画面は WORLD・PLACE・SOUL とし、ファイル名を示す箇所では `WORLD.txt`・`PLACE.txt`・`SOUL.txt` とする。自由記述の本文とUTF-8ファイルの契約を仕様に明記する。

### 採否・判断根拠

2026-12-17の対応依頼により、#87の表示・サンプル・仕様更新を採用し、実装に着手した。

### 現在の実装状況

製品の閲覧・設定・誤記訂正と現行モックの表示を更新した。サンプル7ファイルは内容と階層を保ったまま改名し、ネイティブの組み込みパスを更新した。SQLiteのスキーマ・本文を引き続き利用する。

### 実装・検証の根拠

[定義の契約](../design/IMMUTABLE_DEFINITIONS.md)、[ZIP形式](../design/EXPORT_FORMAT.md)、[組み込みサンプル](../../crates/mederium-desktop/src/catalog.rs)。修正前の名称テストは失敗し、修正後はUI 54件・Fakeブラウザ18ケース・Rustの定義と管理11件・ビルド・文書・製品境界検査が成功。差分で7ファイルの内容一致と、山括弧を含む本文がHTMLとして解釈されないことを確認した。追加依存なし。

### 残作業・未検証事項

単独ファイル取込と ZIP 入出力は仕様を更新した。製品ランタイムの実装・往復検証は将来範囲。

### 更新履歴

- 2026-12-17: #87の対応依頼により採用・着手し、PR #160で表示とファイル名の統一および検証結果を記録した。

- 2026-12-19: PR #160はmain統合済み。基点5ddba56のPlaywrightでWORLD・PLACE・SOULの画面表記、本文の表示、サンプル登録を再確認。単独ファイル取込・ZIPは既存の将来範囲。

<a id="imp-084"></a>

## IMP-084 観察タブと他タブの共通ヘッダーの高さの統一

- 分類: UX
- 発生元: 2026-12-17ユーザー体験評価・登録依頼
- 登録日: 2026-12-17
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-056](#imp-056)、[IMP-060](#imp-060)
- 関連ADR: なし
- 関連Issue: [#162](https://github.com/mikoto2000/Mederium/issues/162)
- 関連PR: [#183](https://github.com/mikoto2000/Mederium/pull/183)

### 背景・問題

利用者から「観察タブだけヘッダーの高さが違うのが気になる」との体験評価があった。タブ切替時の上部レイアウトの視覚的な不統一が問題。実測値・差異の原因は未確認。

### 改善案

観察・箱庭・住人・利用量・設定の共通ヘッダー（上部タブナビゲーション）の高さ・上下余白・タブの垂直位置を揃える。現行レイアウトとCSSを調査し、最小限の修正を行う。既存の左／右タブ配置、世界名、選択表示、会話ログの表示領域を維持し、個別ページのコンテンツの高さを一律に制限しない。狭幅での折り返し・リサイズにも配慮する。

### 採否・判断根拠

利用者が共通ヘッダーの高さ統一を承認。

### 現在の実装状況

タブ行の余白と、狭幅の世界名に必要な1行を画面間で揃えた。設定はアプリ共通の表示を維持する。

### 実装・検証の根拠

500px・1182px の隔離 Fake / Playwright で修正前の失敗、修正後の画面操作18件の成功を確認。実モデル通信なし。

### 残作業・未検証事項

拡大設定・他OSでの表示は未検証。

### 更新履歴

- 2026-12-17: 利用者依頼により [#162](https://github.com/mikoto2000/Mederium/issues/162) と IMP-084 を未決定／未着手として登録。優先度P2案。

- 2026-12-19: Fakeで観察／設定ヘッダーに通常幅約16px、狭幅約7pxの差を確認。共通のタブ行と名称欄を用い、同じ幅で高さを揃える案を提示した。採否は利用者確認待ち。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `f8b1c06` で採用範囲の検証を確認し、完了へ更新。Playwrightの500px・1182pxで観察・設定の高さの一致と既存ナビの表示を再確認。

<a id="imp-085"></a>

## IMP-085 記憶特性評価後の評価待ち表示・操作の不整合

- 分類: BUG/UX
- 発生元: 2026-12-17ユーザー不具合報告・登録依頼
- 登録日: 2026-12-17
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-017](#imp-017)、[IMP-066](#imp-066)、[IMP-073](#imp-073)
- 関連ADR: なし
- 関連Issue: [#164](https://github.com/mikoto2000/Mederium/issues/164)（表示の明確化）、[#187](https://github.com/mikoto2000/Mederium/issues/187)（正常確定後の表示を追跡）、[#313](https://github.com/mikoto2000/Mederium/issues/313)（カード表示と設定詳細）
- 関連PR: [#183](https://github.com/mikoto2000/Mederium/pull/183)

### 背景・問題

利用者から「記憶特性の評価が終わり、招待待ちになっても『記憶特性を評価』のボタンが表示されたまま」と報告された。スクリーンショットでは3名の住人に招待待ち・記憶特性の評価待ち・記憶特性を評価ボタンが表示され、上部通知は持続力評価の結果確認。実際の記憶特性評価の正常確定・利用実績・Native状態は未確認。

### 改善案

持続力評価、記憶特性評価、場への参加を区別し、評価実行・結果の採否・精算・容量確定・Native snapshot・画面表示を照合する。記憶特性評価が正常確定した後は初回評価待ち表示と初回評価ボタンを残さず、準備状況を明確にする。明示再評価の既存契約は維持し、初回評価とは操作を区別する。未評価・暫定・失敗・未精算・Unknownであれば正しい状態と次の操作を表示する。IMP-017の準備状況表示と整合させる。

### 採否・判断根拠

利用者が住人カードの3状態を分ける表示変更を承認。

### 現在の実装状況

持続力・記憶特性・場への参加の状態を個別表示する。登録、容量確定、明示再評価の契約は維持する。

#313 の実装候補では、カードの評価表示を対応が必要な状態に絞り、評価済みの表示・容量・明示再評価を「設定を見る」に配置した。main への反映はこの候補の検証記録で追跡する。 [#313 の検証記録](../verification/issue-313/RUN_RESULTS.md)

### 実装・検証の根拠

500px・1182px の隔離 Fake / Playwright で修正前の失敗、修正後の画面操作18件の成功を確認。実モデル通信なし。 既存の隔離DB試験では容量と精算が再起動後も保持された。

### 残作業・未検証事項

報告時に記憶特性が確定していたかは未確認。正常確定後の再現と必要な修正は [#187](https://github.com/mikoto2000/Mederium/issues/187) で追跡する。

### 更新履歴

- 2026-12-17: 利用者依頼により [#164](https://github.com/mikoto2000/Mederium/issues/164) と IMP-085 を未決定／未着手で登録。優先度はP1案。

- 2026-12-19: 報告画面の通知は持続力評価の完了だった。隔離fixtureで記憶特性評価後の容量・会計の再起動保持、および通常登録の偽TLS回帰を確認した。持続力・記憶特性・参加の表示を分ける案を提示。報告時の記憶特性正常確定は未確認。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `f8b1c06` で採用範囲の検証を確認し、完了へ更新。承認範囲の持続力・記憶特性・参加状態の表示を両幅の隔離画面で再確認。

- 2026-12-31: #313 の明示依頼に基づき、通常時の評価表示を設定詳細へ移す候補を実装した。採否は採用、従来の main で検証済みの対応状況は完了。#313 の候補と統合状況は [#313 の検証記録](../verification/issue-313/RUN_RESULTS.md) で追跡する。

- 2026-12-31: #315 の実マージを基点に、#313 の独立レビューで指摘された別の場の参加状態と、狭幅・拡大時の名前欄を修正して合成回帰した。従来の採用／完了の判定を継承し、#313 の独立再レビューは別途追跡する。 [#313 の検証記録](../verification/issue-313/RUN_RESULTS.md#独立レビューの必須指摘への対応)
- 2026-12-31: #329 の限定候補で、PR #331 の住人カードと設定への導線を狭幅・拡大条件で再検証した。採用／完了。 [#329 の統合回帰](../verification/issue-329/RUN_RESULTS.md#313327-統合後の限定検証)

<a id="imp-086"></a>

## IMP-086 観察画面の中断・停止操作統合とレイアウトのちらつき防止

- 分類: UX
- 発生元: 2026-12-17ユーザー体験評価・案C採用・登録依頼 / [#308](https://github.com/mikoto2000/Mederium/issues/308)
- 登録日: 2026-12-17
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R16
- 関連受け入れ条件: AC109
- 関連する改善項目: [IMP-052](#imp-052)、[IMP-056](#imp-056)、[IMP-084](#imp-084)
- 関連ADR: なし
- 関連Issue: [#165](https://github.com/mikoto2000/Mederium/issues/165)、[#213](https://github.com/mikoto2000/Mederium/issues/213)、[#308](https://github.com/mikoto2000/Mederium/issues/308)
- 関連PR: [#180](https://github.com/mikoto2000/Mederium/pull/180)

### 背景・問題

観察タブ上部の「処理を中断して会話を停止」の有無によってGUIの表示位置が上下にずれ、ちらついて見えるとの利用者報告。ResourceAppでは busy、interrupting、snapshot.busy のいずれかが真の場合にmain先頭へボタンを挿入するため、処理状態の変化に伴い後続コンテンツの配置が変わる構造となっている。

### 改善案

案C: 観察画面の上部に条件付きで挿入される中断ボタンを廃止し、既存の下部の停止コントロールへ処理中断・停止を統合する。処理中でも通常コマンド排他に阻まれず停止を要求できるよう既存のinterrupt/Stop経路、停止確認、連打防止を活用する。待機・処理・停止要求中などで操作可否が変わっても、停止コントロールの位置と観察領域の配置を安定させる。観察以外のタブ・評価・接続確認・ダイアログ中の必要な中断手段も維持する。具体的な配置と状態表示は設計時に確定する。

既存の開始・一時停止・停止の意味、確定済み履歴・記憶・利用実績の保全、未精算・Unknown・予約・承認・再起動後の自動再開禁止などの安全契約は変更しない。全面的なUI再設計は対象外。

#308 では、管理タブの共通上部に残っていた中断ボタンを撤去する。行は箱庭の準備入口が必要なときに限り表示する。観察下部の確認付き停止と、処理中のダイアログ内の専用停止操作を使う。

### 採否・判断根拠

利用者が案Cを指定し、登録を依頼したため採用とする。長時間観察時の視覚的な安定性と操作の集約を重視する。領域だけを確保する案Aと常時無効化表示の案Bは今回の採用範囲外。優先度P1はAI案。実装着手・対応フェーズの判断は別途行う。

### 現在の実装状況

main には #165 の観察下部の確認付き停止がある。#308 の専用ブランチでは、設定など管理画面の共通上部の中断ボタンと、他の操作がない行を撤去した。観察下部および処理ダイアログ内では既存の停止経路を使う。

### 実装・検証の根拠

利用者体験評価、[ResourceApp.tsx](../../ui/src/ResourceApp.tsx) のbusy条件・interrupt・snapshot取得、[ResourceObserver.tsx](../../ui/src/ResourceObserver.tsx) の停止コントロール、[Issue #165](https://github.com/mikoto2000/Mederium/issues/165)。本登録で実装・回帰検証は行っていない。

観察の通常幅・狭幅で、処理中の停止ボタン重複と位置ずれを修正前テストで再現した。修正後は確認取消で送信0件、確定連打で停止1件、処理中の配置安定を確認した。

関連する [#213](https://github.com/mikoto2000/Mederium/issues/213) の専用ブランチで、管理タブの中断を箱庭の準備と共通の行に置き、合成UIで遅延中の連続操作による停止1回、失敗表示、観察の確認付き停止を回帰確認した。詳細は [#213 の検証記録](../verification/garden-actions/RUN_RESULTS.md)。

#308 の候補は、準備入口の表示条件、管理画面と観察の停止導線を合成 UI で検証した。[#308 の検証記録](../verification/issue-308/RUN_RESULTS.md)。

### 残作業・未検証事項

#165 の main 統合と合成ブラウザー回帰は完了済み。#308 はローカル候補の段階で、独立レビュー・CI・main 統合・統合後の回帰が残る。WebView2 実機、実 LLM、他 OS、利用者データは未検証。

### 更新履歴

- 2026-12-17: 利用者の案C採用・登録依頼により [#165](https://github.com/mikoto2000/Mederium/issues/165) と IMP-086 を採用／未着手で登録。優先度はP1案。

- 2026-12-19: 利用者依頼により対応し、観察画面の回帰を確認。

- 2026-12-19: PR #180をmainへ統合。合成fixtureの通常幅と狭幅で、処理中の位置安定、確認取消、停止確認の連打で停止1件、設定タブで中断可能であることを確認。マージ後のUI単体54件・画面操作18件が通過。

- 2026-12-24: 管理タブの中断配置を調整し、既存の停止経路を合成UIで回帰確認。#165 の採用／完了を維持し、#213 はレビューと main 統合待ち。[#213 の検証記録](../verification/garden-actions/RUN_RESULTS.md)。

- 2026-12-31: #308 の管理画面の変更を専用ブランチに実装し、合成 UI で検証。採用を維持し、#308 の統合前検証に合わせて対応状況を検証中へ更新。[#308 の検証記録](../verification/issue-308/RUN_RESULTS.md)。

- 2026-12-24: Issue #218 の別ブランチで過去ページの読み取りを追加し、通常・狭幅の停止操作、復旧画面、操作世代への影響を回帰確認。 main 統合はレビュー後。 [関連検証](../verification/observation-paging/RUN_RESULTS.md)

<a id="imp-087"></a>

## IMP-087 元気の減少速度の緩和（実効容量約2倍の調整案）

- 分類: SPEC/QUALITY
- 発生元: 2026-12-17ユーザー体験評価・登録依頼
- 登録日: 2026-12-17
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R35
- 関連受け入れ条件: AC105〜108
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-062](#imp-062)、[IMP-063](#imp-063)、[IMP-064](#imp-064)
- 関連ADR: [ADR0023](../adr/0023-public-speech-energy.md)（既存契約）
- 関連Issue: [#166](https://github.com/mikoto2000/Mederium/issues/166)
- 関連PR: [#190](https://github.com/mikoto2000/Mederium/pull/190)

### 背景・問題

利用者から、元気が減るのが早すぎるように感じ、元気の値を倍くらいにしてもよいかもしれないとの体験評価があった。IMP-062で消費対象の変更は完了しているため、その後のバランス調整として独立登録する。

### 改善案

持続力別最大容量を約2倍にする案を評価する。現行60,000 / 80,000 / 100,000 / 120,000 / 140,000に対し、120,000 / 160,000 / 200,000 / 240,000 / 280,000を候補とする。AI比較案として、最大容量を維持し発話概算トークンあたりの消費係数435を約半分（218程度）とする方法も検討する。割合ベースの回復・疲労境界では概ね同等の効果が見込め、後者は容量移行を避けられる可能性がある。既存の保存・丸め・会計境界を確認して方式を選ぶ。

持続力3が満タン・回復なしで基準発話を約10回行える程度を比較の目安とする。既存の持続力比率、回復・お手入れ・疲労境界・発話権の意味、正常確定した公開発話本文だけを消費とする契約、世界トークン予算・精算・送信許可を維持する。既存のEnergyBalanceを利用し、汎用設定機能や行動消費・回復の再設計は追加しない。

### 採否・判断根拠

利用者の約2倍という調整案とIssue登録依頼による。P1は観察体験に関わるバランス調整のAI優先度案。2026-12-19に利用者が元気消費量の半減を承認した。容量を変更する案には進まない。

### 現在の実装状況

EnergyBalanceの発話概算トークンあたりの消費を435から218（整数切り上げ）へ変更した。保存済み容量・残量、回復・疲労の規則は維持する。

### 実装・検証の根拠

利用者の体験評価、[EnergyBalance](../../crates/mederium-domain/src/resources/energy.rs)、[IMP-062](#imp-062)の実装と回帰記録、[Issue #166](https://github.com/mikoto2000/Mederium/issues/166)。今回の提案値による実機検証・コード変更は未実施。

### 残作業・未検証事項

main `bbc57d0` で元気ドメイン9件を再確認。Rustワークスペースの既定対象も通過した。実観察での会話頻度・疲労や回復のバランスは未評価。

### 更新履歴

- 2026-12-17: 利用者の体験評価と登録依頼により [#166](https://github.com/mikoto2000/Mederium/issues/166) と IMP-087 を未決定／未着手で登録。優先度はP1案。
- 2026-12-19: 消費量の半減を承認。218単位とし、回復なしの持続力3、基準発話46トークン、短文・空文・残量ゼロを検証項目に設定。実観察での体感は未検証。

<a id="imp-088"></a>

## IMP-088 トークン消費量の用途別分析とコスト要因の特定

- 分類: QUALITY/UX
- 発生元: 2026-12-18ユーザー体験評価・登録依頼
- 登録日: 2026-12-18
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-068](#imp-068)、[IMP-070](#imp-070)、[IMP-073](#imp-073)、[IMP-089](#imp-089)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)（既存契約）
- 関連Issue: [#167](https://github.com/mikoto2000/Mederium/issues/167)（用途別集計）、[#188](https://github.com/mikoto2000/Mederium/issues/188)（運転単位の利用量・請求照合・キャッシュ計測）
- 関連PR: [#185](https://github.com/mikoto2000/Mederium/pull/185)

### 背景・問題

利用者からgpt-6-lunaでの観察時、1日あたり10 USD超になりそうとの体験評価があった。提示単価は入力0.10 USD・出力0.50 USD（100万トークンあたりと仮定）。請求実績・24時間実測・キャッシュ割引の適用状況は未照合。一般利用者が常時観察を続けられるよう、実際のトークン消費要因を特定する必要がある。

### 改善案

現行実行台帳・利用実績・CSV・診断を優先利用し、発話判断、会話・行動生成、記憶整理、持続力評価、記憶特性評価、モデル応答確認、入力計数・モデル一覧等を既存の実行目的に即して分類する。期間・世界・接続先・モデル・用途別に回数、入力、出力、合計、キャッシュ読込内数、推論内数と利用量根拠を集計し、1ターン/1時間/1日あたりの消費と主要因を比較する。補正・再生成・失敗・復旧の実消費も含める。

報告済みキャッシュ率は対象入力の加重比とし、内訳欠落と対象範囲を明記する。キャッシュ・推論内数は二重加算せず、未報告やUnknownを0とみなさない。最新有効usage・精算・世界予算対象範囲を既存正本と照合し、入力計数APIの報告数と生成使用量を混同しない。キャッシュ書込等は利用可能な根拠と既存API契約に従う。必要な不足項目のみ最小限補い、料金試算は単価・割引・条件を明記した分析資料に限定する。通常製品への料金表・通貨予算・別会計台帳の追加は対象外。本文・SOUL・記憶・認証情報を追加収集しない。

### 採否・判断根拠

利用者が、選択した期間・モデル・用途を横断する読み取り専用集計を承認。

### 現在の実装状況

既存の利用量検索で保存済み実行の用途を集計キーに追加した。ページ外を含む検索範囲全体を集計し、未確定・未報告・明示ゼロを区別する。入力計数・一覧取得を生成と分け、キャッシュ入力と推論出力は内数として扱う。既存の会計とCSV形式を維持。

### 実装・検証の根拠

隔離SQLiteで同一モデルの用途分割、ページ・期間の境界、未知量、精度と情報境界を確認。Chrome Fakeの利用量画面で日本語の用途と既知・未報告の内数を検証。実モデル通信なし。

### 残作業・未検証事項

運転単位の利用量・請求照合・キャッシュ比較の測定条件は [#188](https://github.com/mikoto2000/Mederium/issues/188) で追跡する。キャッシュ最適化の採否は [IMP-089](#imp-089) で扱う。

### 更新履歴

- 2026-12-18: 利用者依頼により [#167](https://github.com/mikoto2000/Mederium/issues/167) と IMP-088 を未決定／未着手で登録。優先度はP1案。

- 2026-12-19: 利用者のローカル利用実績を本文を取得せず集計できることを確認した。判明した入力・出力・合計とUnknownを区別し、費用は未推定。期間・モデル・用途別に比較可能にする表示案は採否確認待ち。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `bdf840c` で採用範囲の検証を確認し、完了へ更新。隔離SQLite 5件と両幅で利用量検索範囲、ページ切替、表示、精度、未知値を確認。

<a id="imp-089"></a>

## IMP-089 プロンプトキャッシュの最適化と入力コスト削減

- 分類: QUALITY
- 発生元: 2026-12-18ユーザー登録依頼・AI提案
- 登録日: 2026-12-18
- 優先度: P1（案）
- 採否: 未決定
- 対応状況: 検証中
- 対応フェーズ: IMP-088分析後（案）
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-088](#imp-088)、[IMP-068](#imp-068)、[IMP-070](#imp-070)、[IMP-073](#imp-073)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)（既存契約）
- 関連Issue: [#168](https://github.com/mikoto2000/Mederium/issues/168)
- 関連PR: [#206](https://github.com/mikoto2000/Mederium/pull/206)（オフライン計測）

### 背景・問題

放置観察型のMederiumでは各ターンで住人の判断等を繰り返し生成する。固定指示、WORLD、PLACE、SOUL等の共通部分が頻繁に送信される場合、接続先が対応するプロンプトキャッシュを有効活用することで入力コストや処理時間を削減できる可能性がある。現行の実際のキャッシュヒット率、改善余地、料金削減額は未確認。

### 改善案

IMP-088の分析を先行し、対象用途・モデル・接続先を絞る。実際に送信されるペイロードで固定部分と変動部分の順序・安定性を調査する。AI比較案として固定システム指示、WORLD、PLACE、本人SOUL等の安定部分を前方、ターン、時刻、行動・元気、直近経験等の可変部分を後方に置く構成を検討する。ただし役割境界、凍結入力、情報の意味・範囲、出力契約を維持し、不要な並べ替えを強制しない。

接続先ごとのキャッシュ対応・一致条件・最小長・寿命・読込/書込課金と現行API-2/API-4の契約を確認する。未対応・不明な経路でも通常動作を維持する。明示キャッシュキー・保持期間・外部保存条件の変更は別途判断し、store:false等の現行情報境界を維持する。出力の再利用や利用者間・住人間・世界間の機密混同は防止し、本文・記憶・認証情報の追加記録、ウォームアップ用の追加送信、ターン頻度・リトライ・記憶整理仕様の変更は対象外。

### 採否・判断根拠

2026-12-21の利用者の指示で、発話判断・発話生成の単一USER内で固定4項目を先頭に置く変更を実装・検証対象とした。用途の選定は[IMP-088の用途別集計（PR #185）](https://github.com/mikoto2000/Mederium/pull/185)に基づく。メッセージ分割案は単一USER内の並べ替えに置き換えた。改善全体の正式採否は未決定、優先度P1は案。

### 現在の実装状況

通常観察の [FrozenResourcePayload::context_payload](../../crates/mederium-desktop/src/resource_payload.rs) で、USER の順序を `name → soul → world → place → currentActivity → experiences → ownDecision → participants` にする。SYSTEM、既存の値と配列順、メッセージ数、プロンプト版、凍結と SHA の契約を保つ。専用作業枝で実装し、統合前に検証する。

### 実装・検証の根拠

利用者のコストに関する体験評価、[IMP-088](#imp-088)（先行分析）、[Responses API互換設計](../design/responses-api-compatibility/DESIGN.md)、[Issue #168](https://github.com/mikoto2000/Mederium/issues/168)。登録時の製品コード・設定変更・実モデル送信はなし。

2026-12-21の承認範囲として、製品の互換 Responses 抽出と判断検証を共用するオフライン計測入口を用意した。合成で受理と拒否、usage の欠落・ゼロ・正を比較する。採否は最適化の本体について未決定。 [計測入口と検証](../../verification/prompt-cache-measurement/README.md)

隔離 TLS Fake で、通常観察からの判断・発話の送信数と USER の順序を確認した。合成ワイヤ試験では Responses の計数・生成と互換 Chat のロール列と USER が一致し、行動と経験の更新時の USER 共通 UTF-8 プレフィックスは両用途で19バイトから89バイトになった。既存の投影を再利用し、本文記録、外部保存設定、資格情報処理、依存関係の追加はない。

### 残作業・未検証事項

統合前に独立レビューを行う。今回の並べ替えについて実配備のキャッシュ読込、料金、応答時間、生成品質は未確認。別途承認された有限予算内で同一モデル・設定・代表素材による比較を行う場合は、キャッシュ読込率、入力・出力・推論量、料金試算（書込料金・適用単価・欠落明示）、応答時間、正常終了率と生成品質を評価する。内数を二重計上せず、未報告と0を区別する。検証結果と採否を記録し、関連仕様・要求・ACを必要に応じ更新する。

### 更新履歴

- 2026-12-18: 利用者依頼により [#168](https://github.com/mikoto2000/Mederium/issues/168) と IMP-089 を未決定／未着手で登録。優先度P1案、IMP-088分析後に対応する案。

- 2026-12-19: IMP-088により、今回の記録で入力への寄与が大きい発話判断と会話・行動生成を比較候補とした。同一条件でキャッシュ読込・入力利用量と品質を比較する案。最適化の実装・外部試行は未実施。

- 2026-12-21: #168 の次の着手範囲に従い、オフラインの測定・製品間の判定共通化を進めた。最適化の採否は未決定。

- 2026-12-21: 利用者の方針変更に従い、単一 USER の固定項目先頭化を専用枝に実装し、隔離 Fake で検証。対応状況を検証中へ更新。

<a id="imp-090"></a>

## IMP-090 「お手入れを受け付けました。」などの操作成功通知が消えない

- 分類: BUG/UX
- 発生元: 2026-12-18ユーザー不具合報告・登録依頼
- 登録日: 2026-12-18
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-053](#imp-053)、[IMP-064](#imp-064)、[IMP-086](#imp-086)
- 関連ADR: なし
- 関連Issue: [#169](https://github.com/mikoto2000/Mederium/issues/169)
- 関連PR: [#183](https://github.com/mikoto2000/Mederium/pull/183)

### 背景・問題

利用者から「お手入れを受け付けました。」が一度表示されると消えないとの報告。放置観察中に古い成功通知が画面上を占有し続け、画面・世界切替後に誤認する可能性もある。

### 改善案

一時的な操作成功通知は適切な時間（例: 5秒、設計時に確定）で自動消去し、必要に応じ閉じる操作を用意する。お手入れ固有の特例ではなく共通通知機構として対処する。重要な結果・次の操作を要求する案内、エラー、予算警告、復旧・処理中の状態は一律に自動消去しない。通知の表示寿命とコマンド完了状態を区別し、既存のActionDialogの自動閉鎖・失敗時のエラーフォーカスを維持する。通知の表示・非表示時に観察領域の位置がずれてちらつく問題（IMP-086）にも配慮する。元気回復やお手入れの適用タイミング、外部送信なしの既存仕様は変更しない。

### 採否・判断根拠

利用者が一時的な操作成功通知を4秒で消去することを承認。

### 現在の実装状況

成功通知に消去タイマーを設定し、別コマンドの世代と照合する。停止・中断通知、エラー、予算と復旧の状態表示はタイマーの対象外。

### 実装・検証の根拠

500px・1182px の隔離 Fake / Playwright で修正前の失敗、修正後の画面操作18件の成功を確認。実モデル通信なし。

### 残作業・未検証事項

他OS、支援技術ごとの読み上げは未検証。

### 更新履歴

- 2026-12-18: 利用者依頼により [#169](https://github.com/mikoto2000/Mederium/issues/169) と IMP-090 を未決定／未着手で登録。優先度P2案。

- 2026-12-19: Fakeでお手入れの成功通知がポーリングとタブ往復を経ても残ることを確認した。成功通知だけを約4秒で消す案を提示。採否は利用者確認待ち。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `f8b1c06` で採用範囲の検証を確認し、完了へ更新。Playwrightの観察2幅でお手入れ通知の表示と約4秒後の消去を再確認。

<a id="imp-091"></a>

## IMP-091 観察停止原因と再開に必要な操作の明示

- 分類: BUG/UX
- 発生元: ユーザー体験評価・登録依頼
- 登録日: 2026-12-18
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-034](#imp-034)、[IMP-052](#imp-052)、[IMP-053](#imp-053)、[IMP-068](#imp-068)、[IMP-070](#imp-070)、[IMP-086](#imp-086)、[IMP-090](#imp-090)
- 関連ADR: なし
- 関連Issue: [#170](https://github.com/mikoto2000/Mederium/issues/170)
- 関連PR: [#184](https://github.com/mikoto2000/Mederium/pull/184)

### 背景・問題

利用者から、観察が停止した際に何故停止したかが分からないため、停止原因を表示してほしいとの報告。画面にはターン507までの会話履歴、「ひと休み」、接続・モデル・世界上限・住人準備の包括的な確認案内と「参加中の住人の準備を確認してください。」、無効な再開ボタンが表示されていた。停止の直接原因は報告画面だけでは未確定。常時介入を前提としない観察ゲームで、利用者が原因の特定に複数画面や診断ログを調査しなければならない点を改善する。

### 改善案

観察画面に停止の直接原因と現在の再開阻害条件を区別して日本語表示する。手動停止・一時停止、予算による休眠、異常停止、再起動後の状態を区別する。根拠がある場合は停止時刻・ターン、該当用途、対象住人・モデル・接続先の表示名、安全な失敗分類、次の操作を示す。不明の場合は推測せず詳細不明と表示する。既存の準備確認・復旧・利用量・モデル設定への導線を活用し、必要な箇所に直接進めるようにする。既存の安全な診断・実行台帳・準備理由を優先して活用し、不足情報のみ最小限補う。

停止原因は一時的な操作成功通知と別に保持し、ポーリングや別操作で失わず、復旧・世界切替・再開・再起動時に古い原因と現在の状態を混同しない。レイアウトの安定性に配慮する。秘密情報・認証情報・非公開の記憶・応答/推論本文を露出しない。既存の予算・精算・復旧・停止・再開ゲートと無断再送防止を維持する。

### 採否・判断根拠

利用者が、停止の直接原因と再開時点の条件を分け、該当する復旧先を案内する設計・実装を承認。

### 現在の実装状況

Native は既知の通信・タイムアウト・応答不適合・中断・予算等を固定分類で返す。原因未分類は詳細不明と表示し、再開条件は現時点のNative準備状態から独立して表示する。予算・設定・復旧・応答確認には既存の操作を利用する。

### 実装・検証の根拠

Native 分類を単体試験で確認。500px・1182px の Fake ブラウザーで不明、タイムアウトと住人準備不足の共存、予算不足から予算への案内、復旧後の準備理由の消去を検証する。実LLM通信なし。

### 残作業・未検証事項

停止理由の新規永続化と利用者データの過去原因復元は対象外。

### 更新履歴

- 2026-12-18: 利用者依頼により [#170](https://github.com/mikoto2000/Mederium/issues/170) と IMP-091 を未決定／未着手で登録。優先度P1案。

- 2026-12-19: 通常ターンの異常終了が広い範囲でNativeのGateClosedに集約されることを確認した。取得できる停止の直接原因と現在の再開条件を分ける修正案を提示。採否は利用者確認待ち。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `10e7e29` で採用範囲の検証を確認し、完了へ更新。Rustワークスペース、Tauri IPC、UI単体および統合後の両幅の隔離復旧試験が通過。

<a id="imp-092"></a>

## IMP-092 推論強度チェックボックスと項目名の対応を明確化

- 分類: BUG/UX
- 発生元: 2026-12-19ユーザー体験評価・登録依頼
- 登録日: 2026-12-19
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: 未採番（候補）
- 関連受け入れ条件: 未採番（候補）
- 関連する改善項目: [IMP-017](#imp-017)、[IMP-081](#imp-081)
- 関連ADR: なし
- 関連Issue: [#177](https://github.com/mikoto2000/Mederium/issues/177)
- 関連PR: [#183](https://github.com/mikoto2000/Mederium/pull/183)（推論強度）、[#189](https://github.com/mikoto2000/Mederium/pull/189)（全画面）

### 背景・問題

利用者から「項目とチェックボックスの対応付けが取りにくい」との体験評価。設定の「API形式とモデル情報を確認」ダイアログ内「接続先の仕様で確認した推論強度」で、チェックボックスが中央付近、項目名が左側の次の行に表示されているため、どの項目を選択しているか分かりづらく誤操作のおそれがある。

### 改善案

チェックボックスと項目名を同じ行に近接配置し、縦方向の位置と間隔を揃える。既存のlabel/inputの意味的な対応、ラベルクリック、キーボード・読み上げ操作を維持する。狭幅・拡大・ラベル折り返しでも対応が崩れないようにする。既存のcheckbox-field用スタイルの再利用を優先し、purpose-reasoning内の既存セレクタとの競合に注意する。通常入力・用途別セレクトの幅や他画面の表示は維持する。推論強度・確認根拠・保存・無効化条件・送信許可・API通信の仕様は変更しない。

### 採否・判断根拠

利用者が推論強度の配置修正を承認し、後続依頼で通常製品の全画面のチェックボックスへ対象を拡大した。

### 現在の実装状況

共通のチェックボックス用レイアウトを、推論強度7項目、住人登録の持続力評価、上限なし予算の同意、残量通知、WORLD・SOUL訂正の同意、モデル登録・編集の世界予算計上に適用する。折り返したラベルは先頭行にチェックボックスを揃える。

### 実装・検証の根拠

500px・1182px の隔離 Fake / Playwright で修正前の失敗、修正後の画面操作18件の成功を確認。実モデル通信なし。

### 残作業・未検証事項

Windowsの隔離Chromeで500px・1182pxの通常表示、ラベル文字の200%拡大、ラベルクリック、フォーカス、キーボード操作を検証対象とした。他OS、OSの拡大設定、スクリーンリーダーの実機は未検証。

### 更新履歴

- 2026-12-19: 利用者依頼により [#177](https://github.com/mikoto2000/Mederium/issues/177) と IMP-092 を未決定／未着手で登録。優先度P2案。
- 2026-12-19: 利用者の追加依頼で他画面への影響を静的調査し、5種類の追加候補・検証条件を [#177](https://github.com/mikoto2000/Mederium/issues/177) に追記。採否・優先度・対応状況は維持。

- 2026-12-19: Fakeの通常・狭幅で推論強度のチェックボックスとラベルが別行になることを再現。チェックボックスを固有幅にしラベルと揃える案を提示。採否は利用者確認待ち。

- 2026-12-19: 利用者の採用判断とローカル検証を反映。

- 2026-12-19: main `f8b1c06` で採用範囲の検証を確認し、完了へ更新。両幅で既存の保存・用途別推論設定を含むPlaywrightの回帰を再確認。
- 2026-12-19: 利用者の指示で [#177](https://github.com/mikoto2000/Mederium/issues/177) の追加5種類を実装範囲に含めた。表示とDOMのラベル関連付けを検証し、既定値・同意・送信条件は維持した。

<a id="imp-093"></a>

## IMP-093 対応確認に基づく新規モデルのResponsesと非推論の初期選択

- 分類: UX/SPEC
- 発生元: 2026-12-19利用者依頼 / [#178](https://github.com/mikoto2000/Mederium/issues/178)・[#210](https://github.com/mikoto2000/Mederium/issues/210)
- 登録日: 2026-12-19
- 優先度: P2
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R08/R16/R33
- 関連受け入れ条件: AC46/AC95（関連）
- 関連する改善項目: [IMP-048](#imp-048)、[IMP-081](#imp-081)、[IMP-092](#imp-092)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)（既存契約）
- 関連Issue: [#178](https://github.com/mikoto2000/Mederium/issues/178)、[#210](https://github.com/mikoto2000/Mederium/issues/210)
- 関連PR: [#191](https://github.com/mikoto2000/Mederium/pull/191)

### 背景・問題

新しいモデルで、確認済みのAPI形式と用途別推論設定を何度も手入力する負担を減らす。

### 改善案

同一接続先の同一モデルIDに適用される現在の根拠がある場合にResponsesを初期選択し、非推論に対応していれば記憶整理だけを非推論にする。

### 採否・判断根拠

2026-12-19に利用者が #178 の対応を依頼。2026-12-24に #210 の限定実装と合成検証を依頼。#178 の採用を維持する。#210 の実接続先の判定規則は独立レビューに委ねる。

### 現在の実装状況

一致する保存済みのモデル・接続と版の確認を再利用する。判断できない場合はChat Completionsと既定を初期選択する。初回に使用者がResponsesを選び非推論対応を確認した場合は、未編集の記憶整理欄だけ非推論を選択する。既存の用途別設定、明示保存、送信承認を維持する。

#210 は停止中・明示承認の API 形式確認を専用ブランチに実装した。適合応答と確定済み利用量を候補に使う。追加の none 確認で推論トークンの明示0を確かめた場合に、記憶整理欄の非推論を提案する。 独立レビュー後は実測根拠を記憶整理の用途に限定し、通常版の確認画面は Responses と任意の none を対象とする。

### 実装・検証の根拠

main `955f2f9` でUI単体55件、両幅の設定4件、Fake Nativeワイヤ1件が通過し、記憶整理にだけ非推論が付くことを確認した。接続URLやモデル一覧取得自体を対応根拠にしない。 #210 は合成ワイヤ、会計、登録画面を検証した。 [実行記録](../verification/model-format-check/RUN_RESULTS.md)

### 残作業・未検証事項

#210 の指摘修正は独立再レビューに合格した。#218 を取り込んだ統合候補の独立レビュー、統合、統合後回帰、実接続先の形式非対応を断定できる根拠の確認が残る。実モデルの検証は別承認の範囲。

### 更新履歴

- 2026-12-19: #178の実装依頼により登録し着手。
- 2026-12-19: #191をmainへ統合し、承認された設定機能の検証を完了。
- 2026-12-24: #210 の実測による候補提示を専用ブランチで実装し、追加分を検証中とした。
- 2026-12-24: #210 の独立レビュー指摘を受け、実測の用途を記憶整理に制限し、通常版の Chat 追加承認表示を取り除いた。main の #212 を含む状態で再検証する。 [再レビュー用の記録](../verification/model-format-check/RUN_RESULTS.md#独立レビュー指摘への修正)
- 2026-12-24: #210 の指摘修正が独立再レビューに合格。#218 を含む最新 main を専用ブランチへ取り込み、通常回帰を再実行した。 [統合候補の検証](../verification/model-format-check/RUN_RESULTS.md#218-統合後の再検証)

<a id="imp-094"></a>

## IMP-094 ユーザー操作によらない観察停止のOSネイティブ通知

- 分類: UX/FEATURE
- 発生元: 2026-12-19利用者要望
- 登録日: 2026-12-19
- 優先度: P1
- 採否: 採用
- 対応状況: 完了
- 対応フェーズ: P4後改善
- 関連要求: R43
- 関連受け入れ条件: AC124〜127
- 関連する改善項目: [IMP-091](#imp-091)、[IMP-052](#imp-052)、[IMP-086](#imp-086)
- 関連ADR: なし
- 関連Issue: [#193](https://github.com/mikoto2000/Mederium/issues/193)、正式配布時の AC127 検証 [#195](https://github.com/mikoto2000/Mederium/issues/195)
- 関連PR: [#194](https://github.com/mikoto2000/Mederium/pull/194)（main `2e22bbe` に通常マージ）

### 背景・問題

基本放置・断続観察の利用形態では、ユーザー操作以外の原因で観察が停止したことに気づきにくい。IMP-091の画面内停止理由表示だけでは、別の作業中や最小化時に利用者へ知らせられない。利用者はOSネイティブ通知を希望した。

### 改善案

観察中から非手動の停止・休眠・復旧必要状態へ移った際に、OSネイティブ通知を一度だけ発行する。通信失敗・タイムアウト・応答不適合・予算上限等を候補とし、既存の状態・停止原因分類で対象を具体化する。手動停止・一時停止・正常終了・正常沈黙・通常待機・処理中・継続可能な一時エラーは対象外。再描画・再取得・再起動での重複を防ぎ、再開後の別の停止は新たに通知する。

IMP-091の原因分類と復旧導線を再利用し、世界の表示名、確定した停止理由、不明時は詳細不明、確認先を最小限示す。通知不許可・非対応・配信失敗でも観察画面の表示と復旧・会計を維持する。通知クリックは自動再開を伴わない。通知に資格情報、非公開記憶、プロンプト、応答本文等を含めない。

既存Tauri構成とOSの通知権限・配信可否を調査し、Windowsの通常版で最小化・非アクティブ時の通知を優先検証する。macOS/Linuxの差異、通知のオン／オフと既定値は設計時に確認する。アプリ強制終了・電源断などを外部から監視するサービスは対象外。

### 採否・判断根拠

2026-12-19: 利用者が通常版のOSネイティブ通知を正式採用。基本放置・断続観察の体験を支える機能として優先度P1。通知対象・権限・設定とOS対応の詳細は実装前調査で確定する。既存画面の停止理由表示を維持する。

### 現在の実装状況

Windows の通常版に Native 停止通知と観察への導線を実装し、PR #194 を main に統合した。独立再レビュー GO、R1〜R6 解消、統合済みツリーの回帰成功により、現在の Windows 向け製品機能を完了とする。画面内の停止理由表示は IMP-091 のまま。既定は OS の設定に従う。[通知設計](../design/OBSERVATION_STOP_NOTIFICATION.md)

### 実装・検証の根拠

承認 HEAD と main の統合済みツリーが完全一致した。R43・AC124〜126 は合格。Native の遷移試験は Fake 通知先・時計・隔離DBで実施し、画面のクリック受信はブラウザーの隔離サービスで確認した。独立レビューの反例、修正および main 回帰を検証記録に保全。[実行結果](../verification/observation-stop-notification/RUN_RESULTS.md)

### 残作業・未検証事項

AC127 は部分確認。Windows 隔離実機の最小化時と別アプリ前面時の通知履歴は確認済み。バナー目視・正式配布ID・最終修正後の OS 上の実クリックは未検証として [#195](https://github.com/mikoto2000/Mederium/issues/195) で追跡する。macOS・Linux の製品実機は未検証で、既存の G6 の範囲。

### 更新履歴

- 2026-12-19: 利用者要望により [#193](https://github.com/mikoto2000/Mederium/issues/193) とともに登録。優先度P1案、未決定／未着手。
- 2026-12-19: 利用者判断により採用・P1へ更新。実装依頼予定、対応状況は未着手を維持。

- 2026-12-19: 通常版の Native 発火条件・Tauri 通知・観察への導線を実装し、対応状況を検証中に更新。

- 2026-12-19: 独立レビューの `375b4f5` に対する **NO GO** を記録。P1 4件と P2 2件を同PRで追跡し、修正後は新しい HEAD を独立再レビューする。

- 2026-12-19: R1〜R6 の反例をテスト化して修正。製品コード `415b50f` の独立再レビューは **GO**。別途承認と main 統合後の回帰を待つため、対応状況は検証中を維持。

- 2026-12-19: 利用者承認に基づき PR #194 を通常マージ。main `2e22bbe` が承認ツリーと完全一致し、統合後回帰が成功。採用を維持し、現在の Windows 向け製品機能の対応状況を完了へ更新。AC127 の配布時検証は [#195](https://github.com/mikoto2000/Mederium/issues/195) に継続。

<a id="imp-095"></a>

## IMP-095 現在の場と住人の描写の空間的整合性

- 分類: SPEC/QUALITY
- 発生元: 2026-12-20利用者依頼
- 登録日: 2026-12-20
- 優先度: P1
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R25/R27
- 関連受け入れ条件: AC57/AC113
- 関連する改善項目: [IMP-067](#imp-067)、[IMP-094](#imp-094)
- 関連ADR: なし
- 関連Issue: [#116](https://github.com/mikoto2000/Mederium/issues/116)
- 関連PR: [#199](https://github.com/mikoto2000/Mederium/pull/199)（空間前提の実装・オフライン検証）

### 背景・問題

932ターンで区切った長期観察で、住人が実装上の場に留まりながら退出や帰り道を現在の事実として描写し続けた。H1との因果関係は未確認。基点は [#116](https://github.com/mikoto2000/Mederium/issues/116) と [研究ノート](../../verification/memory-comparison-phase3e3b/RESEARCH_NOTE.md)。

### 改善案

判断と発話にテラリウムの空間前提を共有する。会話の終了、場内の自発的な活動や沈黙、場外の過去・予定・想像は許容する。

### 採否・判断根拠

2026-12-20の利用者依頼で共通プロンプトへの適用を決定。対象は実装上の場と描写の整合性。

### 現在の実装状況

Native の新規判断・判断補正・発話に v6 を実装した。旧版の凍結要求と研究記録を保全する。

### 実装・検証の根拠

[プロンプト仕様](../design/PROMPT_SPECIFICATION.md)、[プロンプト回帰テスト](../../crates/mederium-desktop/tests/resource_payload.rs)、[体験評価計画](../verification/SPATIAL_PROMPT_EVALUATION.md)。通常版と関連DEVは共通のワイヤ構築を使用する。追加依存と追加送信なし。

### 残作業・未検証事項

独立レビューと適用後の体験評価を別途実施する。場外描写の再発、継続期間、場外の予定などの自然な会話を主評価とする。

### 更新履歴

- 2026-12-20: #116の長期観察から空間的整合性を独立登録。採用とし、v6の実装を検証中に更新した。

<a id="imp-096"></a>

## IMP-096 タスクトレイ常駐と観察状態の確認

- 分類: UX/FEATURE
- 発生元: 2026-12-23利用者要望・方針合意 / [#220](https://github.com/mikoto2000/Mederium/issues/220)
- 登録日: 2026-12-23
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R45
- 関連受け入れ条件: AC132〜136
- 関連する改善項目: [IMP-052](#imp-052)、[IMP-086](#imp-086)、[IMP-091](#imp-091)、[IMP-094](#imp-094)
- 関連ADR: なし
- 関連Issue: [#220](https://github.com/mikoto2000/Mederium/issues/220)
- 関連PR: なし

### 背景・問題

基本放置で、時折住人の様子を眺めるテラリウムの観察体験を支えるため、ウィンドウを閉じても観察を継続し、必要な時にすぐ画面を開けるようにする。速度や住人の活動に介入する機能ではない。

### 改善案

- Windows 通常版を対象とし、最小化は従来どおりタスクバーへの最小化、ウィンドウの閉じる操作はタスクトレイ格納とする。格納時に観察・推論・ターンの進行や設定を変更しない。初回など必要な場面で終了ではないことを分かるようにする。
- トレイアイコンのダブルクリックとメニューの「観察画面を開く」で既存ウィンドウを前面に復帰し、観察画面へ移動する。停止中は停止のままとし、自動再開しない。
- ツールチップに世界の表示名、観察状態、現在のターン数（未開始時など取得不能な項目は適切に省略・表示）を示す。観察中・手動一時停止/停止・休眠/異常停止/復旧必要等をネイティブの状態に基づいて区別し、アイコンは色だけに依存せず形・説明でも区別する。
- 右クリックメニューに「観察画面を開く」「一時停止」「終了」を用意し、実際の観察状態に応じて操作可否を更新する。一時停止と終了は既存の正式な Native 操作・安全終了契約に接続する。明示終了時は処理中通信・予約・未精算・Unknown等の既存の停止/保存/復旧契約を維持し、強制終了で解決した扱いにしない。
- 格納と復帰を反復してもターン実行、ウィンドウ、トレイアイコン、通知等が重複しない。トレイが初期化できない場合にも復帰不能な非表示状態を作らず、安全に利用・終了できる代替導線を確保する。
- IMP-091 の停止理由表示と IMP-094 の OS ネイティブ通知を再利用する。格納そのものや明示的な停止・終了は異常通知の対象外。格納中の非手動停止は既存の条件で通知し、クリックで観察画面に復帰するが自動再開しない。

対象外: OS ログイン時の自動起動、終了や再起動後の観察の自動再開、別プロセスの常駐サービス、観察速度・H1・LLM送信契約の変更、macOS/Linux の製品対応、研究用DEV機能への展開。観察の状態確認に新規LLM呼び出しは行わない。

### 採否・判断根拠

2026-12-23: 利用者がタスクトレイ常駐の方針に同意し、バックログ・Issue登録を依頼。通常UX改善として採用、優先度P2案。具体設計・正式要求/ACの採番と実装着手は別途扱う。

### 現在の実装状況

Windows 通常版の実装ブランチで、トレイ格納・復帰、状態と最新採番、Native 一時停止・終了、トレイ喪失時の可視窓への復帰を実装。既存の停止通知と復帰処理を共用する。[設計](../design/WINDOWS_OBSERVATION_TRAY.md)

### 実装・検証の根拠

[検証記録](../verification/observation-tray/RUN_RESULTS.md) に AC132〜136 の結果、未確認事項、実行コマンドを記録した。#212 が統合された main を取り込み、隔離 Windows で格納中の観察継続とトレイから明示終了した後の初回 IPC の停止状態を再確認した。

- Windows 実機で、最小化・閉じる・格納・復帰・一時停止・明示終了を確認し、格納中も既存の間隔で観察が継続することを隔離環境で確認。
- 観察中、正常沈黙、待機、推論中、手動停止、一時停止、予算休眠、異常停止、復旧必要、世界切替について、トレイ表示と既存画面の状態が整合すること。
- 推論中の格納・復帰・終了、停止通知との競合、反復操作、トレイ初期化失敗を回帰確認。状態ロック、通信、予約・精算・復旧・再送防止の契約を維持すること。
- トレイや通知に資格情報、非公開記憶、応答本文等を含めない。OS通知拒否や通知クリック失敗でも安全性を維持する。
- Fake/隔離DBで検証し、通常版の回帰、製品境界、ビルド、文書検査を実施する。実LLM利用・利用者DB変更・配布は別承認。

### 残作業・未検証事項

受け入れ検証の残りは [検証記録](../verification/observation-tray/RUN_RESULTS.md) を参照。独立レビューの初回判定は修正要求。修正後の独立再レビュー、PR と main 統合が残る。通知センターの既存制約は [#220](https://github.com/mikoto2000/Mederium/issues/220) と設計を参照。

### 更新履歴

- 2026-12-23: 利用者の方針合意・登録依頼に基づき [#220](https://github.com/mikoto2000/Mederium/issues/220) とともに採用／未着手で登録。優先度P2案。

- 2026-12-24: Issue #220 の設計着手。採用を維持し、対応状況を設計中へ更新。R44・AC128〜132 と Native／Windows の検証計画を追加。

- 2026-12-24: 明示された着手依頼を受け、Windows 通常版を実装。採用を維持し、対応状況を検証中へ更新。

- 2026-12-24: #212 の正式統合後の Windows 隔離試験、Native／UI 回帰を検証記録へ追加。対応状況は検証中。

- 2026-12-25: 独立レビューの指摘を修正し、#218 統合後の観察ログ、予算待ちの表示、隔離 Windows の背景進行と送信後の終了・再起動を再検証。対応状況は検証中。

- 2026-12-25: #216 の要求・受け入れ番号との重複を解消し、IMP-096 の現行参照を R45・AC132〜136 に更新。対応状況は検証中。

<a id="imp-097"></a>

## IMP-097 観察仲間による留守中の出来事の報告

- 分類: UX/FEATURE
- 発生元: 2026-12-24利用者提案・登録依頼 / [#227](https://github.com/mikoto2000/Mederium/issues/227)
- 登録日: 2026-12-24
- 優先度: P3（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1
- 関連要求: R49
- 関連受け入れ条件: AC149〜157
- 関連する改善項目: [IMP-003](#imp-003)、[IMP-004](#imp-004)、[IMP-027](#imp-027)、[IMP-032](#imp-032)、[IMP-096](#imp-096)
- 関連ADR: [0009](../adr/0009-platform-independence.md)
- 関連Issue: [#227](https://github.com/mikoto2000/Mederium/issues/227)、[#116](https://github.com/mikoto2000/Mederium/issues/116)、[#222](https://github.com/mikoto2000/Mederium/issues/222)、[#228](https://github.com/mikoto2000/Mederium/issues/228)、[#258](https://github.com/mikoto2000/Mederium/issues/258)、[#288](https://github.com/mikoto2000/Mederium/issues/288)、[#289](https://github.com/mikoto2000/Mederium/issues/289)、[#315](https://github.com/mikoto2000/Mederium/issues/315)、[#327](https://github.com/mikoto2000/Mederium/issues/327)、[#346（#305 統合）](https://github.com/mikoto2000/Mederium/issues/346)
- 関連PR: [#315 先行 UI の統合 #330](https://github.com/mikoto2000/Mederium/pull/330)、[#327 の統合 #332](https://github.com/mikoto2000/Mederium/pull/332)、[#315 の後続範囲の統合 #333](https://github.com/mikoto2000/Mederium/pull/333)、[連続確認位置の限定統合 #335](https://github.com/mikoto2000/Mederium/pull/335)、[事前承認の統合 #343](https://github.com/mikoto2000/Mederium/pull/343)

### 背景・問題

基本放置・断続観察では、久しぶりに箱庭を開いた際に長い会話・行動ログを読み返す負担がある。1,000ターン観察後に投入した話題の種から二角取りが始まり、お茶休憩後も続くような長期の展開を、利用者自身が日誌を付けなくても振り返れるようにしたい。

### 改善案

- 共通の標準キャラクター「監視文鳥」を用意し、名前・SOUL・MEMORY 容量を設定できる。
- 独立した観察仲間タブの世界 → 場のツリーで対象と未確認ターン数を表示する。対象別チャットでは公開ログと確定日誌を読み取り専用で検索・参照し、一次資料への導線を持つ。
- 観察日誌は明示操作で生成し、日時・対象・報告範囲・出典を伴って追記保存する。実際に扱った未確認範囲を保存時に更新する。観測・予定・推測・欠測を区別する。
- 住人の非公開記憶・内部判断を入力に含めず、住人の記憶・状態・抽選・観察動作を直接変更しない。常時推論を行わず、再表示は保存値を使う。観察仲間の操作承認・予算・使用量・未確定精算・会計ガードはアプリ内で分ける。既存のモデル・接続を選べる。共通の同時実行・接続安全性と、外部送信・精算の既存契約を維持する。

### 採否・判断根拠

2026-12-25 の利用者決定により V1 リリース対象へ採用。専用 RAG・Embedding・ベクトル検索は初版の必須要件にせず、選択対象に閉じた公開履歴の取得を先行する。同日 15:01 JST に利用者が観察仲間の独立予算を選択した。優先度は P3（案）。後続依頼で専用ブランチの通常版実装と合成検証を許可。実 LLM 利用は別途承認。[利用者決定](https://github.com/mikoto2000/Mederium/issues/227)

### 現在の実装状況

公開 main には、対象別チャット・日誌と設定／利用量の分離が入っている。#327 は専用口座の期間指定とページ送りを追加し、最新100件より古い保留に到達できるようにした。[先行 UI の検証](../verification/issue-315/RUN_RESULTS.md) · [#327 の検証](../verification/issue-327/RUN_RESULTS.md)

#315 の後続範囲は PR #333 で公開 main に統合した。明示保存した登録モデルの再起動後の利用、退役時の選択解除、開いたままの設定で版が古くなったときの再読込・下書き保持・再選択を実装した。通常 UI の手動検索と範囲入力を廃止し、チャットの対象公開記録のローカル検索と日誌の未確認候補表示を加えた。操作ごとの送信確認・明示承認、公開情報の境界、専用口座と精算の既存契約を使用する。[PR #333](https://github.com/mikoto2000/Mederium/pull/333) · [後続範囲の検証](../verification/issue-315/FOLLOW_UP.md)

PR #335 で #315 条件5の連続確認位置を限定統合した。場内位置と既存の確定集合から、確定した公開記録がターン1から続く範囲を場ごとに読み取る。欠測の先にある既報告ターンは確定集合に残り、確定した公開の沈黙も報告済みなら連続位置に含める。世界全体でも場ごとに表示し、未確認区間の候補や確定日誌と区別する。確定集合の更新は既存の明示承認を経た日誌保存が担う。[連続確認位置の検証](../verification/issue-315/DIARY_PROGRESS.md)

#346 の公開前候補では送信準備で確定した接続保留の案内と対象モデルの既存応答確認を追加した。初回独立レビューの版整合・予算案内の帰属・確認後の条件変更の3件を修正し、表示・開閉と下書き保持を合成確認した。再レビューと公開 CI が残る。[#346 の検証](../verification/issue-346/RUN_RESULTS.md)

#340 適用後、観察仲間の実績は統合利用量の用途「観察仲間」で読む。#391 候補では、会計保留の案内文言を同画面に合わせた。対象世界・場に帰属する日誌の利用量と、3ページ目の Unknown の表示を Fake IPC で確認した。Unknown の手動精算は未確認。 [#391 の検証記録](../verification/issue-391/RUN_RESULTS.md)

### 実装・検証の根拠

隔離 SQLite、既存 gateway に差し込んだ Fake 通信と通常の UI アダプターに対する Fake IPC を使用。検証した経路と残る受入条件を実行記録に記載した。[R49](REQUIREMENTS.md#r49) · [AC149〜157](../quality/ACCEPTANCE_CRITERIA.md#ac149-157) · [検証計画と記録](../verification/issue-227/RUN_RESULTS.md)

[#288](https://github.com/mikoto2000/Mederium/issues/288) の専用ブランチで、左ツリーに取得中・世界0件・取得失敗を表示し、取得済みの選択を更新失敗時に保持するようにした。AC150 の該当経路を合成 IPC の Playwright 3件と既存回帰3件で確認した。[実行記録](../verification/issue-288/RUN_RESULTS.md)

先行 UI と後続候補の検証記録は別に保持する。後続候補は隔離 SQLite の旧版データで移行前後を対照し、合成 UI で保存モデル退役後の再選択と未選択保存を確認した。[先行 UI](../verification/issue-315/RUN_RESULTS.md) · [後続候補](../verification/issue-315/FOLLOW_UP.md)

連続確認位置は、欠測・既報告ターンの保持・別の場・候補凍結後の新着・ロールバック・再起動を隔離 SQLite で確認した。通常画面の Fake IPC では同名の場をキーボードで切り替え、書込・予約・送信が各0件であることを確認した。PR #334 を含む基点で Rust 25件・関連 UI 44件を検証し、独立レビューでも関連 Rust 6件が通過した。PR #335 マージ後は候補とのツリー一致、Rust 3件、関連 UI 5件を確認した。[AC153 と実測](../verification/issue-315/DIARY_PROGRESS.md#隔離した受入検証)

### 残作業・未検証事項

修正候補の独立レビュー、main 統合後回帰、実機と別承認の実 LLM 品質・体験評価が残る。MEMORY 手動編集・複数プロフィールは将来の判断事項。[未決事項](OPEN_ISSUES.md#issue-227-観察仲間の送信会計と観察進行)

#288 の実DB・Tauri 実GUI と、#289 の main 統合後回帰が残る。#288 と #289 を含む候補では、空状態と登録済みツリーのタブ配置を確認した。[#288 実行記録](../verification/issue-288/RUN_RESULTS.md) · [#289 統合候補の実行記録](../verification/issue-289/RUN_RESULTS.md#288-取り込み後の検証)

#315 の事前承認の管理・毎回の確認省略・1操作送信は PR #343 で統合済み。固定候補の合成検証を実施した。自然言語検索の広範な精度、実 WebView2・実ユーザーDB・実 LLM、承認済み経路の情報境界・予算・停止の評価は未確認。[#315 の未決事項](OPEN_ISSUES.md#issue-315-観察仲間の配置変更と残る契約) · [事前承認と1操作送信](../verification/issue-315/APPROVAL.md)

### 更新履歴

- 2027-01-02: #391 で会計保留の案内と統合利用量の合成回帰を更新。採用／検証中を維持。
- 2027-01-01: 利用者指示で #305 の表示・案内を #346 に統合。採用／検証中を維持。実装候補の独立レビューと公開 CI は未実施。
- 2027-01-01: #346 の初回独立レビューによる必須3件を修正し、合成回帰を確認。採用／検証中を維持。再レビュー、公開 CI、統合が残る。

- 2026-12-31: #315 のローカル配置変更候補と検証範囲を追記。V1 採用／検証中を維持。
- 2026-12-31: #312 統合済みの基点に #315 を載せ替え、設定目次で両セクションの入力保持・操作境界を回帰した。
- 2026-12-31: #318 統合済みの基点に #315 を載せ替え、通常観察の切替と観察仲間の閲覧対象の独立性を合成 UI で確認した。
- 2026-12-31: PR #330 で #315 の先行 UI を統合。PR #332 で #327 の期間別・ページ単位の専用実績閲覧を統合し、古い保留に到達できることを確認した。
- 2026-12-31: #315 の後続ローカル候補でモデル永続化、ローカル検索と日誌候補表示、手動検索・範囲入力の撤去を実装。独立レビュー指摘を受けて、退役・版競合後の再読込と下書き保持、旧版データの合成対照を追加。V1 採用／検証中を維持。[後続候補の検証](../verification/issue-315/FOLLOW_UP.md)
- 2026-12-31: PR #333 の統合後、#329 の限定候補でモデル保存・退役後の再設定、公開履歴検索、日誌候補と送信確認を合成回帰。採用／検証中を維持。 [#329 の統合回帰](../verification/issue-329/RUN_RESULTS.md#315-後続実装の統合回帰)
- 2026-12-31: #315 条件5の場別連続確認位置をローカル候補に実装。欠測の先の既報告ターンを保持し、閲覧の副作用が各0件であることを合成検証した。独立レビューの文書指摘を受け、実装の状況・根拠と残件を揃えた。V1 採用／検証中を維持。[連続確認位置の検証](../verification/issue-315/DIARY_PROGRESS.md)
- 2027-01-01: PR #335 の限定統合と合成回帰を確認。#315 の追加表示修正を専用ブランチで検証した。V1 採用／検証中を維持。[追加表示修正の検証](../verification/issue-315/UI_REFINEMENTS.md)
- 2027-01-01: #315 の事前承認と1操作送信を実装。設定での事前承認と取り消し、承認済みの1操作送信、失効・取り消し時の確認画面を合成回帰した。V1 採用／検証中を維持。[事前承認と1操作送信の検証](../verification/issue-315/APPROVAL.md)

- 2026-12-24: 利用者依頼により [#227](https://github.com/mikoto2000/Mederium/issues/227) とともにv2以降の構想として未決定／未着手で登録。
- 2026-12-24: 利用者決定により機能名を「観察仲間」、標準キャラクターを「監視文鳥」とする方針に更新。独自キャラクターの作成・カスタマイズも発展案とする。v2以降、未決定／未着手を維持し、初回リリースの必須条件としない。
- 2026-12-24: 利用者決定により、観察仲間の設定項目を名前・SOUL・任意のMEMORY容量とする方針を追加。住人の記憶特性評価・忘却制約を適用せず、公開履歴の再参照は許容する。v2以降・未決定／未着手を維持する。
- 2026-12-24: 複数世界・場を選択する観察仲間タブ、未確認表示、場ごとの確認済み位置を利用者が決定。
- 2026-12-25: 利用者がチャットと観察日誌の分離、選択対象の公開履歴検索を決定。V1 リリース対象へ採用。優先度 P3（案）と製品実装未着手を維持。
- 2026-12-25: 当時の R48 と AC146〜154、現行 main の経路、合成検証計画、会計の選択肢を記録。台帳を採用／設計済み、V1 に更新。
- 2026-12-25 15:01 JST: 利用者が独立予算を選択。分離対象はアプリ内台帳・操作承認と会計ガード。後続の確認により既存の同じ接続・モデルを選べることを明記し、別接続や提供元利用枠の分離を求める案を撤回。製品実装は未着手。
- 2026-12-25: 後続の実装・合成検証依頼により専用ブランチへ通常版の実装候補を追加。採用／検証中に更新し、条件別の証拠と未確認項目を記録した。
- 2026-12-25: 固定候補の独立レビューは NO-GO。公開根拠の範囲、報告範囲の裏付け、資格情報読取後の共有隔離、上界超過後の復旧を修正し、AC155 の稼働中対照を追加した。採用／検証中を維持。[修正と再検証](../verification/issue-227/RUN_RESULTS.md#独立レビュー指摘への修正)
- 2026-12-25: 再レビューの必須指摘3件を修正。PR #263 の定義専用ワールドセットを含む main を基点とし、R49／AC149〜157 に採番した。採用／検証中を維持。[統合と再検証](../verification/issue-227/RUN_RESULTS.md#独立再レビュー指摘への修正と-258-統合確認)
- 2026-12-25: 後続の独立再レビューは精算加算の表現範囲超過による起動失敗で NO-GO。当該実行の確定実績・予約を保留したまま起動し、元期間への明細訂正を使うよう修正した。採用／検証中を維持。
- 2026-12-25: 起動失敗の修正を独立確認済み。残る AC156 の指摘を受け、明細訂正で既知使用量の整数精度を保持するよう IPC を修正した。採用／検証中を維持。
- 2026-12-28: #288 のツリー表示を実装し、AC150 の該当経路を合成 UI で確認した。採用／検証中を維持。[実行記録](../verification/issue-288/RUN_RESULTS.md)
- 2026-12-28: [#289](https://github.com/mikoto2000/Mederium/issues/289) のタブ配置を専用ブランチに実装し、Fake IPC で登録済み・未登録とキーボード操作を確認した。#288 を先行統合し、統合後の左ツリーと右ペイン、実機の倍率変更を確認する。採用／検証中を維持。[検証記録](../verification/issue-289/RUN_RESULTS.md)
- 2026-12-28: #288 を含む main 上の #289 候補で、空状態の左ツリー案内、右ペインのタブ配置、未登録時の予算パネル非表示を確認した。採用／検証中を維持。[統合候補の実行記録](../verification/issue-289/RUN_RESULTS.md#288-取り込み後の検証)

- 2027-01-01: #340 の先行範囲。観察仲間から対象世界の利用量照会を開く先行候補を作成。独立予算を移設する方針は #340 が置き換え、現行の専用予算は利用可能。採用／検証中を維持。 [先行範囲の検証](../verification/issue-340/RUN_RESULTS.md)

<a id="imp-098"></a>

## IMP-098 利用量画面の累積トークン消費量の折れ線グラフ

- 分類: UX
- 発生元: 2026-12-24利用者要望・方針合意 / [#242](https://github.com/mikoto2000/Mederium/issues/242)
- 登録日: 2026-12-24
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R47
- 関連受け入れ条件: AC141〜145
- 関連する改善項目: [IMP-043](#imp-043)、[IMP-048](#imp-048)、[IMP-068](#imp-068)、[IMP-088](#imp-088)
- 関連ADR: なし
- 関連Issue: [#242](https://github.com/mikoto2000/Mederium/issues/242)
- 関連PR: なし

### 背景・問題

基本放置・断続観察では、利用量画面の現在の消費量・消費率だけでは、時間経過に伴う予算消費のペースが分かりにくい。利用者は現在の予算上限を100%として推移を確認できる折れ線グラフを希望した。

### 改善案

- 通常版の利用量画面「世界のトークン」に、選択中の世界・現在の予算期間の累積確定消費量を示す時系列の折れ線グラフを追加する（単なる横棒ゲージではない）。
- 横軸は予算期間開始から現在までの日時。期間開始時点の基準、期間中の計上、最新確定値を表示し、消費のない区間は横ばいにする。時刻の表示規約・集約粒度は既存の利用量契約と長期運転時の性能を踏まえて設計する。
- 上限あり：現在設定されている上限を100%の基準とし、累積消費率の推移と上限線を表示する。超過分を切り捨てず、縦軸を必要に応じて100%超まで広げ、超過量と消費率を示す。期間途中の上限変更時の基準を明示する。
- 上限なし：累積トークン量を表示し、現在の累積確定消費量と、下方訂正前を含む過去のピークが収まる縦軸にする。予算消費率100%と誤認させないよう「上限なし」と明示し、消費率は表示しない。使用量ゼロ・上限ゼロの場合も除算や軸の退化を避け、適切に表示する。
- ポイントのホバー・フォーカス等で日時、累積トークン量、上限が有効な場合の消費率を確認できるようにする。3桁区切り等の読みやすい数値、軸・凡例、色以外の識別手段を提供する。
- 選択世界・予算期間の切替、通常の画面更新に追従する。予算期間更新後は新期間のグラフを表示し、過去期間検索・明細・CSVは維持する。

既存の世界予算の確定利用と一致する会計記録を再利用し、全モデルの総利用量と予算計上対象の消費量を混同しない。未確定・Unknown・予約・欠測は既存契約に従って扱い、未確定量を確定ゼロとみなさない。精算時刻・帰属期間・訂正・集約の扱いは設計時に確認し、終点が同一時点の確定利用と一致し、再取得で二重計上しないこと。訂正がある場合も記録を正しく反映し、強引な単調増加にしない。横ばいは「確定消費量に変化がない」ことを示すもので、観察停止の証明ではない。

製品の予算・予約・精算・復旧・履歴・通信契約は変更しない。追加LLM呼び出しは行わない。用途別積み上げ・金額換算・将来予測・専用分析画面は初版対象外。既存IMP-043・048で従来範囲外だったグラフのうち、今回承認した世界予算の時系列可視化に限って追加する。

### 採否・判断根拠

2026-12-24の利用者の方針合意により採用。初回リリースに向けたUI/UX改善候補としてP2（案）で登録する。[#116](https://github.com/mikoto2000/Mederium/issues/116) の #222評価後にUI/UX改善を優先するロードマップを維持し、2026-12-25 の実装依頼でこの可視化に着手した。

### 現在の実装状況

当初は通常版の利用量画面に現在期間のグラフを実装した。新規の初回・訂正精算から確定 UTC を記録し、上限なしの下方訂正でも過去ピークを表示した。#340 適用後の画面は、受付 UTC 順で判明分と報告・明細確認分を示す統合累積図を使う。#391 候補では現行図の3幅と同じ検索内の明細ページ操作を合成で検証した。 [#391 の検証記録](../verification/issue-391/RUN_RESULTS.md)

### 実装・検証の根拠

[設計](../design/WORLD_TOKEN_USAGE_CHART.md)、[R47](REQUIREMENTS.md#r47)、[AC141〜145](../quality/ACCEPTANCE_CRITERIA.md#ac141-145)、[検証記録](../verification/issue-242/RUN_RESULTS.md)。

### 残作業・未検証事項

適用した合成試験と長期性能、実機操作の確認範囲は [検証記録](../verification/issue-242/RUN_RESULTS.md) に記載する。独立レビュー、候補 SHA の CI、統合・main 回帰が残る。

### 更新履歴

- 2026-12-24: 利用者要望・方針合意により [#242](https://github.com/mikoto2000/Mederium/issues/242) とともに採用／未着手で登録。
- 2026-12-25: #242 の設計着手。公式 REST API で Status を In progress に更新し再取得で確認。台帳は採用／設計中。設計案と合成検証計画を記録。
- 2026-12-25: 利用者が今後の評価のクリーンスタートと新規精算の日時記録、上限なしで現在値を上回る過去ピークも表示する方針を確定。設計済みに更新した。
- 2026-12-25: R47 と AC141〜145 を正式採番し、通常版で利用量の折れ線を実装。採用／検証中に更新した。
- 2026-12-25: 独立レビューの AC144 指摘に対応し、同一期間の通常更新中も時点選択とフォーカスを保持するよう修正した。再レビュー待ち。

- 2027-01-01: #340 の先行範囲。受付UTCの利用量を表示する先行候補を作成。確定UTCの現在期間グラフは引き続き利用可能。採用／検証中を維持。 [先行範囲の検証](../verification/issue-340/RUN_RESULTS.md)
- 2027-01-02: #391 で現行の統合累積図へ回帰4件を移行。採用／検証中を維持。実機操作と長期性能の再検証は別途扱う。

<a id="imp-099"></a>

## IMP-099 通常観察中に失敗した生成のリトライ

- 分類: QUALITY/FEATURE
- 発生元: 2026-12-24利用者採用・実装依頼 / [#216](https://github.com/mikoto2000/Mederium/issues/216)、2026-12-25拡張 / [#257](https://github.com/mikoto2000/Mederium/issues/257)
- 登録日: 2026-12-24
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善
- 関連要求: R44、R39・R40（関連）
- 関連受け入れ条件: AC128〜131
- 関連する改善項目: [IMP-071](#imp-071)、[IMP-072](#imp-072)
- 関連ADR: [ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連Issue: [#216](https://github.com/mikoto2000/Mederium/issues/216)、[#257](https://github.com/mikoto2000/Mederium/issues/257)、[#116](https://github.com/mikoto2000/Mederium/issues/116)
- 関連PR: 未作成

### 背景・問題

長期観察で生成応答のエラーによりターンが停止した。当時の違反箇所と失敗分類は未確認。

### 改善案

通常観察ターンの対象となる生成失敗を、同じ入力と話者で待機付きで最大3回再試行し、通信・結果・利用量を実行別に保存する。

### 採否・判断根拠

2026-12-24に通常観察の一回リトライを利用者が採用し、合成応答での実装と検証を依頼した。初回の条件と境界は[旧設計](../design/NORMAL_TURN_GENERATION_RETRY.md)に記録した。2026-12-25 の #257 で、評価と共有する3回枠と終了確認を[採用](../design/OBSERVATION_GENERATION_RETRY_DESIGN.md)した。

### 現在の実装状況

#257 の通常観察の待機・再試行、SQLite の鎖と UI を専用ブランチに実装し、検証中。#216 の独立再レビューは旧一回枠に対する記録。

### 実装・検証の根拠

対象 Native 25件が最新基点で再度成功。加えて履歴付き v52→v53 移行と再起動後の明示開始、Rust 全 workspace 590件、診断 DEV 17件、起動・登録評価 DEV 7件、UI 58件が成功。#210 との一時結合では Native／DEV 45件と登録・会計・起動の統合48件が成功した。この #216 の受入条件別の結果は[旧枠の検証記録](../verification/normal-turn-generation-retry/RUN_RESULTS.md)を参照。#257 の現在の結果は[合成検証と独立レビュー引継ぎ](../verification/issue-257/RUN_RESULTS.md)を参照。

### 残作業・未検証事項

#257 の独立レビュー、PR、CI、main 統合と統合後回帰。実利用環境の観察と実 API は今回の検証範囲外。

### 更新履歴

- 2026-12-24: 採用済みの Issue を独立登録し、専用ブランチで実装・検証に着手した。
- 2026-12-24: AC128〜131 と関連回帰の合成 Native 21件が通過。レビューと統合は未実施のため採用／検証中を維持。
- 2026-12-24: #242 が main の IMP-098 を確定したため、未統合だった #216 の仮番号には未使用の IMP-099 を採番した。独立レビューで見つかったヘッダー前の切断に対する再生成と R44 の記述を修正し、合成 Native 25件が通過。採用／検証中を維持。
- 2026-12-25: 前日23:16:44 JST の本人決定を R44 に反映し、#212 を含む最新基点の合成回帰を実施した。対象 Native 25件、履歴付き移行、再起動後の明示開始、全 workspace、診断 DEV、UI が通過。採用／検証中を維持。
- 2026-12-25: #210 と #216 の一時結合で形式確認の Unknown 停止と、通常観察の再生成における形式維持を確認した。#210 の main 統合確定後に #216 を載せ直し、実行対象と一時候補の一致を確認した。採用／検証中を維持。
- 2026-12-25: #257 の3回枠と終了確認を専用ブランチで実装し、合成検証に着手。採用／検証中を維持。
- 2026-12-25: #257 の独立レビュー必須2件を修正し、対象の合成試験と精算時刻・訂正の回帰を確認。独立再レビュー待ちのため採用／検証中を維持。

<a id="imp-100"></a>

## IMP-100 タスクトレイ格納確認の今後表示しない設定

- 分類: UX
- 発生元: 2026-12-28利用者体験評価・登録依頼
- 登録日: 2026-12-28
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1向けUX改善
- 関連要求: R45
- 関連受け入れ条件: AC132・AC134〜136
- 関連する改善項目: [IMP-096](#imp-096)
- 関連ADR: なし
- 関連Issue: [#290](https://github.com/mikoto2000/Mederium/issues/290)、[格納・復帰 #220](https://github.com/mikoto2000/Mederium/issues/220)、[コンパクト表示 #280](https://github.com/mikoto2000/Mederium/issues/280)
- 関連PR: [#298](https://github.com/mikoto2000/Mederium/pull/298)

### 背景・問題

ウィンドウの×を押すと「ウィンドウを閉じても観察は続きます。終了するにはタスクトレイから『終了』を選んでください。タスクトレイに格納しますか？」の確認が表示される。動作を理解した後はこの確認を繰り返したくない。

### 改善案

- 現在の確認に「今後この確認を表示しない」のチェックボックスを追加する。既定では未チェックとし、チェックしてOKした場合にのみ選択を保存する。
- 以後×を押したときは同じ確認を省略してタスクトレイへ格納する。設定を再起動後も保持し、アプリ共通設定から確認を再表示できるようにする。
- キャンセルやダイアログを閉じた場合は格納・設定変更を行わない。×操作は終了ではなく従来どおり格納、トレイメニューの「終了」と観察の停止・復旧契約は変更しない。

### 採否・判断根拠

2026-12-28: 利用者の体験評価に基づく要望・登録依頼。登録は実装着手を意味しない。

2026-12-28: 後続の利用者依頼で #290 の対応を採用し、Windows 通常版の確認、省略の保存、設定からの再表示の実装に着手。

### 現在の実装状況

専用ブランチに、未チェックの確認、選択付き OK と格納成功後のアプリ共通設定、設定画面からの再表示を実装した。#280 と #276 を含む main に載せ替え、通常・コンパクト表示としおりとの関連回帰を確認した。独立レビューで求められた追加検証で確認中の閉じる要求の再表示を再現し、保留された要求を処理するまでガードを保持する修正を入れた。独立再レビューは技術判定 GO、必須修正0件。

### 実装・検証の根拠

[IMP-096](#imp-096) と [#220](https://github.com/mikoto2000/Mederium/issues/220) の格納経路を使う。R45・AC132・AC134〜136 の検証結果、操作手順、基点、変更箇所は [#290 の検証記録](../verification/issue-290/RUN_RESULTS.md) を参照。

### 残作業・未検証事項

実デスクトップの WebView2 と Explorer、実トレイ・タスクバー操作、OS 通知バナーのクリック、混在 DPI は未確認。利用者は関連ローカル検証の範囲を受け入れ、通常マージを承認した。マージ後回帰と作業領域の片付けは運用記録で追跡する。

### 更新履歴

- 2026-12-28: 利用者要望により登録。
- 2026-12-28: #290 の実装依頼を受けて採用。専用ブランチで実装と軽量検証を行い、対応状況を検証中に更新。Windows 実機と #280 の統合後確認が残る。
- 2026-12-28: #280 統合後の基点で Windows ビルド、通常・コンパクト表示と格納の合成窓、IPC、関連ブラウザ回帰を確認。実 Explorer と OS 通知を含む確認が残るため検証中を維持。
- 2026-12-28: #276 統合後に確認中の再要求を修正。終了開始後に返ったチェック付き OK と確認生成失敗時の従来経路を隔離窓で検証し、しおりの関連回帰も確認。独立レビューの再確認を待つ。
- 2026-12-28 13:39 JST: 独立再レビューの技術判定 GO（必須修正0件）を確認。利用者が関連ローカル検証を CI の代替として受け入れ、通常マージを承認。実デスクトップの未確認範囲が残るため、採用・検証中を維持。

<a id="imp-101"></a>

## IMP-101 アプリアイコンとタスクトレイアイコンの視認性改善

- 分類: UX
- 発生元: 2026-12-28利用者体験評価・登録依頼 / [#284](https://github.com/mikoto2000/Mederium/issues/284)
- 登録日: 2026-12-28
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: V1
- 関連要求: R45/R43
- 関連受け入れ条件: AC132/AC133/AC134/AC135/AC136/AC124/AC125/AC126/AC127
- 関連する改善項目: [IMP-096](#imp-096)、[IMP-094](#imp-094)
- 関連ADR: なし
- 関連Issue: [#284](https://github.com/mikoto2000/Mederium/issues/284)
- 関連PR: [#299](https://github.com/mikoto2000/Mederium/pull/299)

### 背景・問題

利用者が Windows のタスクバーで現行アプリアイコンを確認したところ、小さい表示ではイラストの細部が潰れ、Mederium を識別しにくい。テラリウム型の観察アプリとしての個性を維持し、小さいサイズでも判別しやすくしたい。

### 改善案

- 既存のイラスト版アプリアイコン（実行ファイル・デスクトップのショートカット・スタートメニュー等）は維持し、ウィンドウ左上・タスクバー・タスクトレイに小サイズ専用のアイコンを使用する。
- 小サイズ専用アイコンにはガラスドームと双葉を採用する。ドームは外界から隔てられた箱庭、双葉はその中の暮らしを表現する。深緑の角丸背景にアイボリーの明瞭な輪郭・双葉を基本とし、実寸で線幅・余白等を調整する。
- 16×16、20×20、24×24、32×32 px 程度の実寸でも明瞭な輪郭・適切なコントラストを確保し、細密な描写、細線、文字、色だけによる識別を避ける。明暗背景、Windows の表示倍率、色覚の違いに配慮する。
- 必要に応じてトレイ向けの簡略版を用意し、IMP-096 の観察状態表示とツールチップ・操作契約を維持する。観察状態の識別も色だけに頼らない。
- Tauri と Windows のウィンドウ・タスクバー・固定済みショートカット等のアイコン選択経路を調査し、既存イラスト資産と配布用のアイコンを保持したまま、小サイズ用の資産を設定する。OS の仕様により完全な分離が難しい場合は制約と代替案を報告し、既存イラストの置換を独断で行わない。原本と各解像度の生成手順を管理する。

住人個別のアイコン、アプリ全体のUI刷新、新規OS対応、観察・記憶・推論・会計の挙動変更は対象外。

### 採否・判断根拠

2026-12-28: 利用者の体験評価とバックログ・Issue登録依頼に基づき、初回リリース前のUX改善候補（P2案）とする。同日、利用者がドームと双葉のデザイン方針及び既存イラストを残す小サイズ用アイコンの追加方針に同意したため、V1 の改善として採用。具体的な描画調整と実装着手は別途。

### 現在の実装状況

専用ブランチで通常版の既存ウィンドウ左上とトレイに小サイズ資産を接続。タスクバー表示は Explorer での確認後に判定する。main への反映は [#299](https://github.com/mikoto2000/Mederium/pull/299) で追跡する。

### 実装・検証の根拠

図形原本と比較シート、同色の状態形状、通常版 Debug／Release の既存 PE アイコン6件、非入力デスクトップの HICON 4寸法、関連 Rust 回帰38件を検証記録にまとめた。R45 と R43 の ID は既存操作・停止通知の回帰に対応し、小サイズ表示の固有条件は #284 で管理する。[設計](../design/WINDOWS_OBSERVATION_TRAY.md#小サイズ専用アイコンimp-101)・[検証記録](../verification/windows-small-icons/RUN_RESULTS.md)

### 残作業・未検証事項

Windows の体験検証で明暗・倍率・混在 DPI、ショートカット、固定ピン・キャッシュとトレイの表示を検証する。タスクバーでの `ICON_BIG` の要否、色覚条件、Explorer でのトレイ操作・停止通知と保留状態の組み合わせ、統合候補の独立レビュー、PR・main 回帰が残る。正式配布は配布ビルドの検証時に確認する。

### 更新履歴

- 2026-12-28: 利用者要望による登録、[#284](https://github.com/mikoto2000/Mederium/issues/284) を起票。実装未着手。
- 2026-12-28: 利用者合意によりドームと双葉を採用。旧イラストを維持し、小サイズ表示用の専用アイコンに範囲を限定。旧候補（ガラス瓶と吹き出し）から変更した。実装未着手。
- 2026-12-28: #284 の着手依頼に基づき、採用を維持して対応状況を一部実装済みに更新。専用ブランチで窓・トレイの資産、原本、軽量検証を追加。Windows Native／実機とタスクバーの選択経路は未確認。
- 2026-12-28: 最新 main `05c1fb4` を取り込み、Windows 通常版 Debug／Release、PE、隔離 HWND、関連 Fake・IPC・SQLite の回帰を検証。Explorer の表示と実操作、#280／#290 の結合回帰が残るため、採用・一部実装済みを維持。
- 2026-12-28: 独立レビューを受け、隔離 Native ランナーは指定1件を列挙・実行・通過することを必須化した。未固定で実行中のボタンと固定ピンを隔離ゲストで別々に採点する手順と、必要時の `ICON_BIG` 所有権の候補を記録。Explorer の表示判定と #280／#290 統合後の確認は保留し、採用・一部実装済みを維持。
- 2026-12-28: #280／#276／#290 を含む `main` の `2ad7a18` を取り込んだ。非入力デスクトップで小アイコン保持と格納確認の結合回帰、履歴・しおりの合成回帰、通常版 Debug／Release の PE 照合が成功。Windows Sandbox 用に照合済み EXE を分離した。実 Explorer の表示判定が残るため採用・一部実装済みを維持。
- 2026-12-28: 利用者判断により Sandbox での Explorer 表示確認をスキップし、起動済みセッションを終了した。未固定・固定時の表示は体験検証へ引き継ぎ、採用・一部実装済みを維持。

<a id="imp-102"></a>

## IMP-102 観察ログのしおり

- 分類: FEATURE/UX
- 発生元: 2026-12-28利用者要望・並行実装依頼 / [#276](https://github.com/mikoto2000/Mederium/issues/276)
- 登録日: 2026-12-28
- 優先度: 未設定
- 採否: 不採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善 #341
- 関連要求: R11/R14/R16/R41/R46（関連）
- 関連受け入れ条件: AC39/AC69/AC109/AC120/AC137（関連）、#276 AC1〜4（履歴）、#341 AC1〜6
- 関連する改善項目: [IMP-029](#imp-029)、[IMP-033](#imp-033)、[IMP-065](#imp-065)
- 関連ADR: [ADR 0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [廃止 #341](https://github.com/mikoto2000/Mederium/issues/341)、[#276](https://github.com/mikoto2000/Mederium/issues/276)、[履歴移動 #275](https://github.com/mikoto2000/Mederium/issues/275)、[公開情景 #278](https://github.com/mikoto2000/Mederium/issues/278)
- 関連PR: [しおり #297](https://github.com/mikoto2000/Mederium/pull/297)、[履歴移動 #293](https://github.com/mikoto2000/Mederium/pull/293)、[コンパクト観察 #296](https://github.com/mikoto2000/Mederium/pull/296)

### 背景・問題

観察を続けると、会話や出来事が直近の表示範囲から外れる。読み返したい記録を利用者が選び、世界・場ごとに参照できるようにする。

### 改善案

O01 で確定公開記録を登録・解除し、現在の世界・場の一覧から元のターンへ移動する。コピーは利用者が選んだ公開本文1件を明示操作で扱う。登録先はローカル SQLite のイベント参照とし、元の記録の削除に連動する。

### 採否・判断根拠

#341 で利用者が V1 前の廃止を決定し、#304 の既定無効化案を撤回した。過去の出来事は時系列の原文や観察仲間から辿る。以下は #276 を採用した当時の根拠。

2026-12-28 の Issue は起票、後続の並行実装依頼は着手の根拠。独立レビューは実装候補の #276 AC1〜4 を合成検証の範囲で GO とした。同日12:52 JST、利用者が関連ローカル検証を受け入れ、通常マージを承認した。採用範囲は O01 の確定公開記録の登録・解除・一覧・元の記録への移動・明示コピーとローカル保存。実 WebView2、システムクリップボード、Windows 通常版の再起動、Rust ワークスペース全体は未確認の範囲として記録する。

### 現在の実装状況

#341 の候補で #275 の手動検索と #276 の専用 UI・IPC・保存処理を撤去した。通常の時系列、過去ページ、観察仲間の質問・日誌を提供する。旧しおりの参照は元の SQLite に保全する。以下は #276 の実装履歴。

専用ブランチに登録・解除・一覧・コピー、#275 の共通履歴移動、SQLite 移行 `0073` を実装。R11・R16 と AC69・AC109 は O01 の履歴、R14 と AC39 は通常版の情報境界、R41 と AC120 は削除、R46 と AC137 は世界・場の帰属に対応する。しおり固有の判定は #276 AC1〜4 で追跡する。

### 実装・検証の根拠

廃止候補と AC1〜6 は [#341 の検証記録](../verification/issue-341/RUN_RESULTS.md)を参照。以下は #276 の検証履歴。

候補 `a062c59ea9d7786d10dc267c046fea3c8c4a38ff` の独立レビューで必須コード修正は0件。独立実行は Native 37件、Tauri モック IPC 5件、Compact 配置計算5件、UI単体75件、別ポートのヘッドレス Playwright 全103件が成功。しおり20,001件の合成データで、先頭ページの取得中央値は1.52 ms。 [受け入れ条件別の検証記録](../verification/issue-276/RUN_RESULTS.md)

### 残作業・未検証事項

#341 の候補はローカル検証中。独立レビュー、統合と統合後の回帰を追跡する。未確認の項目は [#341 の検証記録](../verification/issue-341/RUN_RESULTS.md)を参照。

### 更新履歴

- 2026-12-28: 利用者要望を #276 に起票し、後続の並行実装依頼で候補を作成した。
- 2026-12-28: IMP-102 を採番。独立レビューの GO と合成検証を記録し、未決定／検証中とした。
- 2026-12-28 12:52 JST: 利用者が関連ローカル検証と通常マージを承認。採用／検証中に更新した。

- 2026-12-28: #276 の実装を [PR #297](https://github.com/mikoto2000/Mederium/pull/297) で main に統合。手動公開履歴検索は [PR #293](https://github.com/mikoto2000/Mederium/pull/293) に記録。
- 2026-12-31: #341 の利用者決定で V1 採否を不採用に更新。廃止対応を実装し、検証中に更新した。

<a id="imp-103"></a>

## IMP-103 ワールドセットの選択書き出しと初期長期記憶

- 分類: FEATURE/UX
- 発生元: 2026-12-31利用者決定 / [#301](https://github.com/mikoto2000/Mederium/issues/301)
- 登録日: 2026-12-31
- 優先度: 未設定
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善 #301
- 関連要求: R48
- 関連受け入れ条件: AC146〜148、#301 AC1〜7
- 関連する改善項目: なし
- 関連ADR: [ADR 0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#301](https://github.com/mikoto2000/Mederium/issues/301)、[#258](https://github.com/mikoto2000/Mederium/issues/258)、[#312](https://github.com/mikoto2000/Mederium/issues/312)
- 関連PR: [定義専用 v1 #263](https://github.com/mikoto2000/Mederium/pull/263)

### 背景・問題

世界と全場の定義を持ち運ぶときに、同梱する住人と、そのうち長期記憶本文を共有する住人を利用者が選びたい。

### 改善案

定義と選択した住人から独立した新世界を作る。長期記憶は別の明示選択と共有確認を経て、本人の初期長期記憶にする。

### 採否・判断根拠

利用者が #301 の対象範囲を決定した。後続の着手依頼は、既存保護・来歴・互換性を満たせる範囲での実装とローカルコミットを許可した。

### 現在の実装状況

後続候補の通常版に、現役住人の選択、住人ごとの長期記憶本文の選択、平文 ZIP の共有確認、停止中の新世界への受入を接続した。#130 の公開済み移行 `0074` に続く `0075` で初期本文を受入票と本人に結び付け、既存 H1 の容量・来歴・確定チェックを経て利用する。住人単体とローカル移住・複製でも初期本文・静的評価の来歴を保持し、住人ファイルは来歴が必要なときに v3 を使う。

### 実装・検証の根拠

製品 UI は Chrome の Fake IPC、ファイル保存と新世界への受入は製品の Native ワークフローを合成 SQLite で検証した。[#301 の実施記録](../verification/issue-301/RUN_RESULTS.md)

#312 のローカル候補では、既存の定義・長期記憶の選択と確認を設定内の入口から検証した。 [#312 の検証記録](../verification/issue-312/RUN_RESULTS.md)

### 残作業・未検証事項

旧基点の候補は全受入条件を独立レビュー済み。公開 `main` 統合後の候補を再レビューする。OS ダイアログの実機操作、PR、CI と #301 マージ後の回帰は後工程。[未決事項](OPEN_ISSUES.md#issue-301-取り込んだ初期長期記憶の来歴と互換性)

### 更新履歴

- 2026-12-31: #301 の利用者決定と着手依頼を記録。定義選択を専用ブランチで実装し、長期記憶を残作業として一部実装済みとした。
- 2026-12-31: 定義選択の候補 `85ae618e` を保全。後続ブランチで長期記憶の候補形式の隔離実装と、通常 Native がその形式を受け入れない検証を追加。採用／一部実装済みを維持する。
- 2026-12-31: 同じ後続ブランチで、受入票と本人への来歴、受入時の容量・全件確定、H1 の初回選択を合成データで検証。製品の H1 確定、住人転送の新来歴、共有確認・送信承認は残作業。採用／一部実装済みを維持する。
- 2026-12-31: 既存 H1 の確定を通す隔離経路と確定内容の再出力試験を追加。従来の住人転送で表せない初期記憶の来歴は隔離経路で拒否し、通常版への有効化は保留。採用／一部実装済みを維持する。
- 2026-12-31: 評価実行来歴を持つ住人の v3 ファイルとローカル移住・複製を隔離試験に追加。ワールドセットの静的評価来歴を持つ住人の転送と製品の明示操作は保留。採用／一部実装済みを維持する。
- 2026-12-31: 定義選択の独立レビューを受け、保存の住人キー配列を必須とし、一覧取得と選択済み構成の v1 上限検査を分離した。採用／一部実装済みを維持する。
- 2026-12-31: 定義選択の修正を後続候補へ統合。静的評価の受入票を保持する住人転送と、ワールドセットの共有確認・保存・受入を合成 Native 経路で検証した。定義選択を先行リリースしない方針で、採用／一部実装済みを維持する。
- 2026-12-31: 移行 `0074` と通常版の明示記憶選択・共有確認・取込を製品候補へ追加。既存の停止と送信の承認を経て本人専用に使う契約を維持し、採用／検証中とする。
- 2026-12-31: 全受入条件を確認した旧基点候補 `a82f988` に、#130 を含む公開 `main` を統合した。公開済み `0074` に続く `0075` へ改番し、採用／検証中を維持する。
- 2026-12-31: #312 の個別実装依頼によりワールドセット入出力を設定へ移した。IMP-103 は採用／検証中。 [#312 の検証記録](../verification/issue-312/RUN_RESULTS.md)
- 2026-12-31: #312 の独立レビュー指摘を修正し、書き出しでは対象世界が保持する選択場、住人ファイルでは指定した世界・場を照合した。IMP-103 は採用／検証中。 [#312 の検証記録](../verification/issue-312/RUN_RESULTS.md#独立レビュー必須指摘への対応)

<a id="imp-104"></a>

## IMP-104 通常観察の世界・場ツリーと在席者

- 分類: FEATURE/UX
- 発生元: 2026-12-31利用者の進行依頼 / [#318](https://github.com/mikoto2000/Mederium/issues/318)
- 登録日: 2026-12-31
- 優先度: 未設定
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善 #318
- 関連要求: R14/R16/R26/R46
- 関連受け入れ条件: AC39/AC58/AC137（関連）、#318 AC1〜5
- 関連する改善項目: IMP-040、IMP-097
- 関連ADR: [ADR 0013](../adr/0013-observer-and-developer-builds.md)
- 関連Issue: [#318](https://github.com/mikoto2000/Mederium/issues/318)、[#228](https://github.com/mikoto2000/Mederium/issues/228)、[#307](https://github.com/mikoto2000/Mederium/issues/307)
- 関連PR: [#317 の統合 #324](https://github.com/mikoto2000/Mederium/pull/324)、[#312 の統合 #325](https://github.com/mikoto2000/Mederium/pull/325)。#318 はローカル候補。

### 背景・問題

通常観察を開いたまま、世界ごとの場と各場の参加者を確認し、見たい場を選びたい。

### 改善案

会話欄の左に折りたたみ式の世界・場ツリーを設ける。場の現在地を示し、確定在席者を既存のアイコンで表示する。収まらない場合は、ポインターまたはキーボードから全員の一覧を開けるようにする。

### 採否・判断根拠

利用者が #318 の製品実装と合成検証を明示的に依頼した。承認範囲は通常観察の閲覧と既存の場切替で、ローカル候補までとする。

### 現在の実装状況

専用候補に通常観察のツリー、在席者一覧、既存の切替処理への接続を実装した。広幅では現在世界を初期展開し、狭幅では開閉ボタンから会話欄の上に展開する。参加者は既存スナップショットの同じトランザクションで取得する。切替は場を明示選択した場合に限る。独立レビュー後の候補では、登録名と重ならない番号を割り当て、在席者が減って一覧が消える場合のフォーカスを場または世界のボタンへ戻す。設定ファイル入出力は対象の照合に使う項目だけを型に要求する。

### 実装・検証の根拠

隔離 SQLite と通常観察の合成 IPC を使った。読み取り項目と計測条件、受入条件ごとの検証は実施記録に記載した。[#318 の実施記録](../verification/issue-318/RUN_RESULTS.md)

### 残作業・未検証事項

WebView2 実機、修正候補の独立再レビュー、PR・CI・マージ後の検証。基点でも再現した500ターンの合成 HTTP 接続失敗と、既存レイアウト一括試験の箱庭の失敗は実施記録に記載した。

この2件の切り分けと、#315 統合後の通常観察ツリーの再確認は #329 の検証記録に記載した。 [#329 の検証記録](../verification/issue-329/RUN_RESULTS.md)

### 更新履歴

- 2026-12-31: #318 の利用者依頼に基づき採用を記録。#317 統合後の公開 main を基点に専用候補を実装し、合成検証を開始した。採用／検証中。
- 2026-12-31: 独立レビューは初回候補を NO-GO と判定した。#312 統合後の公開 main へ候補を載せ替え、番号衝突、退出時のフォーカス、設定の型エラーの3件を修正。採用／検証中。
- 2026-12-31: #329 で #315 統合後の観察ツリーと複数場の合成回帰を確認した。採用／検証中。 [#329 の検証記録](../verification/issue-329/RUN_RESULTS.md#幅390pxの箱庭)

<a id="imp-105"></a>

## IMP-105 予算期間の利用量調整・未確定明細

- 分類: UX/FEATURE
- 発生元: 利用者体験評価・設計承認 [#327](https://github.com/mikoto2000/Mederium/issues/327)
- 登録日: 2026-12-31
- 優先度: 未設定
- 採否: 不採用
- 対応状況: 検証中
- 対応フェーズ: V1向けUX改善 #327
- 関連要求: [R50](REQUIREMENTS.md#r50)。R33・R36・R41・R46・R47・R49 に関連。
- 関連受け入れ条件: [AC158〜164](../quality/ACCEPTANCE_CRITERIA.md#ac158-164)
- 関連する改善項目: [IMP-068](#imp-068)・[IMP-097](#imp-097)・[IMP-098](#imp-098)
- 関連ADR: [ADR0010](../adr/0010-budget-settlement-and-recovery.md)・[ADR0021](../adr/0021-postpaid-world-token-cap.md)
- 関連PR: [#332](https://github.com/mikoto2000/Mederium/pull/332)

### 背景・問題

通信中断後の未確定利用が多数あると、復旧に個別確認が並び、実際に対応を要する項目を見つけにくい。期間全体の差額を記録したい利用者には個別実績をそろえにくい場合がある。

### 改善案

世界・口座・期間で差額を追記し、調整後の参考値と履歴を利用量で確認する。個別確認はページ付き明細から開く。

### 採否・判断根拠

利用者が「参考値を調整し、予算執行は維持する」を承認した。追記記録の適用範囲、原記録保持、送信判定、接続先の請求額を合意コメントに明記した。[設計合意](https://github.com/mikoto2000/Mederium/issues/327#issuecomment-8246299383)

V1 の恒久的な方針は #340 で置き換えた。既存の調整記録と当時の受け入れ履歴を保持する。[後続方針](https://github.com/mikoto2000/Mederium/issues/327#issuecomment-8265821511)

### 現在の実装状況

追記記録、参考値、専用 CSV、利用量の個別確認を実装し、PR #332 で `main` `601150c` に統合した。

#340 の先行範囲では、期間調整の操作・参考値・専用 CSV は引き続き利用できた。#346 候補の観察仲間の個別明細では確認・訂正の見出しを短くした。その後、PR #348 で期間調整の新規作成入口を撤去した。#391 候補では、保全対象の旧差額と取消を含む合成入力で、統合集計、累積図、CSV の対象となる実行記録を照合した。旧データの保全と移行は #340 の範囲。 [#346 の台帳](../verification/issue-346/INVENTORY.md) · [#391 の検証記録](../verification/issue-391/RUN_RESULTS.md)

### 実装・検証の根拠

初回独立レビューの指摘を受け、同名世界と番号付き実名の表示衝突、観察仲間の古い実行への導線を修正した。条件別の合成試験と未検証範囲を検証記録に示す。[会計仕様](../simulation/BUDGET_ACCOUNTING.md#period-usage-adjustments) · [検証記録](../verification/issue-327/RUN_RESULTS.md)

### 残作業・未検証事項

PR #332 の統合後、#313 の候補で関連の合成回帰を確認した。#313 自体の独立再レビュー、実機検証が残る。実データと実 LLM の検証は別承認。 [#313 の統合回帰](../verification/issue-313/RUN_RESULTS.md#327-統合後の関連回帰)

### 更新履歴

- 2027-01-02: #391 で現行利用量の世界選択と旧調整値の分離に回帰2件を移行。恒久運用の不採用／検証中を維持。
- 2027-01-01: #346 の U11 で既存明細の案内を整理。恒久運用の不採用／検証中を維持。

- 2026-12-31: #327 を登録。利用者が参考値への適用を承認し、専用ブランチの実装・合成検証を開始。採用／検証中。
- 2026-12-31: 初回独立レビューの AC158・AC162 指摘を修正。採用／検証中を維持。
- 2026-12-31: PR #332 の統合を確認し、#313 候補で参考値・既存のグラフと CSV・復旧経路を合成回帰。採用／検証中を維持。
- 2026-12-31: #329 の限定候補で PR #331・#332 の統合先を基点に、参考値、送信判定残量、グラフ、2種類の CSV を再確認した。採用／検証中。 [#329 の統合回帰](../verification/issue-329/RUN_RESULTS.md#313327-統合後の限定検証)

- 2027-01-01: V1 方針を #340 に更新。恒久運用の採否を不採用とし、既存実装と履歴の検証中を維持。調整操作の整理と移行は後続。[先行範囲](../verification/issue-340/RUN_RESULTS.md)

<a id="imp-106"></a>

## IMP-106 利用量の記録・可視化と予算管理の整理

- 分類: UX/FEATURE
- 発生元: 2026-12-31 V1方針 / [#340](https://github.com/mikoto2000/Mederium/issues/340) / [#424](https://github.com/mikoto2000/Mederium/issues/424)
- 登録日: 2027-01-01
- 優先度: P2（#424）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: V1向けUX改善 #340・文書整合 #424
- 関連要求: R29・R33・R36・R47・R49・R50
- 関連受け入れ条件: [340-D1〜D6 と現行の対応](../quality/ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲)・[#424 の受入条件](../verification/issue-424/RUN_RESULTS.md#受入判定)
- 関連する改善項目: IMP-097・IMP-098・IMP-105
- 関連ADR: ADR0010・ADR0021（従来の会計・復旧の根拠。現行への適用は関連要求を参照）
- 関連PR: [表示先行範囲の統合 #345](https://github.com/mikoto2000/Mederium/pull/345)・[予算設定 UI 撤去の統合 #348](https://github.com/mikoto2000/Mederium/pull/348)

### 背景・問題

利用者が記録された利用量を振り返る操作と、予算の設定・期間更新・精算の操作が同じ画面にある。通常観察と観察仲間の利用記録は別々に検索する。

### 改善案

同じ絞り込みで記録を表示し、出所・欠測・未確定を区別する。V1 までに旧予算の整理と、送信安全・既存記録の保全に必要な移行を扱う。

### 採否・判断根拠

V1 方針は #340 で採用。後続の着手依頼では、独立した読み取り、表示、CSV、累積図、接続先の説明、合成検証を許可した。

### 現在の実装状況

PR #345 の先行範囲を公開 main の b30fcad に統合。通常の利用量入口から、受付条件の検索、用途別の集計、明細、累積図、全件 CSV を利用できる。

PR #348 は公開 main に統合済み。監視・利用量画面の世界の上限設定・期間更新・残量・消費率・観察仲間の専用予算パネル・期間調整の作成入口を撤去した。予算設定がない世界・観察仲間には利用量帰属用の期間を初回に内部生成する。予約・送信クレームからの旧予算条件の撤去と、旧 DB の隔離回帰は #340 の実行記録で追跡する。 [#340 の実行記録](../verification/issue-340/RUN_RESULTS.md)

利用者判断により #340 は PR #348 の統合をもって完了。文書と説明文の残件は別 Issue #424（P2）で追跡する。#424 は候補の整合・検証までのため、IMP-106 の採用／一部実装済みを維持する。

### 実装・検証の根拠

合成 SQLite、Windows の Native テスト、Edge の Fake IPC で確認した経路を記録した。[実行記録](../verification/issue-340/RUN_RESULTS.md)

#360 の候補では、予算 UI 廃止後の利用量検索、準備・観察仲間からの案内、旧 UI 分離を Chrome の合成 fixture と静的検査で再確認した。 [#360 の実行記録](../verification/issue-360/RUN_RESULTS.md)

#391 候補では、廃止前の UI を待つ13件を現行の世界・用途選択、明細、累積図、CSV 条件の回帰へ移行した。旧 DB、ファイル出力、Native 精算は各検証範囲に残る。 [#391 の検証記録](../verification/issue-391/RUN_RESULTS.md)

#426 のローカル候補では、新規作成した現行の合成台帳で、版列と `Known`・`Unknown` の利用実績4項目を保存・再オープン後に照合する試験が1件合格した。旧 v75 移行 fixture の失敗を記録した。2027-01-02 のクリーンスタート方針により、旧 DB 互換は今回のリリース要件外。Native 全体回帰は未判定。 [#426 の検証記録](../verification/issue-426/RUN_RESULTS.md)

#424 は現行要件・旧契約・履歴・未確認を区別し、利用量と未確定明細の独立した説明を整理した。文書検査と架空表示の受入結果、修正根拠を [#424 の検証記録](../verification/issue-424/RUN_RESULTS.md)に記載する。

### 残作業・未検証事項

旧上限に到達済みの世界で、他の準備が揃っている場合の Native 明示開始は未確認。旧予算データ・調整履歴の物理削除とスキーマ廃止は未着手。#360 の独立レビューと統合後の回帰が残る。 [未決事項](OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作) · [#346 の台帳](../verification/issue-346/INVENTORY.md)

#424 の初回独立レビューの指摘2件を修正し、[PR #433](https://github.com/mikoto2000/Mederium/pull/433) を作成した。最新 main 取り込み後の独立レビュー、CI、統合は後続工程。現行版での旧 DB 保全、101件目の Unknown の手動精算、実ファイル CSV、実機は #424 では未確認。操作・警告に結び付く文言は [#424 の棚卸し](../verification/issue-424/RUN_RESULTS.md#棚卸し)で追跡する。

### 更新履歴

- 2027-01-03: #424 の独立レビュー後、確認・精算先の世界非所属ラベルを基点の表記に戻し、企画書と C0 契約で旧予算の適用時点を明示した。採用／一部実装済みを維持。 [修正と再検証](../verification/issue-424/RUN_RESULTS.md#独立レビュー後の修正と再検証)
- 2027-01-02: #340 の利用者完了判断と、#424（P2）の文書・表示候補の受入結果を区別して記録。採用／一部実装済みを維持。 [#424 の検証](../verification/issue-424/RUN_RESULTS.md)
- 2027-01-02: #426 の現行利用実績の再オープン回帰と旧 v75 fixture の扱いを追記。採用／一部実装済みを維持。 [#426 の検証記録](../verification/issue-426/RUN_RESULTS.md)
- 2027-01-02: #391 で #348 統合後の利用量の合成回帰を更新。採用／一部実装済みを維持。
- 2027-01-02 #360 で PR #348 の main 統合と現行 UI の合成回帰を照合。Native 開始と旧上限の関係を未確認として登録した。採用／一部実装済みを維持。 [#360 の実行記録](../verification/issue-360/RUN_RESULTS.md)

- 2027-01-01: #340 の後続依頼で予算廃止の実装候補を `codex/issue-340-retire-budget` に作成。予算入場・残量・期間境界の拒否、予算しきい値通知、監視・利用量画面の予算設定・期間更新・残量表示・観察仲間専用予算パネル・期間調整の作成入口を撤去し、利用量の記録・集計・明細・CSV・累積グラフと送信安全・復旧は維持した。ローカル検証のみ完了で、独立レビュー・PR・CI・統合は未実施のため採用／一部実装済みを維持。

- 2027-01-01: #346 の基点で PR #345 の統合と後続範囲を再照合。採用／一部実装済みを維持。

- 2027-01-01: V1 方針と先行実装の許可を区別して登録。表示・読取りの候補を作成し、採用／一部実装済み。

- 2027-01-01: #340 の独立レビューで接続占有、通信・精算の表示、現役／削除済み世界の表示名に指摘。読取りの分割と状態表示を修正し、合成旧DBの対照を追加。採用／一部実装済みを維持。[修正と検証](../verification/issue-340/RUN_RESULTS.md#独立レビュー後の修正と再検証)

- 2027-01-01: #340 の再レビューで D1／D2／D3／D5／D6 が限定合格。D4 の同時刻の読取り負荷と古い表示検索の待ちを修正。採用／一部実装済みを維持。[D4 の再検証](../verification/issue-340/RUN_RESULTS.md#d4-再レビュー後の修正と再検証)

- 2027-01-01: #340 の再レビューで D4 の指摘は解消。追加の D1 指摘に対し、開始直前の通常実行と入力計数を除外し、4台帳の受付時刻の境界を照合。採用／一部実装済みを維持。[D1 の再検証](../verification/issue-340/RUN_RESULTS.md#d1-期間境界の修正と再検証)

<a id="imp-107"></a>

## IMP-107 箱庭の初期設定画面の左余白

- 分類: BUG/UX
- 発生元: 2027-01-01利用者体験評価・登録依頼
- 登録日: 2027-01-01
- 優先度: P2（案）
- 採否: 未決定
- 対応状況: 検証中
- 対応フェーズ: Windows通常版 #349
- 関連要求: R08/R16/NFR02（関連）
- 関連受け入れ条件: AC46（準備導線の回帰）/ #349 AC1〜4
- 関連する改善項目: IMP-017・IMP-050・IMP-084
- 関連ADR: なし
- 関連Issue: [#349](https://github.com/mikoto2000/Mederium/issues/349)
- 関連PR: [#358](https://github.com/mikoto2000/Mederium/pull/358)

### 背景・問題

世界未登録時の箱庭画面で「世界を登録すると観察できます。」「箱庭」「観察をはじめる準備」「次の1手」「必須の準備」等が左端に接しており、利用者から左マージンを入れたいとの要望があった。

### 改善案

初期設定・準備部分に既存の画面余白と整合する左余白を設け、見出し・案内・操作ボタンの基準位置を揃える。必要に応じ右余白も確保し、狭幅では既存のレスポンシブ設定に追従する。main外の世界未登録案内も対象とする。登録済み世界の全幅ツリー・分割ペインや他画面のレイアウトを維持し、全体への一律の余白追加は避ける。既存の準備手順、機能、送信条件は変更しない。

### 採否・判断根拠

利用者の体験評価と登録依頼に基づく。P2はAIによる優先度案。#349 の後続依頼で実装候補の作成と Fake IPC 検証に着手した。正式な採否は未決定。

### 現在の実装状況

公開 main `b5d658d` の Edge / Fake IPC で、未登録案内と箱庭・準備見出しの左座標が 0px になることを再現した。候補 `c7764eb` で世界未登録の箱庭の見出しと準備・登録部分、および箱庭・準備の未登録案内に既存の本文幅と余白を適用した。登録済みの全幅ペインと分割幅は基点と一致した。

### 実装・検証の根拠

利用者のスクリーンショットと [#349](https://github.com/mikoto2000/Mederium/issues/349) が起点。Edge / Fake IPC では基点で余白の回帰テストが失敗し、候補では関連5件が成功した。画面幅別の座標、操作、通信・IPC の確認範囲を記録した。 [検証記録](../verification/issue-349/RUN_RESULTS.md)

### 残作業・未検証事項

[#359](https://github.com/mikoto2000/Mederium/issues/359) の統合後、全 UI の整形検査と文書リンク検査は成功した。新基点での独立再レビュー、PR 更新、公開 CI、統合後の回帰、専用 worktree の削除が残る。Windows 通常版の WebView2 と報告元スクリーンショットの比較は未確認。広範な UI 検査の既存失敗は [#360](https://github.com/mikoto2000/Mederium/issues/360) で追跡する。 [検証記録](../verification/issue-349/RUN_RESULTS.md)

### 更新履歴

- 2027-01-01: 利用者依頼により [#349](https://github.com/mikoto2000/Mederium/issues/349) と IMP-107 を未決定／未着手で登録。優先度P2案。
- 2027-01-01: 後続依頼により候補を作成し、基点の再現と候補の Fake IPC 検証を記録。採否は未決定、対応状況は検証中。 [検証記録](../verification/issue-349/RUN_RESULTS.md)
- 2027-01-02: PR #361 を含む公開 main `b02b33c` を取り込み、Edge / Fake IPC の対象5件と整形・文書・製品構造・台帳・UI テスト・ビルドを再検証。採否は未決定、対応状況は検証中。 [再検証記録](../verification/issue-349/RUN_RESULTS.md#pr-361-統合後の再検証)

<a id="imp-108"></a>

## IMP-108 ワールドセット書き出しのチェックボックス配置の修正と全画面への横展開

- 分類: BUG/UX
- 発生元: 2027-01-01利用者体験評価・修正方針指定
- 登録日: 2027-01-01
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: #350
- 関連要求: R48
- 関連受け入れ条件: AC148
- 関連する改善項目: IMP-092・IMP-103
- 関連ADR: なし
- 関連Issue: [#350](https://github.com/mikoto2000/Mederium/issues/350)（先行の同種改善 [#177](https://github.com/mikoto2000/Mederium/issues/177)、ワールドセット [#301](https://github.com/mikoto2000/Mederium/issues/301)）
- 関連PR: なし

### 背景・問題

ワールドセット書き出し画面で「定義を含める」のチェックボックスが対応ラベルから離れて中央に表示されるため、住人や選択内容との対応が分かりにくい。利用者から既存のチェックボックスに合わせて対象と同じ行の左に配置し、他画面へ横展開するよう指定があった。

### 改善案

チェックボックスを対応ラベルの同じ行の左側に配置し、長文でも自然に折り返す。既存の共通 `checkbox-field` スタイルを利用し、競合・適用漏れを製品 UI 全体で調査・修正する。住人の識別、定義と長期記憶本文の個別選択、全選択・解除、確認・承認条件、アクセシブルな名前・説明、既存の正常な配置は維持する。特に記憶本文を意図せず含めない。機能仕様や送信条件は変更しない。

### 採否・判断根拠

利用者が左側・同じ行への統一と横展開を明示したため、その方針を採用。P2はAIによる優先度案。

### 現在の実装状況

作業ブランチでワールドセットの「定義を含める」「長期記憶本文を含める」の両行に共通クラスを適用した。最新版の棚卸しで、他の到達可能なチェック行は共通クラス適用済み、旧利用料調整と観察仲間の精算は #340 で撤去済みと確認した。

### 実装・検証の根拠

配置の修正前後の計測、合成データと Fake IPC による選択・共有確認、全画面の棚卸しは [#350 検証記録](../verification/issue-350/RUN_RESULTS.md) を参照。R48・AC148 は関連する既存の書き出し契約で、#350 固有の受け入れ条件は検証記録に対応付けた。

### 残作業・未検証事項

独立再レビュー、PR・CI、main 統合後の回帰確認が残る。Windows WebView2 での実際の200%表示、高コントラスト、スクリーンリーダーは未検証。[#360](https://github.com/mikoto2000/Mederium/issues/360) の調査範囲は既存 Playwright 4ファイルの6件、390 px の `navigation` タイムアウト、旧UI分離検査1件。別途、`resource-app` で基点・候補とも同じ12件が失敗し、追跡先は未確認。

### 更新履歴

- 2027-01-01: 利用者指定に基づき [#350](https://github.com/mikoto2000/Mederium/issues/350) と IMP-108 を採用／未着手で登録。優先度P2案。
- 2027-01-01: #350 の配置修正と合成データの回帰検証を行い、採用／検証中に更新。統合前の根拠は [検証記録](../verification/issue-350/RUN_RESULTS.md) に記載。

<a id="imp-109"></a>

## IMP-109 ワールドセットの独立選択入出力・現在配置の非移送・本人記憶の引継ぎ拡張

- 分類: 仕様変更/UX
- 発生元: 2027-01-01利用者体験評価・方針指定
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 改善 #351
- 関連要求: R48
- 関連受け入れ条件: AC146〜148、#351 AC1〜12
- 関連する改善項目: IMP-103・IMP-108・IMP-110
- 関連ADR: なし
- 関連Issue: [#351](https://github.com/mikoto2000/Mederium/issues/351)（関連 [#301](https://github.com/mikoto2000/Mederium/issues/301)・[#350](https://github.com/mikoto2000/Mederium/issues/350)）
- 関連PR: なし

### 背景・問題

ワールドセットは世界と全場を必須として住人のみ選択可能で、現在の場ごとに住人を表示し、確定配置と選択場を初期配置・初期表示場として引き継ぐ。利用者から「世界」「場」「住人」をそれぞれ独立にチェックできるようにし、現在どの場にいるかの情報は不要とする指定があった。

追加指定（同日）：取り込み側でも「世界」「場」「住人」をそれぞれ独立にチェックし、長期記憶本文も住人ごとに取り込むかどうかをチェックできるようにする（書き出しと対称）。

### 改善案

複数世界と各場、ストア全体の各住人を選び、場の親世界だけを自動選択する。世界は場0件でもよい。住人は新 ID で未所属・未配置・未参加。選択した本人の記憶本文・未整理経験・整理位置・出典と妥当な静的評価を保持し、元気は初期化する。現在配置の非移送、旧 v1/v2 ZIP 互換廃止、同じ選択の再試行と明示追加コピーを利用者が確定した。 [確定コメント](https://github.com/mikoto2000/Mederium/issues/351#issuecomment-8294151363)

### 採否・判断根拠

利用者の 2027-01-02 の確定に基づき採用。 [#351 の確定コメント](https://github.com/mikoto2000/Mederium/issues/351#issuecomment-8294151363)

### 現在の実装状況

v3 の選択・受入、記憶の継続、サンプル、通常 IPC、設定画面を変更した。

### 実装・検証の根拠

現在の検証・未検証と安全性の照合は [#351 実行記録](../verification/issue-351/RUN_RESULTS.md) を参照する。

### 残作業・未検証事項

独立レビューと対象 SHA の CI を確認してから統合する。#353・#356 との後続の統合結果は実行記録に従う。Windows 実機ダイアログ、他 OS、実 LLM は合否判定に含めていない。#357 の単体入口の廃止は後続項目で扱う。

### 更新履歴

- 2027-01-01: 利用者方針に基づき [#351](https://github.com/mikoto2000/Mederium/issues/351) と IMP-109 を採用／未着手で登録。優先度P1案。

- 2027-01-01: 追加の利用者指定により #351 に取り込み側の独立選択と長期記憶本文の住人ごとの任意取り込みを追記。採用／未着手を維持。

- 2027-01-01: 住人のみの入出力と取り込んだ住人のデフォルト世界未所属を利用者が指定。#351・IMP-110と連携。
- 2027-01-01: 利用者指定により #351 に未整理の本人経験・記憶整理位置の引継ぎ拡張を追記。後続 #357・IMP-115 を登録。
- 2027-01-02: 複数世界、v3、v1/v2 ZIP の非対応、静的評価と記憶、再試行、初期未所属を利用者が確定。V1 改善 #351 として実装・隔離検証を開始し、状態を採用／検証中に更新。
- 2027-01-02: 独立レビューの必須3件を修正。受入結果で同名の場を識別できるようにし、2世界目の障害と v3 の中断、サンプル受入後の明示開始・既定モデルを隔離検証した。#353・#356 統合済みの main と照合。採用／検証中を維持。 [再検証](../verification/issue-351/RUN_RESULTS.md#独立レビュー指摘への対応)
- 2027-01-02: 独立再レビューで追加指摘された中断試験の OS 条件を修正。#360 統合済み main を取り込み、標準画面と共有回帰で v3 サンプルを検証。採用／検証中を維持。 [OS 条件と合同回帰](../verification/issue-351/RUN_RESULTS.md#os-条件の修正と-360-統合後の回帰)

<a id="imp-110"></a>

## IMP-110 世界未所属の住人を許容し世界・場の所属と住人管理を分離

- 分類: 仕様変更/UX
- 発生元: 2027-01-01利用者方針指定
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: #352
- 関連要求: R41/R46/R48（関連）
- 関連受け入れ条件: AC119〜122/AC137〜140
- 関連する改善項目: IMP-080・IMP-109・IMP-111
- 関連ADR: なし
- 関連Issue: [#352](https://github.com/mikoto2000/Mederium/issues/352)（関連 #155・#228・#229・#351・#353）
- 関連PR: [#364](https://github.com/mikoto2000/Mederium/pull/364)

### 背景・問題

基点では住人の世界所属が必須で、世界削除で住人の定義と記憶も削除していた。異世界移住は新IDで元住人を退役させていた。利用者から世界間移動、世界・場削除、ワールドセットの独立入出力のため世界未所属の住人を許容する指定があった。

### 改善案

住人の定義・本人記憶と世界所属・場配置・観察参加を分離。世界未所属・場未配置の住人を登録・管理し、後から所属・配置を明示設定する。世界・場をチェックせず住人のみのワールドセット入出力が可能で、取り込んだ住人は世界・場の同時選択有無にかかわらず世界未所属・場未配置・未参加を既定とする。未所属状態で観察・自動送信を開始しない。世界削除時に所属住人を必ず世界未所属・場未配置・未参加へ戻し、住人自体は削除しない（利用者追加決定）。最後の場を削除できる。場削除後も世界所属を維持し、移住で住人IDを保持する。旧履歴・利用実績・監査の元世界/場への帰属、記憶の本人境界、未確定処理の安全条件は維持する。未所属でも定義とモデルを編集し、評価・お手入れは所属後に行う。

### 採否・判断根拠

世界未所属を許容すること、住人のみの入出力と取り込んだ住人のデフォルト世界未所属は利用者指定により採用。世界削除時の全所属住人の世界未所属化も採用。場削除後の状態、ID維持、明示操作、未所属での評価と会計の4点は2027-01-02に利用者が採用。優先度P1は案。

### 現在の実装状況

PR #364 で main `b6e47bc` に統合した。schema 79、住人タブ、未所属からの登録・住人ファイル受入、所属・配置・解除、住人を保全する世界・場の削除を実装。公開履歴の閲覧と本人経験の投影を分離した。既存のワールドセット明示配置を維持し、#351 用に独立した共通受入を用意した。

独立レビューを受け、削除対象の世界・場に属する管理定義を削除トランザクションに含めた。前の世界で終了した持続力評価は元の会計と承認を保持し、移住先で条件を満たす場合は既存の明示確認で新規評価できる。通信中断後に精算して移住した場合は新規評価の拒否理由を表示する。観察準備では場未配置を表示し、対象住人の配置確認を開く。

### 実装・検証の根拠

[確定コメント](https://github.com/mikoto2000/Mederium/issues/352#issuecomment-8290880878)、[R41/R46](REQUIREMENTS.md#r46)、[SQLite と Fake IPC の検証記録](../verification/issue-352/RUN_RESULTS.md)。

### 残作業・未検証事項

未確認の受け入れ条件は検証記録に記載。#354 の候補で、所属・配置の絞り込みと削除保全の合同回帰を確認した。Windows WebView2 実機と #354 の統合後回帰が残る。#351 の独立選択と #353 の個別削除UIはそれぞれの Issue で追跡する。

### 更新履歴

- 2027-01-01: 利用者方針により #352 と IMP-110 を採用／未着手で登録。住人のみの入出力と取り込み時のデフォルト世界未所属を確定。優先度P1案。
- 2027-01-01: 世界削除時は所属住人を削除せず世界未所属にすることを利用者が明示決定。#352・#353に反映。
- 2027-01-02: 利用者が4点を採用。#352 の候補実装と隔離検証に着手し、対応状況を検証中に更新。
- 2027-01-02: 独立レビュー必須3件の修正と隔離回帰を候補に追加。対応状況は検証中。
- 2027-01-02: 再レビューを受け、移住先で持続力の新規評価を拒否する理由を表示。#355 統合後の `origin/main` を取り込み、開閉保持と #352 の関連操作を回帰確認。対応状況は検証中。
- 2027-01-02: PR #364 の main 統合を確認し、#354 候補で所属・配置と削除保全を合同検証した。[実行記録](../verification/issue-354/RUN_RESULTS.md#会計明細の再レビュー対応と-352-との合同検証)

<a id="imp-111"></a>

## IMP-111 箱庭の世界・場の個別削除と住人保全

- 分類: FEATURE/UX
- 発生元: 2027-01-01利用者体験評価・要望
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 #353
- 関連要求: R41/R46
- 関連受け入れ条件: AC119〜122/AC137〜140、#353 AC1〜6
- 関連する改善項目: IMP-080・IMP-110
- 関連ADR: なし
- 関連Issue: [#353](https://github.com/mikoto2000/Mederium/issues/353)（関連 #155・#228・#352）
- 関連PR: なし

### 背景・問題

利用者から世界・場の削除を可能にしたいとの要望。登録時の世界削除は観察先に限られ、場削除の製品画面入口がなかった。世界削除で住人も削除する旧契約は #352 が置き換えた。

### 改善案

箱庭の管理対象を観察先と独立に選び、世界・場を個別に削除する。対象・親世界・同名の識別、影響、不可逆性を明示し、専用削除ボタンで確定する。世界削除では現役の全所属住人を世界未所属・場未配置・未参加に戻し、場削除では世界所属を維持する。最後の場・世界を含めて、停止、排他、未精算・Unknown の拒否、本人記憶・出典、旧会計と監査の帰属を維持する。

### 採否・判断根拠

2027-01-02 の利用者合意で、観察先を切り替えない削除、専用ボタンと取消、削除後の管理詳細・観察選択の扱いを採用した。優先度 P1 は登録時の案。 [採用コメント](https://github.com/mikoto2000/Mederium/issues/353#issuecomment-8293999513)

### 現在の実装状況

専用ブランチに箱庭の世界・場の削除確認、単一の対象指定 IPC、SQLite 版 80 のガード、削除後の管理詳細の選択更新を実装した。受け入れ条件に沿って合成データで検証中。

### 実装・検証の根拠

[R41/R46](REQUIREMENTS.md) · [削除仕様](../design/WORLD_DELETION.md) · [#353 の AC 別検証記録](../verification/issue-353/RUN_RESULTS.md)

### 残作業・未検証事項

独立レビュー、PR と CI、main 統合後の回帰確認、Windows WebView2 実機での操作確認。住人本人の個別削除は #356、独立選択のワールドセット入出力は #351 が追跡する。

### 更新履歴

- 2027-01-01: 利用者要望により #353 と IMP-111 を採用／未着手で登録。優先度P1案。
- 2027-01-01: 世界削除時の所属住人の世界未所属化を採用方針として確定。
- 2027-01-02: 利用者が観察先と独立した対象指定、専用削除ボタンと取消、削除後の選択を採用。実装と合成検証に着手し、対応状況を検証中に更新。

<a id="imp-112"></a>

## IMP-112 箱庭ツリーの閲覧・設定対象と観察対象の分離

- 分類: UX/仕様変更
- 発生元: 2027-01-01利用者体験評価・方針指定
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 #354
- 関連要求: R01/R34/R46
- 関連受け入れ条件: AC75/AC101〜104/AC137〜138、今回の受け入れは #354 の AC1〜4
- 関連する改善項目: IMP-104・IMP-110・IMP-111・IMP-113
- 関連ADR: なし
- 関連Issue: [#354](https://github.com/mikoto2000/Mederium/issues/354)
- 関連PR: なし

### 背景・問題

箱庭で現在観察対象の世界・場以外の詳細を表示・設定するには、上段の選択で観察先を変更する必要がある。利用者指定は左ツリークリックで閲覧対象を切り替え、観察していない世界・場でも設定変更を可能にすること。

### 改善案

箱庭の右ペインの管理対象と観察対象を分離し、左ツリーの世界・場クリックで任意の対象を表示・設定する。観察対象の切替は独立した明示操作とする。非観察対象の安全な変更を可能にし、既存の停止・排他・版・操作世代・送信許可・本文制約を維持する。稼働中の別対象への変更を安全に局所化できない場合は理由を示す。箱庭で上段セレクトボックスを管理対象変更に使用しない。住人・利用量リンク、設定、活気、誤記訂正、削除が正しい選択対象を参照するようにする。

### 採否・判断根拠

利用者指定により閲覧・設定対象と観察対象の分離を採用。ヘッダーの具体表示と変更許可範囲は設計事項。優先度P1はAI案。

### 現在の実装状況

専用ブランチで、箱庭ツリーの管理選択を観察先から分離し、世界・場の詳細、住人・利用量への導線、観察先の明示切替を実装。既存レコードの版付き保存に対象を限定し、ターン中の設定は既存の安全な境界で適用する。活気の排他、WORLD の明示停止と確認、既存の世界削除条件を適用する。

### 実装・検証の根拠

[受け入れ条件別の実行記録](../verification/issue-354/RUN_RESULTS.md)、[箱庭ツリー画面仕様](../ui/UI_SPECIFICATION.md#箱庭ツリーの管理対象r46--imp-112)、[#354](https://github.com/mikoto2000/Mederium/issues/354)。

### 残作業・未検証事項

独立再レビュー後の PR 作成、最新 main の CI と統合後回帰、Windows WebView2 の実画面確認。個別削除は #353 の作業。

### 更新履歴

- 2027-01-01: 利用者指定により #354 と IMP-112 を採用／未着手で登録。優先度P1案。
- 2027-01-01: #354 の実装依頼を受けて着手。管理選択と局所保存を実装し、候補の受け入れ検証へ進んだ。
- 2027-01-02: #355 統合済みの main を #354 専用ブランチに取り込み、管理対象の世界 ID と箱庭ツリーの初期展開を接続した。[合同検証](../verification/issue-354/RUN_RESULTS.md#355-との合同検証)
- 2027-01-02: 箱庭経由の利用量に未確定・精算待ち明細を復元し、#352 統合済みの main を取り込んだ。 [再レビュー対応と合同検証](../verification/issue-354/RUN_RESULTS.md#会計明細の再レビュー対応と-352-との合同検証)

<a id="imp-113"></a>

## IMP-113 世界・場ツリーの開閉状態の維持

- 分類: BUG/UX
- 発生元: 2027-01-01利用者体験評価
- 登録日: 2027-01-01
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善 #355
- 関連要求: R46（関連）
- 関連受け入れ条件: AC137（関連）、#355 AC1〜3
- 関連する改善項目: IMP-104・IMP-112
- 関連ADR: なし
- 関連Issue: [#355](https://github.com/mikoto2000/Mederium/issues/355)
- 関連PR: [#363](https://github.com/mikoto2000/Mederium/pull/363)

### 背景・問題

観察タブの左ツリーで、選択場所にかかわらずユーザーが指定した世界の開閉状態を維持したいとの要望。

### 改善案

世界ID単位の開閉状態とツリー全体の開閉を選択状態から独立させ、同一/別世界の場選択、スナップショット更新、再マウント、タブ移動でも維持する。箱庭にも横展開する。初回の既定展開は既存方針維持を候補とし、再起動後の永続化は必須としない。選択や観察制約、在席者の表示は変更しない。

### 採否・判断根拠

利用者指定により、観察と箱庭で開閉状態を維持する。今回の候補はアプリ起動中だけ保持し、各タブの最初の一覧表示で既定の枝を開く。優先度P2案。

### 現在の実装状況

PR #363 を main `82342c4` へ統合し、観察と箱庭それぞれのツリー全体と世界 ID ごとの開閉状態を `ResourceApp` に保持する。対象切替に伴う画面の再マウントをまたいで開閉状態を引き継ぐ。箱庭の見出しに全体開閉を追加した。

### 実装・検証の根拠

利用者スクリーンショットと [#355](https://github.com/mikoto2000/Mederium/issues/355)。[UI 仕様](../ui/UI_SPECIFICATION.md#o01-場の観察)、[実装・検証記録](../verification/issue-355/RUN_RESULTS.md)、[Fake IPC/Playwright](../../ui/tests/e2e/observation-world-tree.spec.mjs) に対象操作と判定を記録。

### 残作業・未検証事項

#354 の専用候補で、観察先と異なる管理対象の選択と開閉保持を合同検証した。Windows WebView2 実機と、#354 統合後の同じ操作の回帰確認が残る。

### 更新履歴

- 2027-01-01: 利用者要望により #355 と IMP-113 を採用／未着手で登録。優先度P2案。
- 2027-01-01: #355 の実装候補と合成検証を記録し、採否「採用」のまま対応状況を「検証中」、対応フェーズを「P4後改善 #355」に更新した。 [検証記録](../verification/issue-355/RUN_RESULTS.md)
- 2027-01-02: PR #363 の main 統合を確認し、#354 候補で開閉保持と管理対象の選択を照合した。[合同検証](../verification/issue-354/RUN_RESULTS.md#355-との合同検証)

## IMP-107〜115 実装依存関係（2027-01-01）

今回の一連の改善について利用者依頼に基づき、必須先行（完了・統合の前提）と推奨順（独立着手可能）を区別する。採否・対応状況は個別項目の値を維持する。

| 改善項目 / Issue | 必須先行 | 必須後続 | 推奨先行（必須外） |
|---|---|---|---|
| [IMP-107](#imp-107) / [#349](https://github.com/mikoto2000/Mederium/issues/349) | なし | なし | なし |
| [IMP-108](#imp-108) / [#350](https://github.com/mikoto2000/Mederium/issues/350) | なし | なし | なし |
| [IMP-109](#imp-109) / [#351](https://github.com/mikoto2000/Mederium/issues/351) | IMP-110（#352） | IMP-115（#357） | IMP-108（#350） |
| [IMP-110](#imp-110) / [#352](https://github.com/mikoto2000/Mederium/issues/352) | なし | IMP-109・111・114（#351・#353・#356） | なし |
| [IMP-111](#imp-111) / [#353](https://github.com/mikoto2000/Mederium/issues/353) | IMP-110・112（#352・#354） | なし | なし |
| [IMP-112](#imp-112) / [#354](https://github.com/mikoto2000/Mederium/issues/354) | なし | IMP-111（#353） | IMP-107（#349） |
| [IMP-113](#imp-113) / [#355](https://github.com/mikoto2000/Mederium/issues/355) | なし | なし | IMP-112（#354） |
| [IMP-114](#imp-114) / [#356](https://github.com/mikoto2000/Mederium/issues/356) | IMP-110（#352） | なし | なし |
| [IMP-115](#imp-115) / [#357](https://github.com/mikoto2000/Mederium/issues/357) | IMP-109（#351） | なし | なし |

推奨の実装順: 独立UI修正（#349・#350）→ 基盤変更（#352・#354）→ 後続機能（#351・#353・#355・#356）→ #351による住人記憶引継ぎの機能代替確認後に単体入出力廃止（#357）。必須依存を満たす範囲で前倒し可。#352と#354は設計調整するが相互の必須依存にはしない。#353のバックエンド設計・実装は#354と並行可能。ただし任意の管理対象を削除するUIの統合完了には両基盤変更が必要。#355の観察画面の改善は独立着手可能で、#354統合後に箱庭ツリーを回帰確認する。#356は#353と削除の安全条件・保持範囲を調整し、#351と再取込の契約を確認する（必須依存にはしない）。

各Issue本体にも同じ関係を記載した。正式な管理台帳は本ファイル。

<a id="imp-114"></a>

## IMP-114 住人単体の削除機能

- 分類: FEATURE/UX
- 発生元: 2027-01-01利用者の追加Issue作成依頼
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 #356
- 関連要求: R41/R46
- 関連受け入れ条件: [356-1〜5](../quality/ACCEPTANCE_CRITERIA.md#issue-356)
- 関連する改善項目: IMP-080・IMP-109・IMP-110・IMP-111
- 必須先行: IMP-110（#352）
- 関連ADR: なし
- 関連Issue: [#356](https://github.com/mikoto2000/Mederium/issues/356)
- 関連PR: なし

### 背景・問題

世界削除時に所属住人を削除せず世界未所属に戻す方針に伴い、住人自身が不要になった場合に単独の削除操作が必要となる。現行製品の住人カードと専用削除コマンドの検索では単体削除を確認できず、初期UIのD05は参考モックである。

### 改善案

住人タブで対象名・所属・IDと影響を確認し、「この住人を削除」で確定する。世界未所属・場未配置・場配置済みの住人を対象にし、在席中は通常の退出を求める。停止・未精算/Unknown・隔離・排他・版と操作世代の条件を確認して、本人データの削除を一括確定する。公開記録と当時の名前、他住人の記憶、元の確定会計・監査、再利用しない最小IDと受入票を保持する。[削除契約](../design/RESIDENT_DELETION.md)

### 採否・判断根拠

利用者の起票依頼により住人単体の削除を採用。2027-01-02 に削除と保全の範囲、在席中に先に退出する方針、名前再入力のない専用ボタンを合意した。優先度P1は案。IMP-110の住人管理と所属分離が必須先行。IMP-111と削除契約、IMP-109と再取り込み契約を調整する。[実装前合意](https://github.com/mikoto2000/Mederium/issues/356#issuecomment-8294029517)

### 現在の実装状況

専用ブランチで住人タブの確認、Native の停止・版・世代照合、SQLite の本人データ削除、受入票の削除済み表示を実装した。独立レビューを受け、確定前に旧元気口座の訂正制限を表示し、DEV の一覧・詳細から削除済みIDを除外した。#353 を取り込み、公開済み v80 の次に住人削除の v81 を適用する。main への統合は未完了。

### 実装・検証の根拠

[確認 UI](../../ui/src/ResidentDeletion.tsx) · [Native の確定](../../crates/mederium-desktop/src/generation2/resident_deletion.rs) · [SQLite 移行](../../crates/mederium-desktop/schema/resources_0081.sql) · [検証記録](../verification/issue-356/RUN_RESULTS.md)

### 残作業・未検証事項

#351 の選択入出力との合同回帰は同 Issue の取り込み後に行う。旧形式の受入・再取り込みと #353 の世界・場削除は今回の合同回帰の対象。独立再レビュー、PR、CI、main 統合と回帰、専用 worktree の後片付けが残る。[検証記録](../verification/issue-356/RUN_RESULTS.md)

### 更新履歴

- 2027-01-01: 利用者依頼により #356 と IMP-114 を採用／未着手で登録。必須先行は IMP-110。優先度P1案。
- 2027-01-02: 利用者合意に基づき、住人単体削除の候補を実装。採用を維持し、対応状況を検証中へ更新した。
- 2027-01-02: 独立レビューの必須2件を修正し、#353 との合同回帰を実施。採用・検証中を維持する。

<a id="imp-115"></a>

## IMP-115 住人単体入出力をワールドセットに統合して廃止

- 分類: 仕様変更/UX
- 発生元: 2027-01-01利用者方針指定
- 登録日: 2027-01-01
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 改善 #357
- 関連要求: R46・R48
- 関連受け入れ条件: AC146〜148、#357 AC1〜5
- 関連する改善項目: IMP-103・IMP-109・IMP-110
- 必須先行: IMP-109（#351）
- 関連ADR: なし
- 関連Issue: [#357](https://github.com/mikoto2000/Mederium/issues/357)（関連 #229・#256・#301・#351・#352）
- 関連PR: 未作成（独立レビュー後）

### 背景・問題

住人単体の定義・記憶付き入出力とワールドセットの入出力は機能が重複する。現行ワールドセットv2は長期記憶本文を初期長期記憶として取り込むのみで、単体の記憶付きファイルは未整理の本人経験、記憶整理位置、確定長期ブロック等も扱う。利用者はワールドセットに未整理個別経験・記憶整理位置を含めたうえで住人単体入出力を機能削除する方針を指定した。

### 改善案

#351 で成立した住人のみの定義・記憶付き入出力を使い、ワールドセットへ一本化する。同一ストアの移住・複製、本人記憶と受入票の永続化は共有処理を使う。

### 採否・判断根拠

2027-01-02 の利用者合意で旧単体 ZIP の読み込み廃止・移行案内と元気の初期化を確定した。元のストアから直接書き出すか、固定旧版の隔離 Debug 環境で再書き出しする。IMP-109 を必須先行とし、優先度 P1 は提案値を維持する。[利用者合意](https://github.com/mikoto2000/Mederium/issues/357#issuecomment-8296782303)

### 現在の実装状況

候補ブランチで単体専用の通常 UI、IPC、権限を廃止した。統一入口では旧形式を取り込まず、対象版に移行案内を出す。既存 DB のスキーマと同一ストアの転送契約を維持する。

### 実装・検証の根拠

[利用手順と移行](../design/WORLD_PACKAGE_TRANSFER.md#旧住人-zip-の移行) · [AC 別の実行結果](../verification/issue-357/RUN_RESULTS.md)

### 残作業・未検証事項

対象 SHA の CI、統合と main 回帰。独立レビューは候補 0e034b4 の AC1〜5 を確認した。実ダイアログなど候補で未実測の項目と基点から残る失敗は実行記録を参照する。

### 更新履歴

- 2027-01-01: 利用者方針により #357 と IMP-115 を採用／未着手で登録。必須先行 IMP-109。P1案。
- 2027-01-02: 利用者合意後に統一入口と移行案内を実装し、採用／検証中へ更新。
- 2027-01-02: 独立レビューを受け、Windows の ZIP 選択手順と旧4形式の合成移行を再実行する手順を追加。

<a id="imp-116"></a>

## IMP-116 住人一覧の見出し・登録・削除ボタンとカードレイアウトの整理

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・修正方針指定
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: V1 #371
- 関連要求: R46（関連）
- 関連受け入れ条件: [371-1〜7](../quality/ACCEPTANCE_CRITERIA.md#issue-371)
- 関連する改善項目: IMP-110・IMP-114・IMP-124・IMP-125・IMP-127
- 関連ADR: なし
- 関連Issue: [#371](https://github.com/mikoto2000/Mederium/issues/371)（関連 #313・#352・#356・#379・#380）
- 関連PR: 未作成（進行役が担当）

### 背景・問題

世界未登録・未所属住人の一覧で「住人」見出しが重複し、登録ボタン・削除ボタンが離れて配置され、各住人が明確な枠で囲まれていないとの利用者指摘。追加報告（2027-01-02）：所属・配置済み住人の枠付きカードと未所属住人の枠なし表示が混在し、所属情報・変更・削除がカード外に出る。準備・招待等の表示や操作が重複し、狭い4列表示で折り返しが多い。

### 改善案

重複するサブセクション見出しを削除し、ページ見出し「住人」の同じ行右端に「新しい住人を登録」を置く。「削除を確認」を「削除」に変更し、カード下段の操作列の右端に置く（追加合意により当初の住人名と同じ行右端から変更）。各住人を既存の住人カードに合わせた枠・角丸・余白で囲う。世界所属/未所属など表示分岐で見た目を統一し、意味のある別画面見出しや既存の表示・操作を維持。長い名前・狭幅の折り返し、二重枠防止、見出しへのフォーカス復帰を考慮する。削除ボタンは確認を開くだけとし、明示確定・対象照合・停止等の安全条件や削除範囲を変更しない。

世界所属・未所属、場配置済み・未配置、別世界、準備・活動状態にかかわらず、通常の住人一覧と箱庭からの世界／場別一覧で単一の住人カードコンポーネントを利用する。各住人の情報と操作を一つの枠内に収め、重複する外側の情報・操作を廃止する。上段はアイコン・住人名・準備／活動状態・設定を見る、中段は元気・所属世界・配置先・モデル、準備不足時だけ不足項目と準備導線、下段は所属・配置変更→誤記訂正→削除（右寄せ）とする。持続力・記憶特性等の詳細を設定に集約し、既存評価・お手入れ等の機能と必要な操作導線、安全条件を維持する。色だけで状態を示さない。

固定列数を廃止し、最低幅約320pxを目安とする可変グリッド、狭幅は1列・利用可能幅、操作の折り返し、長い名称・拡大・キーボード操作、自然な整列を考慮する。準備案内のないカードに不要な大きな空白を強制しない。

IMP-125（#380）統合後は招待ボタン／招待待ちを廃止し、配置・準備・活動状態を区別して表示する。#371が先行する場合は従来の必須操作をカード内に保持し、#380で除去する。本項目単独で参加・評価・削除等の契約を変更しない。IMP-124（#379）の管理対象分離と整合させる。

追加合意（2027-01-02）：#382統合後は初回評価ボタンをカードから除去し、未評価は観察開始時に自動評価する予定として表示。設定不足・失敗・要復旧の導線と明示再評価を維持する。#371先行時は既存必須操作を維持し合同回帰する。

### 採否・判断根拠

利用者が具体的なレイアウトを指定したため採用。P2はAIによる優先度案。具体的なスタイルは既存UIに準拠する。2027-01-02の追加採用により、単一カードコンポーネント・情報と操作の構成・可変列数・下段の削除配置・#380との整合を採用範囲に追加。

### 現在の実装状況

専用ブランチの候補で通常一覧と箱庭からの世界・場別一覧を共通カード化した。名前と準備・在席、元気・配置・モデル、各対象で利用できる設定・所属変更・訂正・削除をカード内に表示する。現行の招待・退出と明示確認は既存サービスを使う。狭幅と拡大で操作列とナビゲーションを折り返す。独立レビューを受け、未所属住人の設定保存後のフォーカス復帰と、狭幅・拡大時の削除確認を修正した。独立 GO の先行候補を公開 main `2d5ea07` に載せ直し、全住人ナビ・絞り込み、所属・配置ツリー、個別評価の表示、現行のモデル表示と手動設定を共通カードの導線で回帰した。さらに [PR #394](https://github.com/mikoto2000/Mederium/pull/394) 統合後の公開 main `5152beb` に載せ直し、カードの既定利用・個別指定、設定の選択肢、評価確認のモデル表示を公開基点に合わせた。独立 GO の候補を [#378 / PR #398](https://github.com/mikoto2000/Mederium/pull/398) 統合後の公開 main `f84abe5` に載せ替え、準備の再進入、遅延した読み取り・保存完了の隔離、設定からの戻りを合同で確認した。独立 GO の合同候補を [#391 / PR #399](https://github.com/mikoto2000/Mederium/pull/399) 統合後の公開 main `9b04edd` に載せ替え、日誌と利用量の現行導線、共通 fixture、#378 の準備再進入を共通住人カードと合同で確認した。独立 GO の合同候補を [#375 / PR #400](https://github.com/mikoto2000/Mederium/pull/400) 統合後の公開 main `a37ba9a` に載せ替え、全画面の準備待機・再取得中の遷移元とフォーカス、#378 の準備入口、#391 の日誌・利用量を住人カードと合同で確認した。公開 main への統合前。

### 実装・検証の根拠

[ResourceResidentCard](../../ui/src/ResourceResidentCard.tsx) · [一覧と対象選択](../../ui/src/ResourceManagement.tsx) · [削除確認](../../ui/src/ResidentDeletion.tsx) · [要件別の合成検証記録](../verification/issue-371/RUN_RESULTS.md)

### 残作業・未検証事項

別世界の元気実値・詳しい準備理由、管理住人情報を持たない互換経路のモデルは既存読取りが返さない場合がある。その場で取得できた事実を表示し、不足項目は対象の場を観察先に選んで確認できるよう案内する。#380 の自動参加と招待廃止、#382 の観察開始連動の初回評価は後続範囲。統合済み #381 の実行時契約の検証は #381 の記録で追跡する。合同候補の独立レビュー、実機表示、公開 CI、main 統合と統合後の回帰は未実施。

### 更新履歴

- 2027-01-02: 利用者指定により #371 と IMP-116 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者合意により、共通カード、情報・操作の構成、下段の削除配置、可変グリッド、IMP-124・IMP-125との整合と回帰条件を #371 と本項目に追加。採用／未着手・P2案を維持。
- 2027-01-02: #382の観察開始時自動評価方針と整合させ、関連する表示・準備・回帰条件を追記。既存の採否・対応状況・優先度を維持。
- 2027-01-02: 共通カードの候補を実装し、合成の通常入口で検証。採用を維持し、一部実装済みとして候補・制約・残検証を記録。
- 2027-01-02: 独立レビューの必須2点を修正し、同名の未所属住人の保存、拡大した削除確認とフォーカスを合成環境で回帰した。採用・一部実装済みを維持。
- 2027-01-02: 独立 GO の候補を #380 統合後の公開 main `2d5ea07` に合同し、関連する表示・既存操作と基点との差を検証した。採用・一部実装済みを維持。
- 2027-01-02: 独立 GO の合同候補を PR #394 統合後の公開 main `5152beb` に合わせ、住人カードで既定モデルと個別指定を表示する。採用・一部実装済みを維持。
- 2027-01-02: 独立 GO の `1d1928b` を #378 統合後の公開 main `f84abe5` に載せ替えた。#371 の合成回帰と #378 の準備再進入・設定からの復帰を同じ基点で照合し、採用・一部実装済みを維持。
- 2027-01-02: 独立 GO の `600adbf` を #391 統合後の公開 main `9b04edd` に載せ替えた。製品・試験の差分を維持し、住人・準備と #391 の置換を含む合成22ファイルを比較。時間切れの単独再試を含め基点210/210、候補214/214。採用・一部実装済みを維持。
- 2027-01-02: 独立 GO の `3899231` を #375 統合後の公開 main `a37ba9a` に載せ替えた。同じ合成25ファイルで基点278/278、候補282/282。採用・一部実装済みを維持。


<a id="imp-117"></a>

## IMP-117 初期設定ウィザードから接続先を編集できるようにする

- 分類: BUG/UX
- 発生元: 2027-01-02利用者体験評価・修正方針指定
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: Windows通常版 #372
- 関連要求: R08（関連）
- 関連受け入れ条件: AC46（関連）
- 関連する改善項目: IMP-017・IMP-081
- 関連ADR: なし
- 関連Issue: [#372](https://github.com/mikoto2000/Mederium/issues/372)（関連 #163・#209）
- 関連PR: 未作成（候補ブランチ `codex/issue-372-ux`）

### 背景・問題

初期設定の「観察をはじめる準備」の「次の1手」で、URLの誤入力により送信先承認がアドレス解決エラーとなった。エラーは「接続先を編集」でURLを見直すよう案内するが、同画面には承認ボタンしかなく、直接訂正できないとの利用者指摘。

### 改善案

登録済み接続先の「送信先を承認」と同じ領域に「接続先を編集」を追加し、失敗前後とも編集可能にする。表示対象の接続先IDで既存編集UIを開き、保存・取消後はウィザードに戻る。保存後は最新状態から次の手順を再判定し、必要なら変更後の送信先を明示承認する。旧承認・確認の扱い、認証情報、操作中等の制約は既存契約を維持し、意図しない外部送信・自動承認・再送や重複登録を行わない。

### 採否・判断根拠

利用者が修正ボタンの追加を指定したため採用。初期設定の継続を妨げるため優先度P1をAI提案とする。既存編集機能の再利用を優先し、ウィザード全面再設計は対象外。

### 現在の実装状況

専用ブランチで「次の1手」から表示対象 ID の既存編集ダイアログを開ける。取消と保存後は準備へ復帰し、最新の適用状態と送信先承認に従って次の操作を表示する。編集開始時の版と保存直前の登録を照合する。main への統合待ち。

### 実装・検証の根拠

利用者報告を基に、世界未登録の準備からアドレス解決失敗、URL 訂正、再承認、モデル登録を Fake IPC で検証した。取消、対象 ID、競合、読取再試行、旧承認・一覧候補の失効、設定入口の回帰を含む。 [実行記録](../verification/issue-372/RUN_RESULTS.md) · [UI仕様](../ui/UI_SPECIFICATION.md#i02-初期設定) · [AC46](../quality/ACCEPTANCE_CRITERIA.md) · [初回モデル導入設計](../design/FIRST_MODEL_ONBOARDING.md)

### 残作業・未検証事項

PR 作成、独立レビュー、CI、main 統合と #374・#375・#378 の変更を加えた後の回帰が残る。Windows 実製品、実ユーザー DB、実 API は未検証。

### 更新履歴

- 2027-01-02: 利用者指定により #372 と IMP-117 を採用／未着手で登録。優先度P1案。
- 2027-01-02: 実装依頼を受け、対象 ID の編集導線と合成回帰を専用ブランチに追加。採用／検証中に更新。 [実行記録](../verification/issue-372/RUN_RESULTS.md)
- 2027-01-02: #373・#376・#381 が統合された公開 main に候補を載せ直し、通知・停止・モデル表示を含む合同回帰を実施。採用／検証中。 [合同回帰の記録](../verification/issue-372/RUN_RESULTS.md)

<a id="imp-118"></a>

## IMP-118 全画面のエラー・警告・通知の表示設計を見直し統一する

- 分類: BUG/UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: V1向けUX改善 #373
- 関連要求: R16/R43（関連）
- 関連受け入れ条件: AC46/AC109/AC124〜127（関連）、373-1〜8
- 関連する改善項目: IMP-053・IMP-086・IMP-090・IMP-091・IMP-094・IMP-117
- 関連ADR: なし
- 関連Issue: [#373](https://github.com/mikoto2000/Mederium/issues/373)（関連 #308・#169・#170・#193・#372）
- 関連PR: なし

### 背景・問題

接続先承認の失敗後に設定タブ上部へ接続先エラーの長文バナーが表示される利用者スクリーンショットと、全般的なエラー・警告の出し方に対する改善要望。対象や対処操作から離れた通知、古い操作結果の残留、通知に伴うレイアウトシフトを抑え、正常時は静かに、異常時は原因と対処を明確にする。

### 改善案

全画面の通知を棚卸しし、種類・対象・表示場所・消去条件を共通仕様と部品にまとめる。入力エラーは欄直下、操作失敗は対象カード・セクション・ダイアログ内、警告は関連項目付近、操作成功は非モーダルのトースト（3〜5秒を初期案）、観察異常停止は観察ステータス領域、アプリ全体の重大な異常のみ全体バナー、重要操作の確認はモーダルとする。原因・必要な対処・操作導線を明示し、色だけでなくアイコンと文言で分類する。

一過性の操作結果と継続する問題状態を分離し、対象ID・操作元画面・操作世代により通知を管理する。通知を閉じても未解消状態や再開・承認制約を失わない。無関係なタブ／対象への残留と遅延結果の取り違え、トーストによるレイアウトシフト・開閉時のちらつき・主要操作の遮蔽を避ける。通知のために外部送信・自動再開を追加せず、機密情報や非公開本文を露出させない。既存OSネイティブ停止通知を維持する。

対象は観察（通常・コンパクト）、箱庭、初期設定、住人、観察仲間、利用量、設定、各フォーム・モーダル・復旧画面等の全画面。通知センター・永続通知履歴・新規OS通知機能・ドメインの安全条件変更は対象外。

### 採否・判断根拠

AIによる表示設計の改善提案を利用者が採用したため登録。初期設定と放置中の異常把握に関係する横断UX改善として優先度P1を提案する。既存改善の状態は変更しない。IMP-117（#372）は独立着手可能とし、接続先エラー導線の統合検証では調整するが必須先行にはしない。

### 現在の実装状況

専用ブランチに操作元・対象版・ダイアログの開閉世代に結び付く結果表示、最新1件の4秒トースト、主要な入力欄の個別エラー、通常・コンパクト観察の停止案内を実装した。接続先承認の失敗は既存の承認画面に表示し、閉じた後の設定上部への再掲を解消した。既存の承認・停止・会計と復旧の状態は各画面で確認できる。

独立レビュー後、「処理の停止を要求」の受付を操作元ダイアログに置き、停止前の経路確認プレビューの表示寿命を終了するようにした。トレイ格納確認の再表示に失敗した際の案内はタスクトレイ設定欄にまとめた。

### 実装・検証の根拠

利用者スクリーンショットと採用指示、[#373](https://github.com/mikoto2000/Mederium/issues/373)、[UI仕様](../ui/UI_SPECIFICATION.md)、[棚卸し](../verification/issue-373/INVENTORY.md)、[基点比較・実行記録](../verification/issue-373/RUN_RESULTS.md)。

### 残作業・未検証事項

Windows実製品の画面、スクリーンリーダー、OS通知の実機確認を残す。接続先編集・再進入・取り込み結果など関連 Issue との合同回帰、必須3件の独立再レビュー、公開 CI、マージ後回帰と worktree の削除は進行役の工程で確認する。

### 更新履歴

- 2027-01-02: 利用者採用指示により #373 と IMP-118 を採用／未着手で登録。優先度P1案。
- 2027-01-02: #373 の専用ブランチで共通通知と主要画面への適用を実装し、採用／一部実装済みに更新。Windows実機と合同回帰の完了条件を保持。 [実行記録](../verification/issue-373/RUN_RESULTS.md)
- 2027-01-02: 独立レビューの必須3件を同じブランチで修正し、合成 IPC で再現と回帰を確認。採用／一部実装済みを維持。 [実行記録](../verification/issue-373/RUN_RESULTS.md#独立レビュー-760f2df-の必須修正)

<a id="imp-119"></a>

## IMP-119 送信先承認の平文送信セレクトボックスを廃止し認証方式に応じた確認にする

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: P4後改善 #374
- 関連要求: R08/R09（関連）
- 関連受け入れ条件: AC16/AC46（関連）、#374の受け入れ条件
- 関連する改善項目: IMP-017・IMP-117・IMP-118
- 関連ADR: なし
- 関連Issue: [#374](https://github.com/mikoto2000/Mederium/issues/374)（関連 #209・#372・#373）
- 関連PR: [#425](https://github.com/mikoto2000/Mederium/pull/425)

### 背景・問題

送信先承認ダイアログで平文送信の「許可しない」「本文だけ許可」「この接続専用キーと本文を許可」の3択を利用者が選ぶ必要がある。既に設定された認証方式と確認済み経路に応じて必要な承認範囲を判定できるため、不要な選択負担を減らしたいとの利用者要望。

### 改善案

3択セレクトボックスを廃止する。HTTPSは通常の送信先承認、許可可能なローカルHTTPの認証なしは本文の非暗号化リスク表示と明示的な平文送信承認、キー認証ありはHTTPS推奨・本文とキーの非暗号化リスク・接続専用の制限キーの必要性を表示し、追加確認チェックボックス（初期OFF）と明示承認を求める。拒否は取消／閉じる操作で承認せず退出できる。既存の承認取消契約も維持する。

内部のDenied／BodyOnly／DedicatedKeyAndBodyの区別、ネイティブ検証、認証情報の結び付け、経路・認証方式・版・期限等の変更時の失効・再確認、公衆HTTP拒否・TLS検証等のセキュリティ契約は維持する。確定前の暗黙の承認・権限昇格・外部推論を行わない。設定画面・初期設定ウィザードなど共通承認UIの全入口に適用する。

### 採否・判断根拠

利用者がAIの改善案を採用したため登録。安全条件を変えないUI簡素化としてP2をAI提案とする。IMP-117・IMP-118と表示の整合・合同回帰は行うが必須先行にはしない。

後続の着手指示は、独立設計に沿った利用者向けの表示と説明を許可した。今回の実装範囲はこの指示による。「採用」は登録時の判断を保持する。

### 現在の実装状況

設定の接続先カード、初期設定ウィザード、モデル登録の共通確認から3択セレクトボックスを廃止し、確認済みの通信方式・認証方式に応じた明示承認へ変更した。HTTPSは通常の送信先承認のみ、ローカルHTTPの認証なしは本文の平文リスクを表示して `BodyOnly`、APIキー認証ありはHTTPS推奨・本文とキーのリスク・接続専用の制限付きキーを表示し、初期値OFFの追加チェック後に `DedicatedKeyAndBody` を送る。未確認・不一致の経路は承認を無効化し、取消・閉じる・未チェックでは承認しない。再確認・期限切れ・接続や認証方式の変更で確認とチェックをリセットする。

Native・IPC・実行契約・資格情報の非露出は変更せず、既存の `Denied` / `BodyOnly` / `DedicatedKeyAndBody` と送信前照合を維持した。

### 実装・検証の根拠

[PR #425](https://github.com/mikoto2000/Mederium/pull/425)（`codex/issue-374-approval-ui`、基点 main `2742f2a4f324f09c4088900ee6c12320bcb10505`）、[実装・検証記録](../verification/issue-374/RUN_RESULTS.md)、[UI仕様](../ui/UI_SPECIFICATION.md#m06-送信先確認の通信方式認証方式374)、[AC16/AC46](../quality/ACCEPTANCE_CRITERIA.md)、[SECURITY](../design/SECURITY.md)、[共通確認の表示](../../ui/src/ResourceConnections.tsx)、[経路ポリシー](../../crates/mederium-desktop/src/route_policy.rs)、[#374](https://github.com/mikoto2000/Mederium/issues/374)。

### 残作業・未検証事項

実WebView2・実Tauriの画面、実接続先・実LLM・実利用者DB、読み上げ実機、公開CIは未検証。ローカルChromeと合成Fake IPC、およびNativeの独立試験で受入範囲を確認した。

### 更新履歴

- 2027-01-02: 利用者採用指示により #374 と IMP-119 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 後続の限定着手指示により表示と説明を実装し、採用／一部実装済みに更新。判定と未達項目は[検証記録](../verification/issue-374/RUN_RESULTS.md)に記録。
- 2027-01-02 — #372・#373 を含む `27e0b4dc` へ載せ替え、3入口で URL 訂正、承認失敗の通知、平文警告と明示承認を合同回帰。採用／一部実装済みを維持。
- 2027-01-02 — #377 を含む `10b9c55c` へ載せ替え、3入口の送信先確認とワールドセット取り込みの操作元通知を再検証。採用／一部実装済みを維持。
- 2027-01-02 — 元Issueの残件として3択を廃止し、認証方式別の明示承認、初期OFFのキー送信チェック、未確認経路の承認無効化、再確認時のリセットを実装。設定・初期設定・モデル登録の3入口を Fake IPC/Playwright と Native 回帰で確認し、採用／検証中に更新。 [PR #425](https://github.com/mikoto2000/Mederium/pull/425) · [検証記録](../verification/issue-374/RUN_RESULTS.md)

<a id="imp-120"></a>

## IMP-120 初期設定ウィザードの処理待ち・画面切り替え時にローディングを表示する

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・改善要望
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 初期設定UX #375
- 関連要求: R08/R16（関連）
- 関連受け入れ条件: AC46（関連）、#375の受け入れ条件
- 関連する改善項目: IMP-017・IMP-086・IMP-117・IMP-118・IMP-119・IMP-127
- 関連ADR: なし
- 関連Issue: [#375](https://github.com/mikoto2000/Mederium/issues/375)（関連 #308・#372・#373・#374）
- 関連PR: [#400](https://github.com/mikoto2000/Mederium/pull/400)（準備の待機表示）、[#409](https://github.com/mikoto2000/Mederium/pull/409)（#382 の関連実装）

### 背景・問題

初期設定ウィザードで次の手順へ進む操作後、数秒間前画面が残ることがあり、処理中なのか無反応なのか分からないとの利用者指摘。

### 改善案

ウィザードの画面遷移では、アプリ画面全体を半透明のローディングオーバーレイで覆い、中央にスピナーと短い処理中文言を表示することを原則とする。前画面を背景に残し、次の画面・最新状態の描画準備が完了してから解除する。画面内で完結する部分取得は対象領域、単独のボタン操作はボタン内、バックグラウンド観察は操作を妨げないステータス表示と使い分け、重複表示を避ける。実際の非同期処理・遷移準備に紐づけ、固定の待ち時間を加えず短時間処理のちらつきを抑える。オーバーレイ中はマウス・キーボード等による不要な背景操作をブロックして二重実行や競合を防ぎ、既存の有効な停止・取消はオーバーレイ上等から利用できるようにする。成功時は最新状態に遷移し、失敗・タイムアウト・取消・画面離脱時は解除して必要な対処を示す。遅延結果で別対象・新しい操作を誤更新しない。自動再送・自動承認は追加しない。

共通の表示機構をウィザードの全ステップに横展開し、読み上げ・キーボード・動き低減・狭幅／拡大表示に配慮する。無関係な背景処理での表示、アプリ全体のローディング再設計、処理速度自体の改善は対象外。

追加合意（2027-01-02）：#382の観察開始前の長時間自動評価では、準備中表示に完了数／対象数と住人別・評価種類別の状態、失敗・要復旧、停止／取消導線を表示する。実行制御は#382を正本とし、通常観察のバックグラウンド処理を覆わない。

### 採否・判断根拠

利用者の具体的な表示改善要望により採用。2027-01-02の追加合意により、画面遷移は局所表示ではなく全画面オーバーレイを原則とする。設定時の操作状態を明確化するUX改善として優先度P2をAI提案とする。関連修正との合同回帰を行うが必須依存は設定しない。

### 現在の実装状況

PR #400（`a37ba9a`）でウィザードの画面遷移と状態取得に共通の全画面待機表示を公開 main に統合した。接続先、送信設定、モデル、世界・場、住人、復旧、観察への案内および準備への戻りで利用する。PR #409（`db100a8`）で #382 の限定自動評価と観察画面の進捗欄が公開 main に統合された。

#375 の後続候補は、その進捗欄で評価項目の完了数と対象数を明示し、短い読み上げ要約、状態の詳細リスト、狭幅・拡大時の表示を整える。件数計算、状態、警告と既存操作は現行の契約に従う。実行制御の正本は #382。採用・一部実装済みを維持する。

### 実装・検証の根拠

利用者の体験報告と [#375](https://github.com/mikoto2000/Mederium/issues/375)、[初回モデル導入設計](../design/FIRST_MODEL_ONBOARDING.md)、[I02](../ui/UI_SPECIFICATION.md#i02-初期設定)。[実装と合成検証](../verification/issue-375/RUN_RESULTS.md)に対象手順、各受け入れ条件の結果、安全性、未検証事項を記録。

### 残作業・未検証事項

後続候補の独立レビュー、CI、公開統合、準備・観察の各操作を組み合わせた合同回帰は未実施。実 WebView2、実機のブラウザー拡大とスクリーンリーダーも未確認。 [後続候補の検証](../verification/issue-375/RUN_RESULTS.md#観察画面の評価進捗表示)

### 更新履歴

- 2027-01-02: 利用者要望により #375 と IMP-120 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者合意により、ウィザードの画面遷移時は全画面オーバーレイ方式を原則とする方針に更新。局所処理等は表示を使い分ける。採用／未着手・P2案を維持。
- 2027-01-02: #382の観察開始時自動評価方針と整合させ、関連する表示・準備・回帰条件を追記。既存の採否・対応状況・優先度を維持。
- 2027-01-02: 実装許可を受け、独立部分のローディング表示を #375 候補に実装。採用を維持し、一部実装済みに更新。#382 に伴う表示と公開統合を継続課題とする。
- 2027-01-02: 独立レビューで指摘された、最初の世界・場の反映中に準備を開く操作と、表示猶予中の管理対象変更を修正。各経路を合成テストに追加し、採用・一部実装済みを維持。 [レビュー指摘の検証](../verification/issue-375/RUN_RESULTS.md#独立レビュー指摘の修正)
- 2027-01-02: 限定範囲の独立 GO を得た候補を、#378 などが統合された公開 main `f84abe52` に載せ替えた。#373 の通知、#378 の再進入・読取、#382 の個別評価状況を保持し、採用・一部実装済みを維持。 [合同回帰](../verification/issue-375/RUN_RESULTS.md#公開-main-f84abe52-との合同回帰)
- 2027-01-02: 合同候補の独立レビューで、保存済み状態の読み取り中に遷移元が消えることを確認し修正。#391 統合後の公開 main `9b04edd1` に載せ替え、採用・一部実装済みを維持。 [背景保持の回帰](../verification/issue-375/RUN_RESULTS.md#背景保持の修正と公開-main-9b04edd1-での合同回帰)
- 2027-01-02: PR #400 と #382 の PR #409 の公開統合を確認し、既存進捗欄の単位・読み上げ・表示に限定した後続候補を記録。採用・一部実装済みを維持。 [単独表示の検証](../verification/issue-375/RUN_RESULTS.md#観察画面の評価進捗表示)


<a id="imp-121"></a>

## IMP-121 接続先・モデルの確認処理から世界依存を解消し、不要な世界依存を横断調査する

- 分類: BUG/UX/仕様変更
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 実装済み
- 対応フェーズ: P4後改善 #376
- 関連要求: R08/R09/R16/R29/R36/R33/R46（関連）
- 関連受け入れ条件: AC46/AC92/AC95/AC111/AC112/AC137/AC162（関連）、#376の受け入れ条件
- 関連する改善項目: IMP-017・IMP-106・IMP-110・IMP-111・IMP-117・IMP-120・IMP-123・IMP-124
- 関連ADR: なし
- 関連Issue: [#376](https://github.com/mikoto2000/Mederium/issues/376)（関連 #209・#210・#340・#352・#353・#372・#375・#378・#379）
- 関連PR: [#383](https://github.com/mikoto2000/Mederium/pull/383)

### 背景・問題

世界未作成状態でAPI形式確認画面を開くと世界作成を求められるとの指摘。確認は固定入力による接続先・モデルの機能確認で、世界・場・住人・記憶自体は不要。旧来の世界IDを前提とする確認・利用量処理が設定順序を不必要に制限している。

追加再現（2027-01-02）：世界作成／取り込み後も観察対象の世界・場を未選択のまま設定から「API形式とモデル情報を確認」を開くと、世界作成を求める同じ案内が残り、「API形式を確認」が無効であるとの利用者報告。世界の登録・箱庭の管理対象と現在の観察対象は別であり、後者が未選択でも確認できる必要がある。当時の想定回避策は箱庭で場を選択し「この場を観察する」で観察対象を設定すること（観察開始は不要）だったが、実機成功は未確認。恒久対応（PR #396）で観察先を前提から外したため、この再現条件は解消済み。

### 改善案

世界・場の管理と接続先・モデル管理を独立させ、API形式確認・モデル応答確認を世界未作成／選択なしでも利用可能にする。世界作成済み・管理対象あり・観察対象未選択でも同じ契約を満たし、誤った世界作成案内や世界・場の暗黙選択による迂回を行わない。UIの制約に加えてNative・永続化・利用量／会計・確認候補のbinding・復旧の実際の依存を解消する。接続先・モデル・経路・認証・版等の本来必要な事実に結果を紐づけ、無関係な世界の追加・切替・削除で失効させない。架空の世界を作らず、確認利用量は世界非所属の接続確認用途として記録・可視化し、世界ゼロ件でも未確定・精算・復旧を確認できるようにする。既存の明示承認、経路検証、実質的な対象変更時の再確認、試行制限、停止・取消、Unknown・未精算・隔離・全体ガード、重複防止、情報境界、会計履歴の保全は維持する。

UI・ウィザード・IPC・Native/domain・ストレージ・利用量／診断／復旧画面・仕様・テストを横断調査し、世界の存在・選択・IDが必要な機能を「必須／不要／条件付き」に分類、理由・実装箇所・対応方針・検証項目を一覧化する。接続先・認証・モデル設定や世界未所属住人の登録・管理・入出力・削除を回帰確認し、持続力・記憶特性等の住人評価の入力／所属／会計上の依存も調査する。意味上不要で安全に解消可能な依存は修正し、判断・大規模移行等が必要な箇所は別Issueへ切り出す。場の作成・場への招待・観察・世界固有の操作は正当な世界／場依存を維持する。

### 採否・判断根拠

AIの改善案と、不要な世界依存の横断調査を利用者が採用したため登録。初期設定で不要な世界作成を強いる問題と横断的な所有関係の整理を優先し、P1をAI提案とする。IMP-106（#340）の予算管理の見直し、IMP-110（#352）の世界未所属住人方針等と整合させる。必須先行は調査前に仮定せず、実装調査で必要な依存を明確化する。

### 現在の実装状況

部分対応（PR #383）では、設定の API 形式確認と準備のモデル案内で、世界ゼロ、場なし、観察先未選択、一覧の未取得・再取得失敗を区別した。恒久対応では、API 形式確認とモデル応答確認を世界・観察先から独立させ、世界や観察先を作成・選択せずに、既存の承認・認証・停止条件のまま実行できるようにした。接続確認の実行行と確認記録は `ConnectionTest` に限って `world_id` NULL を許す移行（`resources_0082.sql`）で保存し、確認候補のバインディングから世界を除いた。世界に所属しない接続確認の利用量は、利用量の検索・CSV・未確定・精算待ちの明細で「世界に所属しない確認（接続確認）」として参照できる。 [恒久対応の検証](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) · [部分対応の検証](../verification/issue-376/RUN_RESULTS.md)

### 実装・検証の根拠

利用者の再現報告と #376 本文を、公開 main と UI 単体・Edge/Fake IPC・Native 合成 SQLite で照合した。部分対応の変更入口は [設定](../../ui/src/ResourceConnections.tsx) と [準備](../../ui/src/ResourcePreparation.tsx)、恒久対応は [形式確認](../../crates/mederium-desktop/src/resource_probe/format_check.rs)、[応答確認](../../crates/mederium-desktop/src/resource_probe.rs)、[移行](../../crates/mederium-desktop/schema/resources_0082.sql)、[利用量履歴](../../crates/mederium-desktop/src/resource_ledger/usage_history.rs)、[復旧明細](../../crates/mederium-desktop/src/resource_player/administration.rs)、[利用量画面](../../ui/src/ResourceUsageHistory.tsx)、[復旧画面](../../ui/src/ResourceRecovery.tsx)。確認実行の既存契約は [#210 の検証記録](../verification/model-format-check/RUN_RESULTS.md)、既存の Native/合成 SQLite 追加証跡は [#340 の検証記録](../verification/issue-340/RUN_RESULTS.md) を参照。実測と既存失敗は [#376 の世界非依存対応の検証記録](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) に記録した。部分対応は #379 の専用ブランチで準備・設定・観察タブの案内を合同回帰している。 [#379 の検証記録](../verification/issue-379/RUN_RESULTS.md)

### 残作業・未検証事項

恒久対応は PR #396 で main に統合し（`fb182ea`）、マージ後回帰と独立レビュー（GO-with-notes、必須指摘0）を実施した。実 WebView2、実利用者 DB、実 LLM、配布環境での確認と CI（無効化中）は未確認。独立レビューの指摘（台帳の旧記述、未使用の案内定数、世界非所属の接続確認UI経路の追加回帰）は本項目の残対応で整理した。R46 が定める住人評価の所属条件は後続の仕様判断を要する。世界非所属の利用量は ConnectionTest、入力計数、モデル一覧取得の `world_id` NULL 記録を対象とし、世界別の集計・履歴・精算とは分ける。

### 更新履歴

- 2027-01-02: 利用者採用指示により #376 と IMP-121 を採用／未着手で登録。優先度P1案。
- 2027-01-02: 後続の部分対応指示により、案内改善を専用ブランチで実装し、世界依存の横断調査と合成検証を記録。採用は維持し、対応状況を一部実装済みに更新。 [検証記録](../verification/issue-376/RUN_RESULTS.md)
- 2027-01-02: 利用者追加報告により、世界登録済み・観察対象未選択でもAPI形式確認が無効になる再現条件、静的確認の判定条件、回帰項目を #376 と本項目に追記。#378・#379と関連付け、採用／未着手・P1案を維持。
- 2027-01-02: 部分対応の PR #383 が公開 main に入ったことを確認し、#379 と案内を合同回帰した。世界なしの確認実行・会計・復旧は残件で、採用／一部実装済みを維持。
- 2027-01-02: 恒久対応の専用ブランチで、API 形式確認・モデル応答確認を世界・観察先から独立させ、接続確認の実行行・確認記録を世界非所属で保存し、世界に所属しない利用量・復旧対象を参照できるようにした。対応状況を実装済みへ更新。実機・CI・独立レビュー・main 統合は未確認。 [検証記録](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)
- 2027-01-02: 恒久対応を PR #396 として main に統合し、マージ後回帰と独立レビュー（GO-with-notes、必須指摘0）を記録。残項目の整理として世界選択肢の期待値修正、世界非所属の未確定明細の F2 経路追加、世界スコープの NULL 世界ID拒否の Native 試験、レビュー指摘の台帳・重複定数・未使用案内の整理を実施。実機・CI は未確認。 [検証記録](../verification/issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)

<a id="imp-122"></a>

## IMP-122 ワールドセット取り込み画面の用語統一と取り込み結果の表示・操作整理

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示（画面全体の用語統一指定）
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: V1 改善 #377
- 関連要求: R48（関連）
- 関連受け入れ条件: AC146〜148（関連）、#377の受け入れ条件
- 関連する改善項目: IMP-109・IMP-110・IMP-112・IMP-115・IMP-118
- 関連ADR: なし
- 関連Issue: [#377](https://github.com/mikoto2000/Mederium/issues/377)（関連 #351・#352・#354・#357・#373）
- 関連PR: なし

### 背景・問題

サンプルワールドの同一選択が取り込み済みの場合に「追加コピーを確認」と「受入結果を表示」の違いが分からないとの利用者指摘。前回の受入票を表示するだけの操作と新規コピー生成のための確認操作は異なるが、「受入」「追加コピー」「ID」等の実装側の用語では利用者が結果を予測しにくい。

利用者からさらに、取り込み確定後の結果画面で場だけがボタンになっており、押下時に観察対象が切り替わることが分かりにくいとの指摘。

### 改善案

ワールドセット取り込み全体の利用者向け用語を「取り込み」に統一する。「選択内容の確認」は「取り込み内容の確認」、「同じ選択の取り込み済みの結果を表示します。」は「この内容は以前に取り込み済みです。」、「追加コピーを確認」は「もう一組取り込む」、「受入結果を表示」は「前回の取り込み結果を見る」、「追加コピーを確定」は「取り込みを確定」、「受入結果」は「取り込み結果」を基本案とする。前回結果を参照するだけでは新規データを作成しないことと、もう一組取り込む場合は別のコピーを追加することを明示する。後者は確認へ進む操作であり、既存契約どおり別の明示確定なしに追加しない。成功通知も新規取り込みと結果参照を区別する。

サンプル／ZIP、設定・初期設定等の全入口で、選択・確認・既存結果・別コピー確定・結果・通知・エラー・取消・削除済み表示・アクセシブル名を棚卸しする。世界のみ、住人のみ、記憶付き等、実際の選択対象と結果に即した自然な文言にする。書き出し側の共用画面・文言・操作は誤って変更しない。内部の受入票・ID・重複照合・型・永続化形式・所属や記憶の契約は維持する。

取り込み結果画面は内容確認に専念させ、場を開くボタンを廃止して非操作のテキスト表示とする。世界・場・住人を種類別にまとめ、それぞれの件数を示す。新規取り込みと前回結果参照・削除済みを区別し、不要な一覧番号・親世界表記は整理するが、同名対象や場の所属世界の識別に必要な情報および内部のID・一覧番号・受入票対応は維持する。取り込み確定・結果参照・画面終了で観察対象を変更せず、未選択状態も保持する。観察開始・招待・推論送信も行わない。住人の未所属・未配置・未参加を必要に応じて案内し、通常の箱庭ツリー・住人管理に委ねる。初期設定では結果表示を閉じた後に準備へ戻るか通常の箱庭ツリーで対象を選択できる導線を確保し、ボタン廃止による行き止まりや暗黙の対象選択を防ぐ。

### 採否・判断根拠

利用者がAI改善案を採用し、取り込み画面全体での用語統一を指定したため採用。2027-01-02の追加合意により、結果画面の表示・操作の整理と観察対象維持を採用範囲に追加する。既存の取り込み契約を維持して誤操作を防ぐUX改善としてP2をAI提案とする。既存の取り込み・未所属・通知の契約に整合させる。

### 現在の実装状況

専用ブランチの `WorldSetFiles` と `SettingsFileTransfer` に取り込み用語と読み取り専用の結果一覧を実装した。前回結果の参照ともう一組の明示確定を分け、新規と前回参照の通知を切り替える。件数、削除済み、同名、場の所属世界は受入票に基づく。結果を閉じると、設定からは設定へ、初期設定からは準備へ戻る。観察先の選択は通常の箱庭管理から行う。

### 実装・検証の根拠

利用者スクリーンショット・採用指示と [#377](https://github.com/mikoto2000/Mederium/issues/377) を実装範囲の根拠とする。#372・#373 統合後の基点との合同 Playwright は基点124件、候補129件がすべて成功。取り込みの対象6件、標準 UI 20場面、UI 単体82件も成功した。受け入れ条件別の根拠、残作業、文言一覧と安全性レビューは [#377 検証記録](../verification/issue-377/RUN_RESULTS.md) に記録した。

### 残作業・未検証事項

修正の独立再レビュー・PR・CI・main 統合・マージ後回帰と、#378・#379 の合同回帰が残る。Native の再実行、Windows の実ファイルダイアログ、読み上げ実機、他 OS は今回未検証。

### 更新履歴

- 2027-01-02: 利用者採用指示により #377 と IMP-122 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者合意により、場を開くボタンの廃止・種類別一覧と件数・観察対象の維持・初期設定導線の回帰を追加し、タイトルを更新。採用／未着手・P2案を維持。
- 2027-01-02: 専用ブランチに実装し、合成 UI で基点比較を行った。採用・P2案は維持し、対応状況を検証中、対応フェーズを V1 改善 #377 に更新した。 [検証記録](../verification/issue-377/RUN_RESULTS.md)
- 2027-01-02: 独立レビューで見つかった現存名と削除済み表示の衝突を修正した。世界・場・住人の表示とアクセシビリティツリーを合成試験で検証し、#376 統合後の公開 `main` に載せ直した。 [指摘対応](../verification/issue-377/RUN_RESULTS.md#独立レビューの指摘対応)
- 2027-01-02: #372・#373 を含む公開 `main` に載せ直し、完了通知を取り込み結果のダイアログ内に表示した。関連129件の合同回帰を実施し、対応状況は検証中を維持。 [合同回帰](../verification/issue-377/RUN_RESULTS.md#372373-統合後の合同回帰)

<a id="imp-123"></a>

## IMP-123 初期設定ウィザードへの再進入・途中再開導線を常設する

- 分類: BUG/UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: P4後改善 #378
- 関連要求: R08/R16/R46（関連）
- 関連受け入れ条件: AC46（関連）、#378の受け入れ条件
- 関連する改善項目: IMP-017・IMP-112・IMP-117・IMP-120・IMP-121・IMP-122・IMP-127
- 関連ADR: なし
- 関連Issue: [#378](https://github.com/mikoto2000/Mederium/issues/378)（関連 #163・#354・#372・#375・#376・#377）
- 関連PR: なし

### 背景・問題

API形式確認に世界作成が必要だったため世界を先に登録したところ、箱庭画面に「観察をはじめる準備」が表示されず、ウィザードに戻れなくなったとの利用者指摘。世界の作成や観察対象の有無、途中で設定順序を変えることが準備画面への再進入を妨げている。

### 改善案

ウィザードを初回限定ではなく、いつでも利用できる準備状況確認・設定支援画面として扱う。箱庭タブの「観察をはじめる準備」を世界登録・観察対象の選択・準備完了状態にかかわらず常設する。観察画面等の既存入口も整合させる。ウィザードから別の設定・登録画面へ進んだ場合は「準備に戻る」導線を維持し、世界作成／取り込みの結果確認後も復帰可能にする。通常入口からの操作では不要な強制遷移を行わない。

途中離脱・再進入・再起動後は最新の保存済み状態から完了／未完了と次の操作を再判定し、特定の登録順序を強制しない。準備完了後でも状況確認・必要な変更が可能。未保存入力の永続化は必須とせず、暗黙の保存・再送を行わない。正当な対象依存を持つ操作は不足条件と通常の選択導線を示す。入口や復帰操作により観察対象変更、世界自動作成、観察開始・停止・再開、評価・外部送信等を暗黙的に発生させず、既存の安全条件を維持する。

追加合意（2027-01-02）：#382の観察開始時自動評価に合わせて個別の初回評価をウィザードの必須操作にしない。評価不足のみで明示開始を妨げる循環を解消し、モデル・接続等の設定不足と失敗・復旧導線は維持する。ウィザードへの再進入のみで評価を送信しない。

### 採否・判断根拠

利用者がAI改善提案を採用したため登録。設定の途中再開を妨げる問題としてP1をAI提案とする。#376の世界非依存の確認処理と#377の取り込み結果画面とは責務を分け、再進入導線は独立着手可能とする。関連変更との合同回帰を行うが必須先行は設定しない。

### 現在の実装状況

PR #398 で準備の入口を常設し、準備経由の設定・取り込みからの復帰と保存済み状態の再取得を実装した（公開 main `f84abe5`）。先行の接続先編集・通知・観察先表示・取り込み結果・所属配置・個別評価と合同回帰済み。PR #396（#376 世界非依存のモデル確認）と PR #401（#371 住人カード）の統合後、#376 の確認実行と #378 の AC3（世界未登録でモデル情報確認 → 世界を先に作成 → 準備に戻ってモデル設定を継続）を Fake IPC の回帰試験で合同確認した。

### 実装・検証の根拠

利用者の再現報告・採用指示、独立候補 a1e1d87、[公開基点との合同検証と条件別記録](../verification/issue-378/RUN_RESULTS.md)、[PR #398](https://github.com/mikoto2000/Mederium/pull/398) の統合候補 `3699407`、[PR #396](https://github.com/mikoto2000/Mederium/pull/396)（#376）統合後の AC3 合同回帰。

### 残作業・未検証事項

#382 の明示開始時自動評価との合同（AC5 の評価・送信境界）は #382 の実装後。実機再起動・WebView2・支援技術、製品起動、実 DB・実 LLM、CI（無効化中）は未確認。#376・#380 は統合済み。#381 の既定モデル継承は公開 main の画面契約を使い、その実行時の検証は #381 の記録で扱う。

### 更新履歴

- 2027-01-02: 利用者採用指示により #378 と IMP-123 を採用／未着手で登録。優先度P1案。
- 2027-01-02: #382の観察開始時自動評価方針と整合させ、関連する表示・準備・回帰条件を追記。既存の採否・対応状況・優先度を維持。
- 2027-01-02: 独立候補を公開 main 2d5ea07 に載せ替え、先行 UI との合同候補を作成。採用・P1案を維持し、対応状況を一部実装済み、対応フェーズを P4後改善 #378 に更新。
- 2027-01-02: PR #394 を含む公開 main 5152beb に #378 の画面差分を載せ替えた。住人の個別指定と既定モデル継承は公開 main の表示に従う。採否・対応状況・優先度を維持。
- 2027-01-02: PR #398 で公開 main f84abe5 に統合。#375・#391 の後の #371・#376・#407 統合済み main で、#376 の世界非依存の確認実行と AC3 合同回帰を追加確認。採否・対応状況（一部実装済み）を維持し、未確認は #382 合同と実機など。 [追補](../verification/issue-378/RUN_RESULTS.md)


<a id="imp-124"></a>

## IMP-124 共通ヘッダーの簡素化と各画面の表示対象・観察対象の分離

- 分類: UX/仕様変更
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 検証中
- 対応フェーズ: 共通ナビ・閲覧対象 #379
- 関連要求: R01/R16/R34/R46（関連）
- 関連受け入れ条件: AC75/AC101〜104/AC137〜138（関連）、#379の受け入れ条件
- 関連する改善項目: IMP-084・IMP-104・IMP-106・IMP-110・IMP-112・IMP-121・IMP-122・IMP-123
- 関連ADR: なし
- 関連Issue: [#379](https://github.com/mikoto2000/Mederium/issues/379)（関連 #162・#318・#340・#352・#354・#376・#377・#378）
- 関連PR: なし

### 背景・問題

住人・利用量・設定画面の共通ヘッダーに世界・場選択のドロップダウンが残っているとの利用者指摘。現行の選択は画面の絞り込みではなく観察対象そのものを切り替える。観察・箱庭ツリー導入と管理対象分離後は、別世界の住人・利用量の確認や共通設定のために観察対象変更を求める必要がない。世界未選択時の観察先選択案内も無関係な管理画面に表示される。

追加報告（2027-01-02）：観察対象を選択すると、アプリ名・キャッチコピー・バージョンを表示する大きなヘッダーが消えて画面内容の位置が変わる。ResourceApp.tsx L856–862は `!snapshot?.catalog.world` のときのみこのheaderを描画する。実装上の条件は確認済みだが当初の設計意図は未確認。

### 改善案

大きなアプリ名ヘッダーを通常ウィンドウの全画面、初期設定・読み込み中も含めて常時廃止し、空白も残さない。アプリ名・キャッチコピーはネイティブウィンドウのタイトルバー、バージョンは設定のアプリ情報に集約し、正しい表示を確認・維持する。上部の共通タブナビゲーションを維持し、観察対象の有無・初期設定状況・タブ選択で位置や高さを変えない。狭幅で必要な折り返しとコンパクト観察の専用レイアウトは維持する。IMP-084（#162）のナビゲーション高さ統一と整合させる。

共通ヘッダーの世界・場ドロップダウンを廃止し、ヘッダーは画面切替を主目的とする。観察対象の切替は観察ツリーと箱庭の明示的な観察対象選択操作に集約し、箱庭ツリーの管理対象選択は観察対象から独立させる。観察画面の必要な現在地表示を維持し、管理画面の不要な観察対象由来ラベル・空欄も整理する。

住人は通常入口で世界未所属を含む全住人を表示し、所属世界・場の絞り込みを画面内で行う。利用量は画面内の検索・集計・明細対象選択を用い、箱庭からの住人／利用量対象指定、削除済み世界や接続確認等の既存記録へのアクセスを維持する。観察仲間の情報取得対象は画面内で指定する。設定は共通設定を原則とし、対象固有操作はその場で対象を明示する。復旧・応答確認・入出力等の残存する観察対象依存を棚卸しし、不要な依存を除去するか独立した対象指定を用意する。IMP-121の実行・会計の世界依存解消との責務重複を避ける。

観察対象未選択の案内は観察・準備等の関連文脈に限定する。閲覧や設定対象の選択で観察対象変更、観察開始・停止、推論送信を暗黙的に発生させない。既存の対象照合・停止・承認・排他・復旧・会計・情報境界を維持する。ナビゲーション全体の刷新や利用量の新機能追加は対象外。

### 採否・判断根拠

利用者がAI改善案を採用したため登録。2027-01-02の追加合意により、大きなアプリ名ヘッダーの常時廃止と共通ナビゲーションの安定化を採用範囲に追加。管理対象・観察対象の分離の後続UX改善としてP2をAI提案とする。IMP-112（#354）の契約を前提に統合状況を確認するが、未確認の必須依存は設定しない。関連変更と合同回帰を行う。

### 現在の実装状況

専用ローカルブランチで共通ナビの大見出し・世界／場セレクト・空欄を撤去した。観察画面で世界・場を表示し、コンパクト表示も観察画面内から操作する。観察対象未選択の案内は箱庭・準備と無効な観察タブの説明に残した。#376 を含む公開 main 7700819 を基点に、登録状況と一覧取得状態による案内の違いを合同回帰した。全住人の所属・配置の絞り込みと、利用量の検索・明細で使う独立した対象選択を追加した。独立レビューの指摘を受け、通常スクロールバーの幅を確保し、共通ナビから全住人へ戻る入口を修正した。現行基点は #382 の限定対応を含む公開 main d8500e1。取り込み結果と通知、通信・認証の3入口、住人・利用量への移動、観察対象の分離に加え、評価状況・明細未確認・個別確認からの戻りを合同回帰した。公開 main には #379 の候補を統合していない。

### 実装・検証の根拠

利用者採用指示、[#379](https://github.com/mikoto2000/Mederium/issues/379)、独立設計、[公開 main と候補の差分、Fake IPC、受け入れ条件・安全性の検証](../verification/issue-379/RUN_RESULTS.md)。

### 残作業・未検証事項

Windows の実タイトルバー、WebView2 と読み上げ、Native 保存・再起動、#379 が公開 main に入った後の回帰を確認する。#376 の世界を持たない形式／応答確認・候補適用・利用量／復旧は #376 で追跡する。#371・#375・#378・#380 との合同回帰、PR・レビュー・CI・統合は後工程。

### 更新履歴

- 2027-01-02: 利用者採用指示により #379 と IMP-124 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者合意により、アプリ名ヘッダーの常時廃止と共通ナビゲーションの安定化、表示条件の根拠、回帰項目を #379 と本項目に追加し、タイトルを変更。採用／未着手・P2案を維持。
- 2027-01-02: 専用ブランチで共通ナビと画面内の対象選択を実装し、Fake IPC で検証した。採用を維持し、対応を検証中に更新。
- 2027-01-02: #376 の部分対応が入った公開 main 7700819 に専用ブランチを載せ替え、案内と操作条件を合同回帰した。採用／検証中を維持。
- 2027-01-02: 独立レビューの AC2・AC5 を再現して修正し、#381 の部分対応との合同回帰を追加した。採用／検証中を維持。 [回帰記録](../verification/issue-379/RUN_RESULTS.md#独立レビュー-ac2ac5-と-381-の合同回帰)
- 2027-01-02: 公開 main 10b9c55 に載せ替えて #372・#373・#377・#381 と合同回帰した。採用／検証中を維持。 [検証記録](../verification/issue-379/RUN_RESULTS.md)
- 2027-01-02: #374 の限定対応を含む公開 main c260081 に載せ替え、通信・認証の表示、明示承認、通知を含めて合同回帰した。採用／検証中を維持。 [検証記録](../verification/issue-379/RUN_RESULTS.md)
- 2027-01-02: 前候補の独立限定GO後、#382 の限定対応を含む公開 main d8500e1 に載せ替え、評価状況、明細未確認、個別確認からの戻りを合同回帰した。採用／検証中を維持。 [検証記録](../verification/issue-379/RUN_RESULTS.md)

<a id="imp-125"></a>

## IMP-125 世界・場ツリーの共通化と住人の所属・配置・参加操作の統合

- 分類: UX/仕様変更
- 発生元: 2027-01-02利用者体験評価・AI改善提案への利用者採用指示（箱庭ツリーも共通化する指定を含む）
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: #380 一括変更・参加統合（PR）
- 関連要求: R16/R41/R46（関連）
- 関連受け入れ条件: AC137〜140（関連）、#380の受け入れ条件
- 関連する改善項目: IMP-104・IMP-110・IMP-111・IMP-112・IMP-113・IMP-124・IMP-127
- 関連ADR: なし
- 関連Issue: [#380](https://github.com/mikoto2000/Mederium/issues/380)（関連 #318・#352・#353・#354・#355・#379）
- 関連PR: なし

### 背景・問題

住人の所属・配置の変更はドロップダウンから操作を選び、世界未所属・別世界から場に配置する場合は所属と配置を別々に確定する。移動先の場に誰がいるか分からない。観察のツリーは在席者を表示するが、箱庭のツリーは別実装で住人は詳細ペインで確認する。利用者は所属・配置のツリー選択と、箱庭を含めた共通化を希望。追加報告（2027-01-02）：配置済み住人にも「場に招く」が必要で、所属・配置と参加の別操作が分かりにくい。

### 改善案

観察・箱庭・所属配置の3画面で、世界→場の階層、世界別と全体の開閉、選択表示、住人アイコン・名前・省略表示を共通コンポーネント化する。観察では既存の参加中／在席者のみを表示し、箱庭・所属配置では所属・配置の正本から配置済み住人全員を準備待ち／活動可能・在席等の状態が分かる形で表示する。未取得を空と誤認させず、同名識別・狭幅・キーボード操作・色以外での状態表示を維持する。観察対象選択、箱庭の管理対象選択と既存追加操作、所属配置の候補選択は画面別の責務とする。選択・更新・再表示で手動開閉状態をリセットしない。画面間の強制同期は不要。

所属配置ダイアログで世界未所属（世界・場なし）、世界（所属のみ、場未配置）、場（親世界への所属と配置）を選び、現在値・変更後・退出影響を確認して1回で確定できるようにする。別世界の場も直接選べる。Native/domain/DBで所属・配置を単一トランザクションで変更し、UIから既存2操作を連続実行する方式を避ける。停止・排他・対象照合・revision・operation context・冪等性、親子関係と移動元／先の状態・版の検証を維持し、失敗や競合時は部分変更を残さない。住人ID・SOUL・記憶・経験・元気・利用量・観察履歴を保全する。選択だけでは保存・観察対象変更・参加状態変更・外部送信を行わない。

配置と参加の統合（2027-01-02追加採用）：利用者が管理する所属・配置状態を世界未所属／場未配置（世界所属）／場に配置済みの3種類とし、場への配置を活動への参加意思として扱う。モデル設定・必要な評価・既存の準備条件を満たした配置済み住人は追加招待なしに活動可能となる。不足時は配置を保持し、不足項目と準備への導線を示す。「場に招く」「招待待ち」および招待必須の操作・判定・案内を住人・箱庭・観察・準備ウィザード等から廃止し、退出操作は場未配置への変更に統合する。移動・配置解除・所属解除では旧場の参加資格を失い、配置先の準備条件を判定する。

内部参加状態の保持・派生方式は実装設計で決める。配置と準備完了は観察の暗黙の開始・再開、対象変更、評価・LLM送信を起動しない。通常の明示開始・再開後に既存ガードを満たす住人を安全なターン境界で参加させ、進行中の集合を変更しない。停止・排他・モデル／経路承認・隔離・評価・会計・情報境界を維持する。既存の配置済み・招待待ち／在席データを新しい状態へ整合させ、移行・再起動で自動開始・再開・送信を行わない。ワールドセット取り込みの世界未所属・場未配置の既定は維持する。

追加合意（2027-01-02）：#382の明示観察開始時自動評価を参加準備に統合する。初回評価不足だけで開始意思を受け付けない循環を解消し、準備・実行条件成立前に通常ターンを開始しない。登録・配置・設定変更だけで評価を送信しない。参加資格契約を共有し合同回帰する。

### 採否・判断根拠

利用者が共通化と一括変更を採用し、箱庭ツリーも共通コンポーネントにすることを指定した。2027-01-02の追加合意で配置と参加の独立操作を廃止し、配置後の準備完了により活動可能となる方針を採用。重複実装と操作負担を減らす改善としてP2（AI案）を維持する。#379と関連する対象選択の責務を分けて合同回帰するが、未確認の必須先行依存は設定しない。ドラッグ＆ドロップや複数住人の一括移動は対象外。

### 現在の実装状況

観察・箱庭・所属配置の共通ツリー化、画面別の開閉保持、管理対象と観察対象の分離、配置済み住人と在席者の区別、一覧取得不能の表示は PR #397 で公開 main に統合した。

続いて所属・配置の一括変更と配置と参加の統合を実装した。Native は別世界の場も親世界への所属と配置を1操作・1トランザクションで確定し、場への配置を参加意思として participation（`memberships.present`）を更新して AgentJoined を公開記録に追加する。場未配置・所属解除・移動では元の場の退出を AgentLeft として記録する。既存の配置済み・未参加データは schema 83 の移行で配置済み＝参加へ整合し、配置・住人ID・記憶・履歴を保持する。移行・配置・起動で観察の開始・再開、評価、外部送信は行わない。UI の所属・配置ダイアログは別世界の場を1回の確定で選べ、住人カード・準備画面・箱庭・転送・登録案内から「場に招く」「招待待ち」「招待必須」の操作と文言を除き、退出は場未配置への変更に統合した。`setMember` のアプリケーションサービス入口も削除した。評価不足を理由に開始意思を受け付けない循環の解消と明示開始時の自動評価は #382（IMP-127）の担当で、既存の評価不足ゲートを維持する。対象は R16/R41/R46、AC137〜140 の関連表示と操作。

### 実装・検証の根拠

[共通ツリー](../../ui/src/WorldPlaceTree.tsx)、[箱庭](../../ui/src/ResourceManagement.tsx)、[所属・配置](../../ui/src/ResidentMembership.tsx)、[Native の既存契約](../../crates/mederium-desktop/src/generation2/resident_membership.rs)、[UI仕様](../ui/UI_SPECIFICATION.md)、[AC別検証と基点比較](../verification/issue-380/RUN_RESULTS.md)。採用の根拠は利用者スクリーンショット・採用指示と [#380](https://github.com/mikoto2000/Mederium/issues/380)。

### 残作業・未検証事項

#382 の明示観察開始時の未評価分の自動準備は PR #409（`db100a8`）が別途実装した。本項目は既存の評価不足ゲートを維持した状態で PR #411 として統合し、#382 の自動評価と配置＝参加を組み合わせた合同の実行契約、#382・#378・#371 との準備・参加・表示の最終統合は未検証。進行中のターン集合を途中で書き換えないことのターン境界実機確認、移行・再起動で観察の自動開始・再開・送信を行わないことの実機確認、ワールドセット取り込みと旧版データ移行の全パターン、Windows WebView2・実 DB・実 LLM・外部送信・製品起動は未検証。 [未決事項](OPEN_ISSUES.md#380-所属配置参加の操作統合)

#426 の静的照合で、互換 HTTP 12件の対応候補に配置のない住人を旧式の `Member` で受け入れる試験準備が残っていた。過去報告との個別照合、現行 main での結果と合同実行は未確認。 [#426 の検証記録](../verification/issue-426/RUN_RESULTS.md#報告対象14件)

### 更新履歴

- 2027-01-02: 利用者採用指示により #380 と IMP-125 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者合意により、配置と参加の操作統合、招待ボタン／招待待ちの廃止、準備条件と安全な参加境界、既存データへの適用・回帰条件を #380 と本項目に追加し、タイトルを変更。採用／未着手・P2案を維持。
- 2027-01-02: #382の観察開始時自動評価方針と整合させ、関連する表示・準備・回帰条件を追記。既存の採否・対応状況・優先度を維持。
- 2027-01-02: ローカル候補に限定UIを実装し、一部実装済みへ更新。既存の確定操作を適用し、採用内容全体の残件と検証条件を記録。
- 2027-01-02: 独立レビューを受け、狭幅・200%拡大で住人一覧を表示領域内に収め、AC1〜3の記録を原 Issue 順に訂正。
- 2027-01-02: #379・#382・#374・#377 を含む公開 main `fee96ff` に候補を載せ替え、画面ごとの表示対象と既存の明示操作を合成で合同確認。採用／一部実装済みを維持。
- 2027-01-02: 別世界の場を1トランザクションで確定する一括変更、配置を参加意思とする参加状態の更新と AgentJoined／AgentLeft 記録、旧配置済み・未参加データの schema 83 移行、招待操作・文言の削除と退出の場未配置変更への統合を実装した。#382 依存の観察開始時自動評価は未実施で、採用／一部実装済みを維持。 [検証記録](../verification/issue-380/RUN_RESULTS.md#所属配置の一括変更と配置参加の統合)
- 2027-01-02: #426 で旧配置 fixture と R46・AC139 の不整合、互換 HTTP 回帰の未確認範囲を追記。採用／一部実装済みを維持。 [#426 の検証記録](../verification/issue-426/RUN_RESULTS.md)


<a id="imp-126"></a>
## IMP-126 住人のモデル未指定時にアプリの既定モデルを動的継承する

- 分類: UX/仕様変更
- 発生元: 2027-01-02利用者体験評価・AI改善提案への採用指示
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: #381 動的継承（実行時解決・影響表示）
- 関連要求: R17/R46/R48（関連）
- 関連受け入れ条件: AC40/AC137〜140/AC146〜148（関連）、#381の受け入れ条件
- 関連する改善項目: IMP-020・IMP-022・IMP-106・IMP-109・IMP-110・IMP-116・IMP-121・IMP-123・IMP-124・IMP-125
- 関連ADR: [ADR0014](../adr/0014-defaults-and-capability-evidence.md)（動的継承に関する改訂対象）
- 関連Issue: [#381](https://github.com/mikoto2000/Mederium/issues/381)（関連 #279・#340・#351・#352・#371・#376・#378・#379・#380・#382）
- 関連PR: [#384](https://github.com/mikoto2000/Mederium/pull/384)、[#394](https://github.com/mikoto2000/Mederium/pull/394)

### 背景・問題

住人のモデル選択に「あとで設定する」があり、モデル未指定の住人や取り込み後の住人に個別設定が必要。#279は既定の新規登録時初期選択に限定した実装で、起票時点のOPEN_ISSUESのQ42/Q44には動的継承の提案があった。利用者はモデル未指定の場合に既定を使用することを希望。

### 改善案

「既定のモデルを使う」（アプリ共通の動的継承）と個別指定の2種類に整理し、「あとで設定する」を廃止。新規・取り込み・既存未指定住人は既定利用とする。既存の明示割当は現在の既定と一致していても個別指定のまま維持し、移行の対象と実効値を確認可能にする。既定未設定・無効時は準備待ち、個別指定の退役・利用不能時は自動で既定へフォールバックせず修正を案内する。退役した個別指定と単なる未指定を区別できるよう設計する。既定利用／個別指定と実効接続先・モデルを各画面で明示する。

既定変更は影響住人と変更前後の実効モデル、必要な承認・確認・評価を示し明示確定する。階層継承は追加せず世界未所属にも適用する。Native/domain/DBを正本とし、準備判定・評価・判断・発話・記憶整理等の実効モデル解決を共通化する。実行境界で対象と版を固定し、変更で実行中や承認済みの対象を差し替えない。経路承認・認証・隔離・停止・排他・評価・会計・復旧・冪等性を保全し、旧履歴は当時の実効モデルに帰属させる。設定・移行・再起動だけで外部送信や観察開始・再開を行わない。ワールドセットに接続・認証情報を持ち運ばない既存契約を維持。

### 採否・判断根拠

利用者が動的継承の方針を採用したため、IMP-020/022の後続として登録。準備操作の削減と基盤契約変更を伴うため優先度P1をAI案とする。Q42/Q44・ADR0014の関連契約は実装設計で今回の採用範囲と未決詳細を分けて更新する。#279の限定実装の検証状態を根拠なく変更しない。

推奨順：#376の世界非依存の接続・モデル確認と必要な評価の契約整理→#381→#380/#378/#371の最終統合・回帰。#279/#351/#352は既存基盤（Issueクローズ済み）。#340との利用量契約の整合を確認。#379や独立したツリー・画面レイアウトの作業、調査設計は並行可能。既に進行するIssueは実効モデル契約を共有し合同回帰する。未調査の必須先行は設定しない。

### 現在の実装状況

#279 の初期選択と本人のモデルIDの保存に、設定・住人一覧・設定を見る・準備画面の表示を追加し、表示と設定の部分対応を PR #384 で公開 main 3001a53 に統合した（#384）。同じ接続先・モデルIDの別登録は登録IDで識別し、準備では世界未所属の住人のモデル確認不足と確認状況不明を表示する。本人にモデルを保存していない住人（NULL）は「既定のモデルを使う」として、判断・発話・持続力・記憶特性の評価・記憶整理・準備判定の実行境界でアプリ共通の既定モデルを解決する実装を追加した。サンプル・ファイル取り込み・移住や複製でモデルを保存しない住人も同じ規則とし、個別指定は現在の既定と同一でも個別指定のまま維持する。既定のモデル変更画面は、既定のモデルを使う住人と個別指定の住人の人数・名前、変更前後の既定、準備済み内容の再準備、承認・応答確認の必要性、評価の引き継ぎを表示する。モデル未設定・参照先なし・反映待ち・取得失敗、個別指定の利用不能・退役時の非フォールバックを区別する。動的継承は専用ブランチで実装し、本PRで main に統合する。

### 実装・検証の根拠

利用者スクリーンショット・採用指示、[#279](https://github.com/mikoto2000/Mederium/issues/279)、[既定モデルの実行記録](../verification/default-resident-model/RUN_RESULTS.md)、[OPEN_ISSUES Q42/Q44](OPEN_ISSUES.md)、[ADR0014](../adr/0014-defaults-and-capability-evidence.md)、[#381](https://github.com/mikoto2000/Mederium/issues/381)。[部分対応の表示、テスト、受け入れ条件の照合](../verification/issue-381/RUN_RESULTS.md)

### 残作業・未検証事項

既存住人の移行は NULL の意味を「既定利用」に読み替えるのみで追加のDB移行なし。合成旧DB移行、実WebView2/実DB/実LLM、#376/#382/#380/#378/#371/#379 との合同回帰は未検証。既定変更時の実行中の版固定・準備済み内容の無効化・承認済み候補の不入替は既存契約で維持し、実機確認は残る。個別指定中の登録は削除できない既存契約（ModelInUse）で退役済み個別指定への化けを防ぐ。世界非依存のモデル確認実行は #376（PR #396）で対応済み。

### 更新履歴

- 2027-01-02: 利用者採用指示により #381 と IMP-126 を採用／未着手で登録。優先度P1案。
- 2027-01-02: 後続の部分実装依頼で、新規登録フォームの初期値と住人本人への保存値の表示を専用ブランチに実装。採用／一部実装済み。動的継承と実行契約の残作業を継続追跡する。
- 2027-01-02: 独立レビューの必須指摘と推奨指摘を受け、同じ接続先・モデルIDの別登録を識別し、準備の世界未所属行にモデル確認状況を表示した。 [対応と回帰](../verification/issue-381/RUN_RESULTS.md#独立レビューへの対応)
- 2027-01-02: PR #384 の部分対応を基点とした #379 の候補で、一覧・絞り込み・設定・準備の表示と既存の保存操作を合同回帰した。動的継承と実行契約が残り、採用／一部実装済みを維持。 [合同回帰](../verification/issue-379/RUN_RESULTS.md#独立レビュー-ac2ac5-と-381-の合同回帰)
- 2027-01-02: #381 の動的継承を実装。本人にモデルを保存していない住人を実行境界でアプリ共通の既定モデルとして解決し、個別指定の維持、既定変更時の影響住人・旧新モデル・再準備の表示、実行時解決と退役済み個別指定の非フォールバックのテストを追加した。 [検証](../verification/issue-381/RUN_RESULTS.md)

<a id="imp-127"></a>

## IMP-127 観察開始時に配置済み住人の持続力・記憶特性を自動評価する

- 分類: UX/仕様変更
- 発生元: 2027-01-02利用者体験評価・AI改善提案への採用指示
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: #382 評価状況表示と開始連動の限定自動評価（専用ブランチ）
- 関連要求: R17/R46（関連）
- 関連受け入れ条件: AC40/AC137〜140（関連）、#382の受け入れ条件
- 関連する改善項目: IMP-017・IMP-085・IMP-116・IMP-118・IMP-120・IMP-121・IMP-123・IMP-125・IMP-126
- 関連ADR: なし
- 関連Issue: [#382](https://github.com/mikoto2000/Mederium/issues/382)（関連 #164・#187・#211・#371・#373・#375・#376・#378・#380・#381）
- 関連PR: [#409](https://github.com/mikoto2000/Mederium/pull/409)

### 背景・問題

住人の持続力の準備導線と記憶特性の評価ボタンが別々に存在し、両方が未評価の場合に操作が重複する。当初、利用者は共通ボタンで両方を評価する方針を採用したが、追加合意（2027-01-02）で住人ごとの操作自体を不要にし、観察開始時の自動評価へ変更。#211には登録時の選択済み評価を既存の承認・送信・精算経路で逐次実行する契約がある。

### 改善案

明示的な観察開始（評価不足等で中断した場合の明示再開を含む）を契機に、通常ターン前の自動準備フェーズで対象場の配置済み住人全員の未評価項目を順次処理する。世界未所属・場未配置・別の場は対象外。評価済みの種類をスキップし、両方未評価なら持続力→記憶特性、片方のみならその種類のみ、全評価済みなら評価送信なし。評価不足だけで開始操作を受け付けない循環を解消し、モデル・接続等の不足は案内する。登録・取り込み・配置・設定変更・再起動だけでは評価しない。通常の初回評価ボタン・登録時の評価選択・ウィザードの個別初回評価手順を廃止し、明示的な個別再評価は維持する。既存の暫定記憶容量利用条件を変更せず、任意記憶特性評価を必須化しない。

開始時に対象住人・評価種類・実効モデル／接続先・SOUL等の送信情報・最大生成回数（各住人各種類1回、N人で最大2N回）・料金発生可能性を明示し、開始意思に含めた対象範囲承認と既存の有効な送信承認を利用する。個々の住人の評価確認は不要だが未承認の送信は行わない。対象・版を固定し各送信前に承認・実効モデル・接続・停止／排他・隔離・認証・未確定利用を再照合する。評価は別実行ID・利用量・精算・検証・結果確定。前の評価が安全に確定・精算されるまで次を送信しない。必須評価失敗・Unknown・未精算・隔離・条件変更・停止・取消等では残りの送信と観察開始を中断し、完了済み結果を保全する。安全条件を満たす確定済みの任意記憶特性評価の失敗で既存の暫定容量使用が許容される場合は、状態を明示して開始へ進める。復旧条件を満たした後の明示開始／再開で未完了分のみ扱う。自動再試行・再起動後の自動再開をしない。準備後に既存開始条件を再確認し、同じ開始意思に従って一度だけ通常ターンへ移行する。情報境界を維持する。

準備中は完了数／対象数、住人別の評価種類・進捗・失敗／未実施／要復旧と不足項目を表示し、停止／取消を可能にする。#375のローディング、#373の通知と整合し、#371/#378では初回評価ボタン・手順を不要にする。

### 採否・判断根拠

利用者合意により採用。2027-01-02追加合意で住人単位のボタンから明示観察開始時の全対象住人の自動評価へ変更。既存評価処理を維持し利用者操作を減らす改善としてP2（AI案）を維持する。#211/#164/#187の統合状況を確認し、#376・#381の評価条件・実効モデル解決→#382→#380/#378/#371の評価導線・準備状態の最終統合と#375の進捗表示を推奨。#380とは参加資格の契約を先に共有する。独立したツリー・配置・レイアウト等は並行可能。#373の通知、#375のローディングと合同回帰し、未調査の必須依存は設定しない。

### 現在の実装状況

#211の登録時評価は持続力・記憶特性を個別選択し、条件を満たした評価を順次送信する契約。専用ブランチで通常の観察と準備に「この場の評価状況」を追加した。適用済みの観察先と所属・配置を照合し、参加、持続力、記憶特性、使用中の容量、復旧の状態を表示する。

#409（未マージ）で、明示的な観察開始時に適用済みの場の配置済み住人の未評価種類を「持続力→記憶特性」の順に凍結し、既存の単一評価経路で1件ずつ評価してから通常ターンへ進む限定実装を追加した。開始時の範囲同意ダイアログ（対象住人・種類・最大1回/種類・送信先・SOUL送信）、簡易進捗表示（完了/対象数・実行中・失敗・未実施・失敗時メッセージ）、停止導線を表示する。失敗時は残りを送信せず一時停止し、明示再開で未完了分のみ再開する。登録・取り込み・配置・設定変更・再起動では評価しない。既存の個別再評価・暫定容量・会計・実行ID契約は維持する。初回評価ボタン廃止と準備ウィザード統合は未実施。

### 実装・検証の根拠

利用者スクリーンショット・採用指示、[#211](https://github.com/mikoto2000/Mederium/issues/211)、[#164](https://github.com/mikoto2000/Mederium/issues/164)、[#187](https://github.com/mikoto2000/Mederium/issues/187)、[#382](https://github.com/mikoto2000/Mederium/issues/382)。通常画面の合成検証、基点、要件・受け入れ条件の実施範囲と残件は[検証記録](../verification/issue-382/RUN_RESULTS.md)に記録した。

### 残作業・未検証事項

開始連動の限定実装（#409）は、既存の単一評価経路をそのまま利用し、範囲同意ダイアログと簡易進捗を表示する。以下は残る。HTTP 経路承認を開始ダイアログから実行していないため、未承認時は評価が既存の拒否で止まり、開始を中断する。対象住人の変更・場からの退出・設定変更時の専用 UI 表示、Unknown・未精算・隔離・復旧の各状態の開始時継続判断、許可される暫定容量の確定済み失敗のみで開始を進める条件分岐。初回評価ボタン・登録時の評価選択・準備ウィザードの個別手順の廃止（#371/#378 統合）。既定モデルの実効値の開始時承認への反映、#375 の準備中表示との統合、#373 の通知連携、実 WebView2・実 DB・実 LLM、独立レビュー、CI、main 統合と統合後回帰。

### 更新履歴

- 2027-01-02: 利用者採用指示により #382 と IMP-127 を採用／未着手で登録。優先度P2案。
- 2027-01-02: 利用者追加合意により、観察開始時の配置済み住人の自動評価へ変更し、タイトル・実行範囲・承認・進捗・失敗時制御を更新。採用／未着手・P2案を維持。
- 2027-01-02: 限定実装依頼により、観察・準備の評価状況表示を専用ブランチに追加。採用／一部実装済み。開始連動の自動評価と実行契約は残件。 [検証記録](../verification/issue-382/RUN_RESULTS.md)
- 2027-01-02: 独立レビューを受け、評価の復旧に必要な明細が取得範囲外の場合の案内と、利用量の明細を確認して元の画面に戻る導線を修正。採用／一部実装済みを維持。 [再検証](../verification/issue-382/RUN_RESULTS.md#独立レビューの必須修正)
- 2027-01-02: #377 統合後の公開 main を基点とする専用候補で、#372・#373・#377・#381 と合成 UI を合同回帰。持続力評価の停止受付を操作元に表示する。採用／一部実装済みを維持。 [合同回帰](../verification/issue-382/RUN_RESULTS.md#joint-regression)
- 2027-01-02: #374 統合後の公開 main に専用候補を載せ、評価・復旧の案内と通信・認証表示、既存の明示承認を合同回帰。採用／一部実装済みを維持。 [合同回帰](../verification/issue-382/RUN_RESULTS.md#joint-374-regression)
- 2027-01-02: PR #409（未マージ）で観察開始に連動する限定自動評価（凍結・順次実行・範囲同意ダイアログ・簡易進捗・停止・失敗時の明示再開）を追加。採用／一部実装済みを維持。 [検証記録](../verification/issue-382/RUN_RESULTS.md#start-linked-auto-evaluation)

<a id="imp-128"></a>

## IMP-128 観察仲間のチャット・観察日誌・送信確認画面を簡素化する

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への採用指示
- 登録日: 2027-01-02
- 優先度: P2（案）
- 採否: 採用
- 対応状況: 未着手
- 対応フェーズ: 未定
- 関連要求: R16/R49（関連）
- 関連受け入れ条件: AC149〜157（関連）、#387の受け入れ条件
- 関連する改善項目: IMP-097・IMP-106・IMP-118・IMP-124・IMP-129
- 関連ADR: なし
- 関連Issue: [#387](https://github.com/mikoto2000/Mederium/issues/387)（関連 #227・#315・#340・#373・#379・#388）
- 関連PR: なし

### 背景・問題

「経過を報告してもらう」の送信確認に接続先・モデル・回数・トークン上限・送信資料・予算・公開記録件数などが並び、通常の日誌画面にも連続確認位置・未確認区間候補・欠測等が表示される。#315の交流・日誌中心の体験設計とPR #343の事前承認省略実装後も技術情報が多いという利用者指摘。今回の実行環境における事前承認の有効性は未確認。

### 改善案

通常チャットは履歴・入力・送信、観察日誌は未報告の有無・報告依頼・進捗・結果・保存済み日誌を主とする。世界・場選択、未確認マーク、設定への導線は維持。連続確認位置・未確認区間候補等は通常画面から外して必要時の詳細や日誌の出典・範囲へ移動する。欠測・容量による未報告・失敗等、結果の解釈や次の操作に関わる情報は簡潔に明示し、正常確定時だけ確認済み位置を進める契約を維持する。

有効な事前承認時の1操作送信を維持し、未承認・失効・範囲外の場合のみ理由と必要な承認を簡潔に提示する。送信先・実効モデル・対象・送信資料の種類・料金可能性等の承認判断に必要な情報は維持し、URL・回数・上限・対象記録詳細は必要時に展開できるようにする。承認の取得中・取得失敗と未承認を区別し、安全側で再取得・復旧を案内する。設定の承認管理と利用量画面を活用し、#340の進捗に合わせ旧専用予算の文言を整理する。実際の制約・承認・対象／版照合・停止／排他・Unknown／精算・重複防止・情報境界・既存履歴は維持し、閲覧等のみで送信しない。

### 採否・判断根拠

利用者が#315の後続の簡素化を採用。P2をAI案とする。#373の通知ルール、#340の予算廃止、#379の対象選択と整合する。機能不具合#388の原因修正を先行推奨し、独立した画面棚卸し・表示設計は並行可能。技術的な必須依存は未確認のため設定しない。

### 現在の実装状況

ObservationCompanionは有効な承認でsend、それ以外でreview表示に分岐する。送信確認は技術情報・旧予算説明を表示し、CompanionDiaryPreviewは承認済みでも連続確認位置・候補・欠測等を表示する。CompanionSettingsは事前承認管理と旧予算文言を持つ。今回の簡素化は未着手。

### 実装・検証の根拠

利用者スクリーンショット・採用指示、[#315](https://github.com/mikoto2000/Mederium/issues/315)、[PR #343](https://github.com/mikoto2000/Mederium/pull/343)、[事前承認の実行記録](../verification/issue-315/APPROVAL.md)、[ObservationCompanion.tsx](../../ui/src/ObservationCompanion.tsx)、[CompanionDiaryPreview.tsx](../../ui/src/CompanionDiaryPreview.tsx)、[CompanionSettings.tsx](../../ui/src/CompanionSettings.tsx)、[#387](https://github.com/mikoto2000/Mederium/issues/387)。静的確認・起票のみ。

### 残作業・未検証事項

画面・状態全体の棚卸し、通常画面の簡素化と詳細、承認済み／未承認／失効／取得失敗・競合、未報告／欠測／容量制約、生成・失敗・停止・取消・復旧、既存履歴・日誌の不変性と確認済み位置、実行・会計・情報境界、複数世界／場・狭幅・拡大・キーボードをFake IPC/Playwrightおよび必要なNative回帰で確認。#340/#373/#379/#388と合同回帰、関連仕様・受入条件を更新する。

### 更新履歴

- 2027-01-02: 利用者採用指示により #387 と IMP-128 を採用／未着手で登録。優先度P2案。同日の不具合報告#388を先行推奨。

<a id="imp-129"></a>

## IMP-129 観察仲間のチャット・経過報告が失敗する原因を特定し修正する

- 分類: BUG/UX
- 発生元: 2027-01-02利用者不具合報告・修正依頼
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 一部実装済み
- 対応フェーズ: 未定
- 関連要求: R49（関連）
- 関連受け入れ条件: AC149〜157（関連）、#388の受け入れ条件
- 関連する改善項目: IMP-097・IMP-106・IMP-118・IMP-121・IMP-128
- 関連ADR: なし
- 関連Issue: [#388](https://github.com/mikoto2000/Mederium/issues/388)（関連 #305・#315・#340・#373・#376・#387）
- 関連PR: なし

### 背景・問題

利用者報告：観察仲間「監視文鳥」、対象「灯籠坂の見回り／灯籠小屋」で経過報告とチャット「さいきんどう？」の双方が「処理を進められませんでした。処理の状況と確認内容を見直してください。」となる。日誌画面は未確認180ターン・候補49・欠測0・候補外131・連続確認済みなし、保存済み日誌なし。チャット画面は未確認183・チャット履歴なし・下書きあり。送信有無・承認・会計・実行版・観察との競合は未確認。

### 改善案

体験評価版とmain・既存仕様、利用可能な診断記録（読み取り専用）を照合。共通入口send/review/approve、事前承認・レビュー版、対象、実行枠・観察との競合、#340の予算契約、#376の接続／モデル確認、安全条件、実送信・応答・精算・コミットまでを追い、チャット・日誌の原因と失敗段階を特定する。合成DB・Fake IPC／モックで再現して根本修正する。正当な拒否条件は維持し、根拠なしの制約緩和・暗黙リトライは行わない。#373/#387に沿って実際の失敗理由と次の操作、必要な固定診断分類を提示する。理由不明の場合は明示し、非公開本文や認証情報を診断へ追加しない。下書き・日誌・確認済み位置・未確認マーク・既存会計を保全し、送信承認・対象／版照合・停止／排他・隔離・Unknown・未精算・重複送信／計上防止を維持する。実利用者DB変更・実LLM再送は別途承認。

### 採否・判断根拠

利用者の不具合修正依頼により採用。観察仲間の主要機能が両方利用できないためP1をAI案とする。#387のUI簡素化より根本修正を先行推奨。#340/#376/#373の統合進捗と整合させ、必須依存は調査結果で判断する。

### 現在の実装状況

公開 main `4d8069f` の `companionError` は個別案内のない `Conflict` と `GateClosed` を報告と同じ文言に変換する。#388 の専用ブランチでは、両タブが使うこの既存文言に「詳しい原因は確認できませんでした。」を追記した。ローカル候補で、公開 main への統合は未実施。チャットと経過報告の実原因は双方とも未確認。 [表示調査と検証](../verification/issue-388/RUN_RESULTS.md)

### 実装・検証の根拠

[#388 の画面報告](https://github.com/mikoto2000/Mederium/issues/388)、[既存の表示コード](../../ui/src/ObservationCompanion.tsx)、[既存の個別案内変換](../../ui/src/platform/companionTauri.ts)を照合した。候補の文言と通知欄を静的に検証した。 [実行記録と受け入れ条件別の判定](../verification/issue-388/RUN_RESULTS.md)

### 残作業・未検証事項

原票が求める体験評価版と返却コードの照合、両操作の原因特定・再現・根本修正、正しい対象での成功と保存、履歴・下書き・確認済み位置・会計記録の保全と実行契約の回帰は未確認。受け入れ条件は未達のため #388 は open。通知欄を共有する #387 の差分は後続で扱う。 [受け入れ条件別の判定](../verification/issue-388/RUN_RESULTS.md#受け入れ条件)

### 更新履歴

- 2027-01-02: 利用者報告・修正依頼により #388 と IMP-129 を採用／未着手で登録。優先度P1案。
- 2027-01-02: 公開資料と画面報告を照合し、原因を特定できない場合の文言をローカル候補に追加。採用を維持し、一部実装済みに更新。根本原因の解決と受け入れは未達。 [表示調査と検証](../verification/issue-388/RUN_RESULTS.md)

<a id="imp-130"></a>

## IMP-130 観察画面の会話ログを高密度表示にし、既定にする

- 分類: UX
- 発生元: 2027-01-02利用者体験評価・AI改善提案への採用指示
- 登録日: 2027-01-02
- 優先度: P1（案）
- 採否: 採用
- 対応状況: 未着手
- 対応フェーズ: 未定
- 関連要求: R16（関連）
- 関連受け入れ条件: AC109（関連）、#389の受け入れ条件
- 関連する改善項目: IMP-033・IMP-056・IMP-086・IMP-128・IMP-129
- 関連ADR: なし
- 関連Issue: [#389](https://github.com/mikoto2000/Mederium/issues/389)（関連 #218・#280・#308・#387・#388）
- 関連PR: なし

### 背景・問題

利用者報告では通常観察画面に一画面あたり4〜5件程度の発言しか表示できず、会話の流れや直近の状況を把握しにくい。観察仲間の報告は長時間の留守中の出来事の把握に有用だが、日常の流し見は追加推論なしでできるよう改善する。IMP-056で会話ログ領域を拡大済みだが、一件あたりの情報密度の改善は別課題。

### 改善案

通常観察画面の会話ログに高密度表示と通常表示（従来のゆったりした表示）を設け、高密度を初期値・未設定時の既定とする。利用者の明示選択を設定として維持する。高密度ではターン番号・住人名・発言本文を同行基本で配置し、アイコンを小型化または省略、余白と行間を最適化する。長文は自然に折り返し、本文の省略・欠落や過度な文字縮小を避ける。発話・行動・静かな時間・テーマ等の区別を維持し、色だけに依存しない。上部住人カード等を折りたたみ可能とし、必要な状態・停止・復旧操作を保持する。既存のコンパクト観察モード（ウィンドウ小型化）とは別の設定として混同しない。

代表的な1182×832相当の画面で同じ短〜中程度の合成会話を旧表示と比較し、12〜20件程度の一覧を設計目標とする。長文・狭幅・拡大表示では可読性を優先し、件数は固定保証としない。#218の有限履歴・過去読み込み・沈黙集約・イベント順序・閲覧位置・最下端時のみの追従・最新に戻るを維持する。表示変更による外部送信・生成・追加課金・履歴や記憶の変更は行わない。観察仲間の機能変更、生成要約、履歴検索復活は対象外。

### 採否・判断根拠

利用者が高密度表示を既定とする方針を採用。観察は主機能のためP1をAI案とする。IMP-056（PR #85）の表示領域拡大、#218の履歴ページング、IMP-033（#280）の小型ウィンドウ、#308の位置安定と整合する。#387/#388の観察仲間対応とは独立に進められる。未確認の技術的必須依存は設定しない。

### 現在の実装状況

mainのResourceObserver.tsxでは発話のアイコン、ターン番号・種別、住人名、本文を別要素で描画し、上部に参加中の住人カードを表示する。高密度表示の実装・比較検証は未着手。

### 実装・検証の根拠

利用者体験評価・採用指示、[ResourceObserver.tsx](../../ui/src/ResourceObserver.tsx)、[PR #85](https://github.com/mikoto2000/Mederium/pull/85)、[#218](https://github.com/mikoto2000/Mederium/issues/218)、[#280](https://github.com/mikoto2000/Mederium/issues/280)、[#389](https://github.com/mikoto2000/Mederium/issues/389)。静的確認・起票のみ。

### 残作業・未検証事項

既定値・切替・保持、同一合成ログで旧表示との差と実測表示件数、狭幅・長文・長い住人名・複数行・拡大・色弱配慮・キーボード、全公開イベント・沈黙集約・ページ境界・有限取得、過去閲覧中の新着と切替／折りたたみ／リサイズ／世界場切替時の読み位置、最下端追従・最新に戻る、住人カードの折りたたみ、開始／停止／復旧、コンパクト観察モードとの往復、表示操作で外部送信や履歴変更がないことをUI単体／Playwright等で検証する。必要な実機比較、関連仕様・受入条件の更新を行う。

### 更新履歴

- 2027-01-02: 利用者採用指示により #389 と IMP-130 を採用／未着手で登録。優先度P1案。
