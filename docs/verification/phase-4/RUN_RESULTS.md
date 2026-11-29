# Phase 4 実行記録（作業中）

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
