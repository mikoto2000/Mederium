# Phase 4 安全性自己レビュー（製品実装の最終自己レビュー）

対象R06/R07/R14/R15、AC06/07/09/10/34/39、C37/C38、M-13/M-14。最新の通常/DEV情報境界を優先する。初期MEMORY、STATE、default、速度変更等の未採用提案を製品化しない。

記憶source・job context・step input・候補・head本文はnative操作に必要なprivate型で、通常IPC用Serializeを持たない。正常運用向けMemoryStatusは件数/ID/状態/固定failure codeだけを返す。新しい任意SQL/HTTP/コード実行やキーgetterは作らない。

source hashは記憶coverageのためであり、資格情報や資格情報fingerprintを扱わない。既存のsha2 0.10.9（MIT OR Apache-2.0、採用済みlocked版）を通常memory保存にも必要とし、domain/engineへ依存を追加しない。bodyのbyte位置・保存量とmodel tokenを分離する。

headのCAS、step generation、選択attempt、範囲DAGの完全性、候補のhashと本人Summary executionの所有者を検査する。旧generationの遅延本文は採用せず、料金とUnknownを別管理する。再起動は未確定送信を自動再送しない。受信候補がdurableな場合だけ後処理権限を復元し、送信権限は復元しない。

後続実装でnative gate/財務/電源/ネットワークとモデル計数を結合した。機能ごとの結果はRUN_RESULTSを参照し、最終clean HEADの全CIとマージ状態はPR #12で確認する。実API/実キーに触れていない。Phase 0のprobeを製品G4合格に流用しない。

## 再レビュー結果

- 通常snapshot/IPCはallowlist。モデルへは本人のSOUL/必要背景/本人経験だけを渡し、他者秘密/管理情報を混入させない。head/body/hash/候補に通常renderer経路を追加しない。
- Summaryの選択attempt・job/step generation・owner・入力hash・output capをnative admission/claimで確認する。計数専用intentは生成へ転用せず、送信済み計数を自動新IDで再送しない。厳密Tokens/金額の認可は完全body計数・最新価格・5口座予約に限定する。
- 同じpower/network/lifecycle fenceをHTTP前からhead採用の書込み境界まで維持する。レビューhandleは5分とmonotonic/power/config/budget revisionsに束縛。承認は新しい有限枠だけで自動開始しない。旧Unknownを消さず、旧候補/旧送信の採用を新世代へ持ち込まない。
- 候補は検証前に保存し、送信権限なしの後処理leaseで再開する。未送信ID再開は予約もcount intentもない証明を要求する。旧送信の遅延本文は不採用のままusageを別精算する。
- 独立DEVは通常とのfeature併用をcompile拒否、frontend/handler/ACL/identifier/保存先/OS namespaceを分離する。DBはread-only/query_only、任意path/SQL/HTTP/コード実行/秘密getter/再送/復旧IPCなし。3 read IPCとorigin拒否を実registryで検証し、GUI閲覧前後でDB不変。
- 保存量の事前集計、有限のstage/depth/measurement、frontier/表示paging上限で資源消費を制限する。原本文を無断削除/切捨てせず、超過時は拒否する。
- 追加crate versionなし。既存sha2/unicode-segmentationの必要性・MIT OR Apache-2.0・locked版を依存方針へ記録した。

この自己レビューで把握した阻害指摘は修正した。独立した第三者レビュー/全OSS依存脆弱性監査/実LLM品質/3OSを完了したとは主張しない。実APIの次回試験は別承認と有限予算が必要。
