# Phase 4 安全性自己レビュー（作業中）

対象R06/R07/R14/R15、AC06/07/09/10/34/39、C37/C38、M-13/M-14。最新の通常/DEV情報境界を優先する。初期MEMORY、STATE、default、速度変更等の未採用提案を製品化しない。

記憶source・job context・step input・候補・head本文はnative操作に必要なprivate型で、通常IPC用Serializeを持たない。正常運用向けMemoryStatusは件数/ID/状態/固定failure codeだけを返す。新しい任意SQL/HTTP/コード実行やキーgetterは作らない。

source hashは記憶coverageのためであり、資格情報や資格情報fingerprintを扱わない。既存のsha2 0.10.9（MIT OR Apache-2.0、採用済みlocked版）を通常memory保存にも必要とし、domain/engineへ依存を追加しない。bodyのbyte位置・保存量とmodel tokenを分離する。

headのCAS、step generation、選択attempt、範囲DAGの完全性、候補のhashと本人Summary executionの所有者を検査する。旧generationの遅延本文は採用せず、料金とUnknownを別管理する。再起動は未確定送信を自動再送しない。受信候補がdurableな場合だけ後処理権限を復元し、送信権限は復元しない。

今後のnative gate/財務/電源/ネットワークとの統合、token根拠、通常/DEV buildの実機検証、最終CIとレビューは未完了。実API/実キーに触れていない。Phase 0のprobeを製品G4合格に流用しない。
