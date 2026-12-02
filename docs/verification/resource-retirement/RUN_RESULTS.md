# C4b 旧内部方式の撤去と安全境界の保全

base main `b8905bb3cbc99c083605c712e459359be806038e`（C4a PR47/48のmain回帰・cleanup完了後）。専用codex/resource-retirement。R29〜32・AC77〜94の関連範囲、IMP-043/026/031。旧DB互換・移行・自動削除を追加せず、実LLM/有料APIは呼ばない。C4b/C5全体は継続中。

## 断面1: G2から旧モデル料金・HTTP構成への依存を外す

G2の能力読取りが、料金契約ストレージ内のprofile lookupを参照していた。ID/JSON revisionと保存列revisionの一致を検証する同じlookupをcatalogへ移し、G2から料金層をimportしないようにした。旧層も撤去まで同じhelperを使い、読取り処理を重複させない。G2のbinding/probeが参照していた実通信ready定数もG2 gatewayへ移した。値とPhase 3の根拠は変えず、Native gateを緩めない。

依存境界試験2件（3つの違反）のRedを確認し、移動後に成功。既存token能力2件、G2 source binding5件、Native全targets Clippyが成功した。旧層の子moduleが親から暗黙に受けていたProfileDto importは明示化し、通常libも検証した。新依存・DB変更・追加LLM要求なし。この境界試験を標準CI/hosted定義へ追加し、現時点のローカル標準は54項目。

## 撤去時に保つ対応

| 旧層の範囲 | 今回の扱い・保持する証拠 |
|---|---|
| 料金/住人固定口座/Requestsと旧UI・DTO・schema | 製品から撤去。C4a時点の735件等は旧試験込みの履歴であり、新しい試験件数を偽装しない |
| 予約・Unknown・口座別精算・承認付き新ID | C1/C2/G2の資源会計・Native固定TLSと復旧試験へ対応させて保持 |
| 時計・期間・乱数・公平な抽選 | 純粋な時計/period・G2全員判断/LCM整数抽選と差替えportを保持 |
| catalog・経験の許可リスト・Memory | 共用型/保存処理を抽出し、元記憶/headと全必要job確定の境界を保持 |
| HTTP・認証・結果 | G2が使う固定経路/DNS/TLS/中断/headers/usage/echo検査を保持し、旧実行の権限構成だけを撤去 |
| 観察・狭幅・沈黙・復旧 | 実ResourceApp/adapterへ既存回帰の必要範囲を移してから旧画面試験を撤去 |

通常の超過保護は回復/上限変更で解除しない。残るNative復旧導線と残量/超過の表示を、確定設計と照合してC4の仕上げで確認する。C5のDEV JSONL/500正常Fakeターン/性能再測定/有限Alpha計画と、人間による実品質評価は未完了。
