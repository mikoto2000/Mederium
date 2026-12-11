# 実験 HTTPS の送信境界

## 検証した構成

DEV の ResourceGateway は、明示的な HTTPS 用の予算がある場合に PinnedTransport を構成する。通常の製品経路の構成は引き続き既存の route policy を使う。DEV の最終送信は HTTPS 予約のない実ソケット、HTTPS 予約と Fake wire の混用、Fake 予約を使った実ソケットを拒否する。未対応の HTTP パスにも送信許可を作成しない。

承認 ID・版と実験／試行／フェーズ、型付き接続／モデルの revision を G2 の実入力へ束縛する。実際の URL・選択された経路と送信時の経路の完全一致、用途、モデル、要求本文、資格情報の要否を照合する。既存 G2 の資格情報 lease は専用 OS namespace を使用し、接続・資格情報・route の revision を照合する。実際に送り得る状態になる直前に、資源・期限・上限を検証し、外部予算台帳で予約を耐久化する。拒否された経路は raw wire まで到達しない。

既存 transport のプロキシ禁止、リダイレクト禁止、再試行禁止、観測済みアドレスへの固定と peer 照合を再利用した。検証は 127.0.0.1 に bind した模擬 TLS に限定し、試験用ルート証明書は当該クライアントだけに渡した。試験用の provider ラベルの名前解決を loopback に固定。実サービスへのフォールバックは行わない。

## CLI からのループバック送信（R10）

隔離 worker の initialize は httpsSettings のモデルと接続を G2 へ登録する。prepare と https-configuration はモデルへの通信を行わない。approve-route は実際の DNS／OS の経路を観測し、凍結定義のアドレス一覧と照合した上で G2 の経路承認を記録する。自営 HTTPS で明示した CA はこのモデルのクライアントだけに使用し、通常の証明書検証とホスト照合を行う。CA を含む設定は承認本文の configurationSha256 に束縛する。

credential-set は専用子プロセスの標準入力パイプで秘密を受け取り、通常モードでは非表示の端末入力を使う。専用 namespace の各エントリーには実験と試行の UUID を含める。check は資格情報の状態と版だけを返し、preflight は dispatch 用の lease 取得を確認する。CLI の register-pricing、approval-preview、authorize-https、preflight、start により、合成 Bearer で実 worker と実 TLS の2回の生成要求、80トークン、22整数単位の確定精算を確認した。

## 9aeebf3 時点の記録

現状の worker プロトコルは authorizeFake までを提供し、HTTPS 用承認は Rust の試験構成で使用する。実験接続の利用者向け登録と preflight、専用 OS 資格情報の登録入口、HTTPS capability、停止中の実設定切替を結合する必要がある。Rust 側の OS キーストア登録・照合・lease は所有を限定した合成資格情報で試験済み。

Python と worker の通常の起動で受け付ける定義は [CLI](CLI_REFERENCE.md) に記載。phase3-unapproved.json は ExternalUseDisabled のまま。実接続用のコマンドは追加実装後に文書化する。

## 割当確認・接続確認

register-allocation は割当機関または運用責任者の原資料と、試行・競合キー・期限・経路・割当方式を含む承認済み terms を照合する。exclusive は非協調クライアントを外部で排除する根拠を要する。authorize-https は登録済み内容を照合し、各 HTTPS 予約も同じ根拠を再確認する。外部の割当証明は運用者が原資料を確認する。connection-test は固定の公開挨拶専用で、用途とデータの許可・予算・資源を検査する。初回の不明結果は同じ operation ID で再送せず調停を求める。
