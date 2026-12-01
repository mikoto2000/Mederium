# ADR0013: 観察情報と開発診断の分離

状態: Accepted（2026-11-29依頼の方針のみ）。Phase 3で通常観察の非投影、Phase 4で記憶運用/独立DEV最小検査を実装・Windows GUI検証。全trace基盤は未実装。R14/R15/R16、IMP-003〜007/013/014。

従来O03/O04/観察者Self可視性では記憶と判断詳細を直接読めた。内面を会話から推察する体験に改訂するため、通常observer/management IPCをallowlistにし、開始後MEMORY/内面/判断/抽選詳細を返さない。本人の発話による自然な自己開示は制限しない。通常の予算/課金不明/復旧はM07/D10で維持。

開発者専用ビルドに読み取り専用debug UI/専用IPC/権限/トレースを限定。通常版には収集/整形/コピー/出力も含めない。実行時オプション/環境変数/隠しメニューで解除しない。保存データを暗号化してOSS利用者の調査を妨げる要求ではない。

Cargo featureと独立frontend entry、JSONL、別identifier/store、容量値は[設計候補](../design/DEVELOPER_TOOLS.md)で、Acceptedに含めない。過去ADR/レビュー証拠は保持。通常情報公開を述べる旧仕様のみ本決定で置換する。

## Phase 4 で採用した最小方式

後続のPhase 4実装依頼に必要な範囲として、`memory-dev` featureと独立binary/frontend/identifier/store/ACL、読み取り専用SQLite collectorを採用した。Debug/Releaseどちらでも独立featureを要求し、通常のapp-shellとの同時選択はcompile error。実行時の解除機能は設けない。[DEVの手順](../verification/phase-4/DEVELOPER_INSPECTOR.md)と[安全性レビュー](../verification/phase-4/SECURITY_REVIEW.md)。JSONL writer/全タブ/容量値/品質defaultの提案まで採用した意味ではない。

後続の通常UI改訂: 正常時の記憶整理運用カード/内部制御の選択を通常版から外し、詳細を独立DEVへ移管する。異常時だけ費用・活動利用の有限上限を承認する。最新の明示指示により、予算派生の「元気」は通常の住人/観察で公開する例外とする。気分/意図/判断/抽選/記憶本文の非公開は維持する。[全画面レビュー](../ui/PLAYER_UI_REVIEW.md)、R21/AC45〜47、IMP-027。


IMP-041の後続採用による限定例外: [ADR0018](0018-local-performance-profile.md)の固定処理名・単調時刻・UUIDだけの性能ログは通常Debug/Releaseにも含める。DEV専用の本文・理由・内面・記憶・抽選値を環境変数で解放するものではない。従来の通常版trace除外は、当該性能計測以外で維持する。
