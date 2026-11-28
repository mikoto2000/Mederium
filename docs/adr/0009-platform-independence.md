# ADR 0009: Tauri MVP と実行環境から独立したドメイン

ステータス: 採用方針（2026-11-28 の改訂依頼）。具体的なアダプター契約・ライブラリ・Web互換性は基本設計提案/未検証。ADR0001のTauri採用を撤回しない。

## 背景・問題

MVPはTauri/Rust/React/TypeScript、Local-first/SQLite/OSキーストア/BYOK、3OS配布を維持する。一方、将来のブラウザ完結版と任意同期を検討する。画面がIPCに、抽選/会計がTokio/SQLに密結合するとルールの二重実装や移植時の安全性劣化を招く。将来のための全面抽象化もMVPの保守負担になる。

## 採用する判断

1. ドメインは値・コマンド・イベントと純粋規則を持ち、時刻・乱数・外部応答は入力として受ける。予算予約/精算/補充と記憶範囲のルールをDB実装に埋め込まない。アダプターは原子的な保存を担う。
2. エンジンのターン調停とI/O実行を分ける。ネイティブ側がTokio/reqwest/SQLx/OS store/ファイル/スケジュールを担当する。画面は共通service、Tauri Commands/Channels/Eventsは一箇所のadapterから使う。
3. ZIPをMarkdown/JSON/JSON Linesの版付き論理形式にし、DBファイルやOS資格情報参照を可搬契約にしない。APIキー・アクセストークン・ストレージ資格情報は除く。
4. 3Crate案を維持し必要なmodule境界を用意する。汎用runtime framework、Storage Provider registry、同期protocol、WASM build/IndexedDB adapterはMVPに追加しない。全依存にWASM対応を要求しない。
5. 将来候補の正本を企画書に置く。Web/クラウド/BYOSをMVP必須条件にせず、利用開始に独自アカウント・クラウド設定・全Markdown手書きを要求しない。

## 比較した代替案

| 案 | 評価 |
|---|---|
| Tauri/SQLx直結のドメイン・画面 | 初期実装は短いが、単体テスト/移植/秘密境界の検証が難しいため不採用 |
| JSでWeb用ルールを再実装 | runtime差は吸収できても予算/抽選/情報境界が乖離するため不採用 |
| 初期からWebとnative両対応、同期・plugin基盤 | 互換を早期検証できるが未決事項とscopeを増やすため不採用 |
| 純粋規則と小さい副作用境界、native先行 | 決定的テストを直ちに活用でき、将来用実装を増やさないため採用 |

## 理由・利点・欠点

単一のRustルールと契約テストにより、会計・記憶・抽選を同じ仕様で評価できる。UIテストもIPCなしで行える。欠点はDTO/adapterとモデル間の変換、transaction契約の設計・保守が必要なこと。境界を増やすたびに現在の利用箇所とテスト上の必要性を示す。

## MVP・将来への影響

MVPの機能・3OS・SQLite・OSキーストア方針は不変。React内の分岐をplatform adapterに集める。WASMはドメインの再利用候補であり、Tokioエンジン全体のそのままの移植を保証しない。WebではWorker/Fetch/IndexedDB等で同じ論理契約を満たせるかを別ゲートで判断する。同期では確定進行状態と送信済み推論の再開を区別し、未解決の多端末実行を先取りしない。

## 未検証

WASM標準ライブラリ制約、数値/乱数/時計の同値性、Fetch CORS/ローカル接続、ブラウザ寿命/容量/秘密保管、OAuth PKCE、Storage Provider認可/競合/排他/会計。MVPのPhase 0では境界の実現性を優先し、Web試作は別途許可まで実施しない。

## 関連

[ADR0001 Tauri](0001-adopt-tauri.md)、[ADR0002 Local-first](0002-local-first.md)、[ADR0003 BYOK](0003-byok.md)、[企画](../product/PROPOSAL.md)、[NFR01/NFR02](../product/REQUIREMENTS.md)、[ARCHITECTURE](../design/ARCHITECTURE.md)、[SECURITY](../design/SECURITY.md)、[Phase 0](../verification/PHASE_0_PLAN.md)。
