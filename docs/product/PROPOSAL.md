# 企画書 v0.6（v0.4方針を継承）

## Mederium — 壁になって推しを愛でる。

マルチエージェント・テキスト箱庭シミュレーター。AI と対話することではなく、異なる人格を持つ AI たちの日常を愛でることが目的。世界・場・住人はサンプル選択や画面入力から用意でき、WORLD.md、PLACE.md、SOUL.md で自由に編集できる。全定義の手書きを必須にしない。ユーザーはテーマを投入し、各住人は自身の記憶と元気から発話を希望して、抽選で一人が話す。沈黙も正常な結果であり、ドラマを強制しない。

## 対象・価値
AI 愛好家、推し文化・箱庭ゲームの愛好家、キャラクター創作者、シナリオ執筆者、LLM 実験者。主観的記憶、情報の非対称性、予算を元気として扱う仕組みを組み合わせ、観察体験を提供する。類似製品には Agent Arena、Rin Chat、SillyTavern、AI Town、MultiAgent ChatLab がある。機能差は過去の公開情報調査に基づく仮説であり、本資料では再検証していない。

## 提供形態
初期提供は Tauri v2 / Rust / React / TypeScript のデスクトップ版。Local-first、SQLite、OS キーストア、無料 OSS、MIT を維持する。利用者自身の API キーまたはローカル LLM を利用し、推論費用は利用者負担。OpenRouter は必須でない。独自ユーザーアカウントは不要で、運営者は API キーを保管しない。Windows・macOS・Linux のビルド済み成果物を GitHub Releases で配布する。CPU・形式・署名は設計と検証で決定する。常時運営するサーバーを持たず固定費を原則ゼロとする。

## MVP
単一 WORLD・単一 PLACE、複数 AGENT。純粋ターン制（既定180秒）、世界内時計なし、発話最大一人、沈黙継続、テーマから脱線可。3種類の活動予算、個別記憶（既定100ターン、20%圧縮）、会話履歴の保存、観察 UI、ローカル保存・復旧・入出力を実現する。詳細は各正本を参照。

## 将来
以下は将来候補であり、実現・提供時期・互換性を保証しない。

- Tauri 版を廃止せず、静的ホスティングで配信するブラウザ完結型 Web 版を追加する可能性。React UI、Rust/WASM ドメイン、Web Worker、IndexedDB、Fetch API、ブラウザ資格情報管理、ZIP 入出力を候補にする。OpenRouter OAuth PKCE は利用開始簡略化の候補で、ユーザー所有 API キーによる接続も検討する。
- ローカル保存を標準とした任意クラウド同期。WORLD/PLACE/AGENT、記憶、公開履歴、利用実績、確定した進行状態の共有を検討する。Google Drive、OneDrive、Amazon S3、Cloudflare R2、その他 S3 互換、WebDAV、BYOS は候補であり必須にしない。一般ユーザーへクラウドインフラや独自ストレージの準備を要求しない。
- 世界データの同期と秘密管理は別問題。API キー・アクセストークン・ストレージ資格情報は世界データ/ZIPに含めない。API キーのクラウド同期は採用せず、将来検討する場合も別の脅威評価・明示判断が必要。
- 複数 PLACE と移動（記憶・予算を引き継ぐ）、関係性の可視化、デスクトップ観察機能、リプレイ・分岐。

MVP には Web 版、WASM ビルド、IndexedDB、OAuth PKCE、クラウド接続/同期、複数端末排他/競合解決、BYOS、PWA、複数 WORLD/PLACE 実行を含めない。従来どおり独立した感情・疲労・バイオリズム、3D 空間、司会者、外部ツール、独自認証・決済も含めない。

## 利用開始と設定

サンプルの世界・場・住人、180秒/100ターン/20%の既定値、必要最小限の接続・予算入力で観察開始へ進める。未検証の料金/モデルを勝手に既定選択して推論しない。高度な token/並列/endpoint/Markdown 設定は必要時に開く。費用負担・送信先・開始条件は通常導線にも示す。画面設計の正本は [UI仕様](../ui/UI_SPECIFICATION.md)。

## 成功基準
仕様上の安全性・費用制御に加え、人格の違い、自然な沈黙、思い出の連続性、意外な関係性が観察できること。評価で会話を強制しない。

## 技術方針
Rust + Tokio / React + TypeScript + Vite / SQLite / OS キーストア / Rust HTTP クライアント。具体的なライブラリと Crate 分割は基本設計で検証する。開発は t_wada の TDD とフェーズ別 worktree / PR。

実行環境からの分離は採用方針。将来候補の実装は先取りせず、ドメインと副作用、UI と platform adapter を分ける。[ADR 0009](../adr/0009-platform-independence.md) が設計判断、[ARCHITECTURE](../design/ARCHITECTURE.md) が責務境界、[Phase 0計画](../verification/PHASE_0_PLAN.md) が技術検証の正本。

設計修正補足: 任意OpenAI互換には明示登録したLAN上の自己管理LLMも含む。リスクを承認したHTTP/手動能力profileの条件はSECURITY/LLM_INTEGRATION、定義を直接共有できる独立Markdown+metadata ZIPとUnknownを含む閲覧復元はEXPORT_FORMATを正本とする。容量固定の補充と新ID復旧はADR0010、形式比較はADR0011。これらはMVPの既存機能の安全/復旧細則で、クラウドやツール権限を追加しない。

## v0.6 設計改訂（2026-11-29）

確定: 通常観察は会話中心、開始後MEMORYと内部状態は通常UI非公開、本人の発話による自己開示可。開発者専用ビルド/ターントレースを設ける。通常版は温かな魔法の箱庭の外観と小さい円形封筒ボタンを使う。世界設定をファンタジーに限定しない。

要望: app default LLM、一時再生速度、承認された短い実推論での接続確認と予算方式通知。具体方式は[バックログ](IMPROVEMENT_BACKLOG.md)と[提案ADR](../adr/0014-defaults-and-capability-evidence.md)。初期MEMORY/自然言語STATE/画像/場状態は候補で、従来MVPから自動追加しない。自然言語気分の候補化は数値感情ゲージを導入する決定ではない。関係性の可視化という従来の将来候補も通常版の内部状態公開を許可しない。

今回の範囲は[依頼原文](../development/POST_ALPHA_DESIGN_TASK.md)の設計・計画・モック。実装の現状は[影響分析](../development/POST_ALPHA_IMPACT.md)。
