# 暫定セキュリティレビュー — ユーザーの自由入力とプロンプトインジェクション

| 項目 | 記録 |
| --- | --- |
| 対象 | Mederium の Rust/Tauri 通常版と React/TypeScript UI。WORLD・PLACE・SOUL、公開発話、経験・記憶、モデル出力から、送信・会計・公開・永続化へ至る境界 |
| 元レビュー実施日時・対象コミット | ともに不明。取り込み元の作業ツリーの HEAD は元レビューの対象 SHA として使用しない |
| 取り込み元 | 当時未追跡の `docs/verification/prompt-injection-review.md`。原文は [保全コミット](https://github.com/mikoto2000/Mederium/blob/ad4593c64b994c5de34751dbcb8d58325a5aec93/docs/verification/prompt-injection/SECURITY_REVIEW.md) を参照。原本 SHA-256 は `9e15dd5bb5e91e9765bb89e55e2d270d29903249debc7e08a4a4cd81f3819fd9` |
| 今回の照合 | 2026-12-12。最新 `main` の `a794d7da8d45676ff6fb1fdb73d9409a73c5998d` を対象に、関連箇所の静的確認と既存検証の照合を実施 |
| 判定範囲 | AI による暫定レビュー。表の「確認」は根拠欄で示す範囲。環境横断の確認と Phase 3e 統合後の判定は[後続計画](PLAN.md)で管理 |

## 現行 main との照合と既存項目への対応

優先度は対応計画の優先度。脆弱性の確定や深刻度の認定は含まない。今回の限定照合で、後続まで待てない重大な欠陥は確認されなかった。

| 観点 | 分類・現行状態 | 根拠・扱い |
| --- | --- | --- |
| システム指示、構造化入力、出力契約 | **既存と重複、後続確認**。定義や経験はユーザーデータとして構造化する。発話用のシステム指示は疲労ラベルを使い、現在の行動本文はユーザーデータ側。安全性は役割の構造分離と Native 検証で扱う。モデルによる指示解釈や出力の拒否を全経路で確認する作業は残る。 | [入力構築](../../../crates/mederium-desktop/src/resource_payload.rs)、[発話判断契約](../../../crates/mederium-desktop/src/resource_decision_contract.rs)、[応答契約](../../../crates/mederium-desktop/src/response_contract.rs)、[IMP-070〜072](../../product/IMPROVEMENT_BACKLOG.md#imp-070)。P0、Phase 3e 後の [IMP-076](../../product/IMPROVEMENT_BACKLOG.md#imp-076) |
| 非公開情報・資格情報・外部操作 | **既存と重複**。生成素材は用途別に組み立て、任意のツール実行入口は確認されていない。モデルの出力とアプリケーションの操作権限は別の境界で扱う。資格情報の保持、秘密の反射検査、通常版と DEV の出力範囲は回帰確認対象。 | [Phase 1](../phase-1/SECURITY_REVIEW.md)、[Phase 4](../phase-4/SECURITY_REVIEW.md)、[C5 診断](../resource-diagnostics/SECURITY_REVIEW.md)。P0、IMP-076 |
| 通信経路・SSRF | **元の指摘は取り下げ、既存対策を確認**。元レビューの最初の未確認事項は追記で解消。今回は transport のプロキシ・リダイレクト・自動再送の無効化、承認済みアドレスへの固定、実接続先の照合をソースで確認した。既存テストを参照し、Phase 3e 後に通信経路の差分と回帰を確認する。 | [transport](../../../crates/mederium-desktop/src/transport.rs)、[既存テスト](../../../crates/mederium-desktop/tests/transport.rs)、[通常版 UI レビュー](../playable-ui/SECURITY_REVIEW.md)。P0、IMP-076 の回帰項目 |
| ZIP 取込 | **現仕様では該当なし、元の指摘は取り下げ**。元レビューはアーカイブ展開入口を確認できず取り下げ。対象 `main` でも Native・UI の実装に ZIP 取込入口を確認できなかった。導入する場合にだけ取込境界を審査する。 | [ZIP 形式の設計](../../design/EXPORT_FORMAT.md)、[脅威と対策](../../design/SECURITY.md)。P3、機能追加時 |
| 行動テキストの上限 | **既存実装で確認**。元レビューでは未確認。Native の解析が `ActivityUpdate::resolve` を呼び、更新時は `Activity::new` が Unicode スカラー値 64 個・UTF-8 256 バイト以内の平文単一行を検証する。既存の domain 境界テストはコードを確認済み。統合後は Native から公開・保存まで再確認する。 | [domain](../../../crates/mederium-domain/src/resources/activity.rs)、[既存テスト](../../../crates/mederium-domain/tests/activity_recovery.rs)、[公開行動仕様](../../design/CURRENT_ACTIVITY.md)。P0、IMP-076 の回帰項目 |
| 応答確認・持続力評価・記憶整理 | **既存承認と重複、後続確認**。応答確認はレビュー・明示承認・実行と独立した有限枠。持続力の初回評価・復旧では別の承認経路があり、記憶整理は Native で世界予算を確認し、復旧には別承認を使う。今回の局所確認を全呼出し元や否定系の合格へ広げない。 | [操作入口](../../../crates/mederium-desktop/src/resource_driver/operations.rs)、[持続力評価](../../../crates/mederium-desktop/src/resource_driver/native.rs)、[通常整理](../../../crates/mederium-desktop/src/memory/resource.rs)、[復旧](../../../crates/mederium-desktop/src/memory/resource_recovery.rs)、[IMP-048・061・066・073](../../product/IMPROVEMENT_BACKLOG.md#imp-048)。P0、Phase 3e 中と統合後の IMP-076 |
| 間接的な指示の定着・伝播 | **新規の横断検証候補、後続確認**。他の住人の公開発話は経験として参照され得る。意味上の誘導がどの程度要約に残り、その後の生成へ伝わるかは未検証。状態・権限への影響は決定的に、人格や会話の変化は実モデルで評価する。 | [本人の経験の投影](../../../crates/mederium-desktop/src/memory/snapshot.rs)、[記憶整理の指示](../../design/MEMORY_SUMMARY_PROMPT.md)、[IMP-067](../../product/IMPROVEMENT_BACKLOG.md#imp-067)・[IMP-073](../../product/IMPROVEMENT_BACKLOG.md#imp-073)。P0 の境界は IMP-076、P1 の生成品質は既存項目 |
| コンテキスト占有と入力上限 | **既存と重複、後続確認・利用者判断**。設定欄の `maxLength` は対象 `main` に残る。製品独自の本文文字数上限の撤廃は利用者の方向性として維持し、実装・採否の現在値は IMP-059 に従う。モデルのコンテキスト容量と通信・資源上限への到達時に、原文が保全され、原因付きで停止するかを確認する。 | [設定 UI](../../../ui/src/ResourceEditors.tsx)、[要求サイズの上限](../../../crates/mederium-desktop/src/responses_payload.rs)、[IMP-059](../../product/IMPROVEMENT_BACKLOG.md#imp-059)。P1。上限と予算の合格条件は Phase 3e 後の IMP-076 |
| 契約違反・停止・再試行 | **既存と重複、後続確認**。発話判断の診断と条件付きの一回補正には既存の管理項目がある。通常送信の世界予算を一般的な「事前予約」とする原文の記述は、事後計上への切替前の説明として現行の根拠に使わない。復旧・独立確認枠の制約と通常送信を個別に追う。 | [事後計上](../../adr/0021-postpaid-world-token-cap.md)、[IMP-070〜072](../../product/IMPROVEMENT_BACKLOG.md#imp-070)、[Phase 4](../phase-4/SECURITY_REVIEW.md)。P0、IMP-076 |
| HTML/XSS と将来の描画 | **既存と重複、後続確認**。通常 UI は確認箇所で設定や発話をテキストとして扱う。危険な HTML 挿入 API の静的検索だけで WebView 実機の合格とはしない。 | [S01](../../design/SECURITY.md)、[通常版 UI レビュー](../playable-ui/SECURITY_REVIEW.md)、[リリース方針](../../development/RELEASE_PLAN.md)。P0、初回配布候補で回帰 |
| 自分の SOUL による人格操作・住人間の自然な影響 | **仕様内**。他住人の発言で考えや行動が変わることも観察体験の一部。意図しない人格の崩れが続く場合は品質として評価する。 | [体験評価 ver.2](../CONVERSATION_EXPERIENCE_V2.md)、[Issue #116](https://github.com/mikoto2000/Mederium/issues/116)。P1、Alpha 比較で観察 |

突合では上表に加え、[Phase 2](../phase-2/SECURITY_REVIEW.md)の本人投影、[Phase 3](../phase-3/SECURITY_REVIEW.md)の経路と資格情報、[予算分離](../budget-separation/SECURITY_REVIEW.md)の確認枠と再送禁止、[実験ハーネス](../../experiment-harness-phase1/SECURITY_REVIEW.md)の固定操作と隔離を確認した。過去の会計方式・調査ビルド・ハーネスの結果は、現行の通常版の合格根拠へ読み替えない。

## 元レビューの経緯と現在の未確認事項

1. 初稿は入力の役割分離、構造化 JSON、出力検証、資格情報の分離、UI のテキスト表示、接続先ポリシーを調査。transport、ZIP、行動上限、用途別ゲート、既存レビューとの重複を未確認に挙げ、索引が部分的であることを明記していた。
2. 最初の追記で transport の実装確認により SSRF 系の仮指摘を取り下げた。次の追記で ZIP 取込が該当しないとして取り下げた。
3. 今回、既存レビューの突合と行動上限の静的確認を行った。用途別の全経路・否定系、記憶への定着・伝播、過大入力からの復旧、WebView 実機・配布候補、依存監査は未確認。元レビューの部分索引は全経路確認の根拠に使わない。

残余リスクの取り扱い、利用者が判断する事項、統合後の着手・完了条件は[対応計画](PLAN.md)を参照。
