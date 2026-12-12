# 永続化・復旧と移植時の契約

## 言語非依存の形式

JSON Lines は UTF-8、LF 終端、1 行 1 MiB 以下。JSON の重複キー、非有限数、未知スキーマ、未対応 capability を拒否する。凍結定義・操作・対象イベントの SHA-256 は小文字16進で保存する。ハーネスの正規化はオブジェクトのキーを Unicode 文字順で再帰ソートし、空白を除去する UTF-8 JSON。配列順を保持し、Unicode を正規化しない。非 ASCII 文字を直接エンコードし、引用符、逆斜線、制御文字のみ JSON 規則でエスケープする。定義と操作の制御数値は整数で、真偽値とは区別する。[日本語・順序・エスケープを含む正規化のテストベクトル](../../scripts/experiment_harness/examples/canonical-json-v1.json) を参照。ファイル digest は再エンコードせず保存バイトをハッシュする。集計で使う比率は digest 対象の操作入力や会計に使用しない。

UTC の実行記録は Unix epoch からの整数ミリ秒。製品時刻は Phase 1 の形式を維持する。タイムアウトはプロセス内の単調時計を使用し、その値をプロセス間の発生順の推定に使用しない。データベースと CLI は Python の pickle、クラスや実行時オブジェクトを保存しない。

## 外部 SQLite の境界

application_id は 1296386098、user_version は 1。run は CHECK(id=1) の単一行で、定義の正規バイト列と SHA-256、試行 UUID、進捗 snapshot、pause／stop の mailbox を保持する。operations はステップ label が主キー、operation ID は UNIQUE。UTF-8 JSON の要求と digest、pending／accepted／completed／rejected の状態、端末 receipt を保存する。SQLite の FULL 同期を使い、他のクライアントが同じ DB の worker を所有しないよう OS ロックを取得する。ユーザーの定義パスや通常 G2 を更新しない。

1. 要求を送る前に同一 label、同一 operation ID と入力を耐久保存する。
2. accepted は端末状態への遷移と区別する。端末 receipt は Python のフェーズ完了更新より先に保持される。
3. 再起動時は revision、確定進捗、ReadyStopped と未解決 receipt を worker と照合する。前の worker がパイプ切断後に drain 中で owner lock を保持する場合、既存試行の起動時 IdConflict を受けてから3秒以内、所有権取得だけを再試行する。操作の成否が不明なまま新 ID を発行しない。
4. crash 後の安全な境界が確認できれば、明示 resume で未実行分へ進む。境界検証に失敗した場合は Blocked を維持する。G2 の初期化途中で確定証拠がない既存試行は worker が拒否する。
5. フェーズ完了と進捗、停止状態と mailbox の消去は各 SQLite トランザクションで記録する。worker の状態を Python の snapshot で上書きしない。

artifact の復旧は同じ操作 ID と digest に束縛する。staging だけが残った状態の復元は worker が拒否する。端末結果を失ったネットワーク送信の扱いは worker の execution ID と既存の G2 復旧契約に従う。

外部予算台帳は別 SQLite ファイルで application_id 1296386099、user_version 8 を使用する。v1 の保守的消費を移行し、料金契約、精算区分、超過記録を追加した。承認・予約・精算の型と更新境界は [料金契約](BUDGET_AND_SETTLEMENT.md) を参照する。v5 の pricing_evidence は experiment・料金 ID・版を主キーとし、承認済み terms の正規 JSON とその SHA-256 を同一トランザクションで固定する。過去の HTTPS 許可で資料登録を省略すると予約を拒否する。初回作成または既存台帳の登録時に作る initialized ファイルは、台帳ファイルだけを失った際の再初期化を防ぐ。ハーネス journal の schema と operation ID は維持した。

移植時はこの SQLite スキーマ、プロトコル、状態遷移、正規化、終了コードの互換性を維持する。OS ロック、プロセス管理、パイプの締切と backpressure、SQLite トランザクションの接続コードは移植先で実装する。集計・品質評価は試行 journal と確認済み成果物を入力として引き続き実行できる。実際の移植は2製品目を検討する Phase 6 以降の判断とする。

外部台帳 v6 の allocation_evidence は lease ID に承認済み割当の正規 JSON と digest を固定する。取得時に leases と同時に記録し、予算予約の BEGIN IMMEDIATE 内で割当・経路・所有試行を照合する。接続確認は G2 の experiment_probe_operations に Pending を書いてから実行し、Completed の再照会で再送しない。

## 利用権の順序と復旧

外部 SQLite v7 の lease_states、lease_events、lease_owner_losses を使う。予約と利用権変更は同一 DB の BEGIN IMMEDIATE で直列化する。承認時刻をロック取得後に読み、資源条件、上界、owner epoch と execution の新規性を同じ予約に結び付ける。予約コミットを送信許可の線形化点とする。失効より前に予約した送信は進行し得る。後から失効してもその保留を維持する。OS の trial lock を再取得した worker は以前の残留 epoch を OwnerLost に変更する。失効、期限切れ、プロセス終了だけではキーを譲渡しない。通常は owner の drain 後に release、異常時は外部完了証拠を伴う reconcile-release を使う。未確定予約と上界超過を保持している間は両方を拒否する。運用者の承認と発行元の観測が入力であり、worker は外部プロセスを操作しない。

v8 の usage_reconciliations と unsent_releases は [予算と精算](BUDGET_AND_SETTLEMENT.md) を参照。Go 等の利用側は worker の JSON と専用パイプを利用できる。新しい操作の [共通テストベクトル](../../scripts/experiment_harness/examples/admission-v8-contract.json) に、生の CRLF と日本語を含む原資料、正規化済み条件の期待 digest、操作 ID と期待結果を掲載した。更新例の前提は同じ発行元の有効な revision 1 の lease。精算例は G2 revision 1 に対する事業者明細で、対応口座の精算と十分な上界を前提とする。

認証付き checkpoint は停止した G2 から専用 ACL 下の一時 DB に複製する。未完了の資格情報操作や出所不明の接続は拒否する。確定済みの実験用 Bearer 接続については、複製内で接続 ID・設定 revision・資格情報 revision だけを保存し、旧試行の資格情報状態・操作履歴を消去してからファイルの digest を計算する。復元時にこの版情報を使えるのは親試行の切替元の照合だけ。後続の送信には子試行の OS エントリー、新しい承認・利用権を要する。元試行の G2、vault、外部会計は保存したまま。
