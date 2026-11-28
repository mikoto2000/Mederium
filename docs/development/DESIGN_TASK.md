# Codex 基本設計依頼

AGENTS.md と docs/README.md に従い全資料を確認する。**今回は基本設計のみ。本実装・Tauriひな形の生成は次の明示依頼まで行わない。**

作成する成果物:
- design/ARCHITECTURE.md: Rustドメイン、エンジン、LLM、ストレージ、資格情報、パッケージの責務と依存方向。6 Crate 案を検討し、過剰分割なら簡素化。Tauri IPC と React feature 構成。
- design/DATA_MODEL.md: SQLite schema、ID、所属、履歴参照、予算予約・状態の原子性、復旧、migration。
- design/LLM_INTEGRATION.md と PROMPT_SPECIFICATION.md: Provider Adapter、モデル能力、使用量・価格、タイムアウト、判断JSON（wantsToSpeak bool、speakingDesire 0..100、reason string）、発話・要約出力、入力範囲、失敗処理、プロンプト版管理。
- design/ERROR_HANDLING.md と EXPORT_FORMAT.md: 異常分類、課金不明、ZIP manifest・バージョン、上限、復元時会計。
- design/SECURITY.md の詳細化: 脅威モデルと検証。simulation/STATE_TRANSITIONS.md、EVENT_CATALOG.md の完全化。
- ui/UI_SPECIFICATION.md の詳細化: 画面の状態・入力検証・遷移・エラー・アクセシビリティ。
- quality/TEST_PLAN.md、REQUIREMENTS_TRACEABILITY.md: R/AC ID、テスト層、OS実機検証。
- development/IMPLEMENTATION_PLAN.md、DEPENDENCY_POLICY.md、RELEASE_PLAN.md の詳細化。OPEN_ISSUES.md に判断根拠と未決事項を残す。

技術候補: Tauri v2、React/TS/Vite、Zustand、Rust/Tokio/reqwest/Serde、SQLite/SQLx、OS keyring、Vitest/Testing Library/wiremock。Tauri Commands/Channels/Events。ドメインは外部I/Oに依存させない。プロンプトは独立Markdown案。フロントエンドは状態の正本ではない。ライブラリ版やOS互換性は未検証。Tauri実機E2Eは適切な方法を調査する。

実装計画案: Phase 0 技術検証（キー管理、LLM互換、利用量、権限、スリープ、配布）、1 ひな形・ドメイン・接続、2 ターン・抽選、3 予算、4 記憶、5 UI・永続化・入出力、6 統合・安全性・配布。予算/秘密/永続化の安全基盤は最初の実API使用前に完成させる。各フェーズの依存関係、完了条件と worktree/PR を定義する。

設計結果をレビューできる形で報告し、実装へ進む許可を待つ。未検証事項を成功と報告しない。
