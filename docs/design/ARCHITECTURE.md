# 基本設計: アーキテクチャ

状態: レビュー用提案、2026-11-28。企画ベースライン v0.3 の確定仕様を前提とする。設計上の選択・数値は承認前であり、実装済み・実機検証済みではない。関連: R01〜R13、AC01〜AC13。

## 範囲と根拠

単一 WORLD / PLACE、複数 AGENT、純粋ターン制、BYOK、Local-first を維持する。正本は [資料索引](../README.md) の担当仕様、判断保留は [OPEN_ISSUES](../product/OPEN_ISSUES.md)。ワイヤーフレームは画面構成の根拠で、数値は採用しない。複数世界、移動、関係性解析、クラウド、外部ツール、司会者は実装対象外。

## 責務と依存方向

6 Crate（domain / engine / llm / storage / credentials / desktop）案は境界が明確だが、初期にはインターフェース変更とビルド設定が増える。**3 Crate を推奨**し、I/O は desktop 内のモジュールで隔離する。独立配布や複数アダプターの必要が生じたときだけ分離する（Q14）。

```mermaid
flowchart TD
  UI[React features] --> IPC[Tauri Commands / DTO]
  IPC --> APP[mederium-desktop: composition / application]
  APP --> ENGINE[mederium-engine: use cases / ports]
  ENGINE --> DOMAIN[mederium-domain: pure rules]
  APP --> ADAPTER[llm / sqlite / credentials / package adapters]
  ADAPTER --> ENGINE
```

矢印はコンパイル依存。domain は Tauri/Tokio/HTTP/SQL に依存しない。engine は ports とターン調停を所有し、desktop が具象を注入する。credentials は HTTP アダプターだけに秘密を渡し、engine には渡さない。

| 層 | 責務 | 禁止する責務 |
|---|---|---|
| domain | 型付き ID、元気、予約条件、抽選、記憶範囲、状態遷移 | 時刻取得・乱数生成・I/O |
| engine | 単一世界 actor、境界変更、推論計画、復旧、公開確定 | UI 状態・キー読出し |
| llm adapter | 能力確認、プロンプト配送、応答検証、usage 正規化 | 抽選・予算例外 |
| sqlite adapter | 原子的操作、クエリ、migration、プロセス排他 | LLM 呼出し中の transaction 保持 |
| credentials adapter | OS 保管・削除・URL バインド・明示メモリ保管 | キーの DTO 化 |
| package adapter | allowlist ZIP、検証用 staging、復元計画 | 任意ファイルのコピー・コード実行 |
| desktop / IPC | composition、許可リスト、入力検証、エラーの無害化 | SQL/HTTP/シェル汎用コマンド公開 |

ports は `LlmGateway`, `Clock`（単調時計と会計時計を分離）, `RandomSource`, `Store`, `CredentialStatus`。通常テストは fake を注入。domain の関数に乱数値・時刻・スナップショットを渡す。テスト用 seed を運用秘密として扱う必要はないが、モデルの出力再現は保証しない。

## 実行・スナップショット

一つの actor がターンと管理キューを直列化する。推論タスクは制限付き並列、結果は AGENT ID 順に集約し、応答到着順で抽選しない。境界で設定 revision、参加者、公開イベント上限 sequence を固定する。途中編集・テーマは次境界まで pending。停止要求は別の制御経路で actor に伝え、新規送信を止める。

参加抽選の E は要約精算後・判断前。発話重みの E は全判断精算後のスナップショットで計算する案。候補の発話費用を読み取り評価し、当選者だけ原子的に予約する。競合や全体上限で予約不能なら発話失敗として終了し、再抽選しない。乱数消費順は参加者 ID 順、参加ごと1回、正重み候補があれば発話抽選1回。重みは整数/有理数で計算し境界の丸めを固定する。

既定180秒。次開始は `max(前開始+間隔, 前完了)`、経過分をループ実行しない。スリープ検知時は新規送信を禁止、復帰は Paused。検知遅延や時計差の扱いは Phase 0 実機ゲート。会計時刻はプロンプトに含めない。

## IPC 契約案

全変更コマンドに `commandId`, `expectedRevision`、返却に `revision`, `accepted/pending`, `requestId`。同じ commandId の再送は同じ結果、異なる本文は拒否。旧 revision は Conflict。金額・大きな整数は10進文字列で送り JS の精度損失を防ぐ。

| Command 群 | 入力と出力 | 制約 |
|---|---|---|
| get_snapshot / subscribe | revision / sequence → 観察 DTO / Channel | 欠落・再接続時は snapshot 再取得 |
| start / pause / resume / stop | commandId → 状態 | 状態表に従う。開始前検証 |
| save_world/place/agent, set_members, enqueue_theme | 型付き定義 → pending revision | actor 境界で適用 |
| save_connection / set_secret / delete_connection | URL設定 / 一時秘密 → 状態のみ | secret の取得コマンドなし |
| list_history / get_turn / get_agent_memory / list_usage | filter / cursor → 観察者 DTO | 範囲上限とページング、LLM には流用しない |
| replenish / reconcile_usage | 対象・数量・根拠 → ledger revision | 不明解放の明示確認、監査記録 |
| validate_import / commit_import / export / reset | ダイアログ由来 handle → 検証結果/進捗 | 停止状態、検証 digest 一致、パス任意指定禁止 |

Channel は操作進捗・状態差分用、Events は秘密なしの `snapshot_invalidated` 通知に限定。通知は配送保証の正本にせず SQLite から再取得。未完成発話は永続公開せず、MVP は本文ストリーミングを避け「生成中」を表示する推奨。

## React 構成

features: observation（O01/O03/O04）, history（O02）, world/place, agents, connections, budget, settings/data, onboarding。shared は IPC client、フォーム、accessibility、無害化 Markdown。Zustand 候補は snapshot cache・選択・フォーム状態のみ。予算・抽選・時計・記憶範囲の正本は Rust/DB。管理画面遷移で actor を unmount/停止しない。IPC DTO と LLM 入力 DTO を共有しない。

## 設計レビューの優先点

予算予約と公開 commit、本人限定プロンプト、復元後会計を先にレビューする。以降は [DATA_MODEL](DATA_MODEL.md)、[LLM_INTEGRATION](LLM_INTEGRATION.md)、[IMPLEMENTATION_PLAN](../development/IMPLEMENTATION_PLAN.md) を参照。

Tauri の capabilities は WebView ごとに権限を制約できるが、独自コマンド内部の検証も必要。[公式資料](https://v2.tauri.app/security/capabilities/)（2026-11-28 参照）。版・feature の固定は Phase 0 で行う。
