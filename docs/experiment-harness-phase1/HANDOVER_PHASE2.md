# Phase 2 への引き継ぎ

## Phase 2a

- Rust worker の Windows x64 ビルド・起動手順は [Phase 1a](PHASE_1A.md)、通信は [プロトコル](PROTOCOL_EXAMPLES.md)。まず `hello` の version と capability を確認する。
- 親側で試行 ID の発行、承認済み定義・採取範囲・実験進行を記録する。worker の operation ID は正規化した要求に結びつける。通信が途切れた時は再起動後に `status` と既知の operation receipt を照合する。
- 正常ターンは絶対目標。定期観測は対応する確定数を指定し、欠測時に資料を補作しない。イベントを cursor で読む際は seq と digest を照合し、公開結果と私用本文を区別する。
- 異常判定では Native が強制する `blocking` と、製品契約上で安全に停止した `continuable` を使用する。 Phase 1b の既定は stop-first。将来は確定した異常 ID を一度ずつ計数し、承認した進行方針を適用する。
- checkpoint の境界と分岐後の履歴は [Phase 1c](PHASE_1C.md)。復元の完了は実行承認を意味しない。

## Phase 2b

ソケットを利用する能力を解放する前に、外部の予算正本、送信前の有限枠予約、重複確定防止と Unknown の保留、明示した通信権限・経路・期限を実装して worker の最終 dispatch に強制する。G2 は引き続き製品会計の正本。復元時は実験横断の既消費・未確定用量を外部正本と照合し、古い checkpoint による巻き戻しを禁止する。

資源利用の `exclusive`、`monitored-shared`、`unrestricted` の証拠、権限と監視欠損も確認する。合成接続で得た結果は実 API の能力、費用、運用権を証明しない。実 API・実ローカル LLM を使う実験は別の明示承認を必要とする。 [Phase 0 安全設計](../experiment-harness-phase0/SECURITY_AND_ISOLATION.md)
