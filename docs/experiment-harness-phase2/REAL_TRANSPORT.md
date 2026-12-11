# 実験 HTTPS の送信境界

## 検証した構成

DEV の ResourceGateway は、明示的な HTTPS 用の予算がある場合に PinnedTransport を構成する。通常の製品経路の構成は引き続き既存の route policy を使う。DEV の最終送信は HTTPS 予約のない実ソケット、HTTPS 予約と Fake wire の混用、Fake 予約を使った実ソケットを拒否する。未対応の HTTP パスにも送信許可を作成しない。

承認 ID・版と実験／試行／フェーズ、型付き接続／モデルの revision を G2 の実入力へ束縛する。実際の URL・選択された経路と送信時の経路の完全一致、用途、モデル、要求本文、資格情報の要否を照合する。既存 G2 の資格情報 lease は専用 OS namespace を使用し、接続・資格情報・route の revision を照合する。実際に送り得る状態になる直前に、資源・期限・上限を検証し、外部予算台帳で予約を耐久化する。拒否された経路は raw wire まで到達しない。

既存 transport のプロキシ禁止、リダイレクト禁止、再試行禁止、観測済みアドレスへの固定と peer 照合を再利用した。検証は 127.0.0.1 に bind した模擬 TLS に限定し、試験用ルート証明書は当該クライアントだけに渡した。試験用の provider ラベルの名前解決を loopback に固定。実サービスへのフォールバックは行わない。

## 残る連携

現状の worker プロトコルは authorizeFake までを提供し、HTTPS 用承認は Rust の試験構成で使用する。実験接続の利用者向け登録と preflight、専用 OS 資格情報の登録入口、HTTPS capability、停止中の実設定切替を結合する必要がある。Rust 側の OS キーストア登録・照合・lease は所有を限定した合成資格情報で試験済み。

Python と worker の通常の起動で受け付ける定義は [CLI](CLI_REFERENCE.md) に記載。phase3-unapproved.json は ExternalUseDisabled のまま。実接続用のコマンドは追加実装後に文書化する。
