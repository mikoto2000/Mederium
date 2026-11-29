# Phase 4 テストリスト

base: main f3c28b3、専用branch codex/phase-4-memory。R06/R07/R14/R15、AC06/07/09/10/34/39、C37/C38、M-13/M-14を対象とする。最新UI原本を優先し、通常版の記憶本文非公開とM07/D10復旧metadataを維持する。未採用のseed/STATE/default/倍率は追加しない。

1. floor対象数: 99/100/101/104/105、1/100%、設定変更、大幅超過、token起因。上限到達後の次判断前に処理し、元経験を削除しない。
2. Unicode scalar分割と元範囲coverage。日本語・絵文字・結合文字・Markdown/code。byte保存上限とtoken計測を分離し、grapheme候補を優先、最小scalarへ縮小できる。
3. token根拠とmodel revision、固定context/出力を含む文脈検証、進捗の厳密減少、最大深さ/段階数で有限停止。
4. 本人在席/不在/自己投影・予算不足時の蓄積、圧縮済み元経験の非再注入、人格/モデル変更と再参加でも記憶保持。
5. immutable source snapshot、durable中間要約、active head/coverageのatomic CAS、途中失敗/再起動/二重応答/遅延旧attemptの排除。
6. Summaryは本人の5口座と同じprofile/価格/経路/power/network gate。結果の採否とusage精算を分離し、新ID復旧は旧Unknownを保持して別予約する。
7. 複数turn→turn→event→fragmentと既存summaryの再圧縮。本人主観、他者秘密・管理情報を入力へ混入させない。
8. 通常IPCに本文なし、専用DEV buildだけread-only観測、通常/DEV境界と同じfake入力の会話/乱数/料金/記憶一致。
9. UI設定/復旧/100turn fake scenario/再起動、記憶品質と人間の体験評価を別判定。

通常テストはFake/一時SQLite/localhostのみ。実APIは新たな明示許可・有限回数/出力/費用/期限が揃うまで実行しない。過去Phase 3の許可枠は終了済み。
