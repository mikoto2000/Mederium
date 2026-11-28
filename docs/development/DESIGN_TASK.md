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

実装計画案: Phase 0 技術検証（キー管理、LLM互換、利用量、権限、スリープ、配布）、1 ひな形・ドメイン・接続、2 ターン・抽選、3 予算、4 記憶、5 UI・永続化・入出力、6 統合・安全性・配布。製品での有料API利用は予算/秘密/永続化の安全基盤完成後。P0の隔離された最小probeはPHASE_0_PLANの別gateで計画し、製品基盤完成を前提にしない。各フェーズの依存関係、完了条件と worktree/PR を定義する。

設計結果をレビューできる形で報告し、実装へ進む許可を待つ。未検証事項を成功と報告しない。

## 改訂依頼の追加要求（2026-11-28）

企画v0.4/ADR0009/NFR01/NFR02を設計根拠に含める。MVPはTauri v2/Rust/React/TS/SQLite/OSキーストアの3OSデスクトップ、MIT、利用者負担BYOK、独自アカウント/運営常駐server/運営キー保管なし。将来Web/任意cloud同期は追加候補で、MVPへ実装しない。

- ドメインの全規則（状態遷移・抽選・元気・予算・記憶・情報境界・イベント）をruntime/OSから分離。UIはservice経由、Tauri APIはadapterへ集約、Reactでルール重複なし。全依存のWASM対応や汎用plugin機構は要求しない。
- 既存のdesign成果物に加え、BUDGET_ACCOUNTING/MEMORY_MANAGEMENTを詳細化し業務規則の正本とする。SQLite固有構造と論理recordを区別したportable ZIPを設計し、API/OAuth/storage秘密を除く。
- サンプル・合理的既定・通常/高度設定で開始容易性を反映。全Markdown手書き/独自ストレージは必須にしない。費用認識・明示開始を維持。
- ADR0009、[Phase 0技術検証計画](../verification/PHASE_0_PLAN.md)を作成。MVP検証V01〜09と将来検証F01〜06を分け、未実施を成功扱いしない。
- HTMLに加え同梱PNG全26枚の配置を確認する。キャッチコピーは「壁になって推しを愛でる。」へ改訂し、PNGは利用者の後続指示により修正不要。旧版参考であることを明記する。
- Web/WASM/IndexedDB/Worker/Fetch/OAuth PKCE/Drive/OneDrive/S3/R2/S3互換/WebDAV/BYOS/同期/複数端末排他・競合/PWA/複数世界の実装は対象外。
- 今回は文書整合/トレーサビリティ/リンク/図表/受け入れ基準/設計レビューで検証し、形式的TDDは不要。後続実装はテストリスト→小さいRed→Green→Refactoringと細粒度commit。
- 専用worktreeで前回設計を保全し、base最新化、意味のあるcommit、PR、対象SHAのCI/レビュー/条件確認、通常merge、merge後検査、worktree削除まで進める。権限/重大指摘が不足なら未完了報告、強制操作なし。

最終報告は実施内容、変更文書一覧、設計判断/理由、旧企画との差分、Web拡張方針、懸念、未決推奨案、Phase 0、phase計画、文書検証/設計レビュー、PR URL、CI/merge/清掃、次依頼を含める。アプリ/ひな形未着手を確認する。

## 外部レビュー修正の範囲

H-01〜H-07/M-01〜M-07の妥当性・横断修正・再レビューを[対応記録](../quality/reviews/2026-11-28-basic-design-review.md)へ記録する。今回は設計/計画だけで、P0技術probe・実API・migration・ひな形・製品Rust/Reactコード・Web等を作成/実行しない。既存構造3Crate/actor/ApplicationService/OS store/BYOKと確定シミュレーション規則を維持する。

## 第2回レビュー後のPhase 0許可

H-08/H-09/M-08〜M-10を修正後、後続依頼により隔離probe/テストを実施する。以前の「今回未実施」は過去記録。製品workspace/ひな形/本実装・有料API無許可利用は禁止。結果はdocs/verification/phase-0、コードはverification/phase-0へ分離する。
