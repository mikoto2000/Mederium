# IR-06 副作用前拒否の追加検証

起点は PR #150 の `844d7d015e34d564ef2fbff2718ed86f4eb91d92`、取得した main は `44e8ec0823cef8a3ebf08f08ba8a038859a0582c`。対象は既存の8操作を持つ研究 worker と、通常 DEV 入口に研究 ID を渡す経路。

## 副作用入口と計測

観測は Windows の `experiment-dev` ライブラリ試験バイナリに限る。起動・研究操作の前後・runtime 終了を同一プロセスの stderr に記録する。通常の worker と同じ起動分岐・パーサー・ストアを、継承匿名 pipe を持つテスト子プロセスで通す。別のテストプロセスで観測点を発火できたことは正例としてのみ使う。負例の0件は各負例プロセスの記録から判定する。観測点を有効にする変数は試験バイナリ専用。

|対象|実経路と観測位置|合成正例・独立確認|
|---|---|---|
|外部台帳の参照・状態照会|正規 `Worker::budget_status`、利用量操作、監視の `allocation_control` → `Trial::admission_at` の既存パス参照前 → `Ledger::open` の接続前。 `totals` と `usage_operation` の照会入口も記録|新規合成 SQLite の作成、正規 open、残高照会、調停|
|外部台帳の作成・初期化・移行・書込み| `Ledger::create_empty` のファイル作成と schema、`Ledger::open` の移行、`insert_grant`・`reserve_inner`・`settle_cost`・`usage_operation` の調停挿入。照会だけでも open は別カウント|合成 version 7 から実移行し、行の再読取りと移行前後のファイル digest を確認。既存の保留・精算・調停試験で永続結果を照合|
|資格情報| `mutate_https_credential` と `PinnedTransport::authenticated_generation2_at_endpoint` → `Generation2CredentialVault` → `credentials.rs` の `native_read/set/delete` が OS 保管へ渡す直前|同じ入口を利用し、試験専用メモリ保管で登録・読取り・更新・削除を確認。UUID のメモリ上の束縛は OS 保管の参照と別記録|
|grant・lease・資源操作| `authorize_grant` → `Ledger::insert_grant`、`registerAllocation` → `register_allocation`・`record_lease_in`、監視用 `allocationUpdate` → `transition_with_clock`、`monitor_stop`・`lease_status`|正規の合成承認・台帳書込み・署名付き合成割当と状態遷移。外部発行元への HTTP クライアントはない。Python 監視はローカル inbox の証拠を受け取り、別起動の Native 操作へ渡す|
|G2 と送信意図| `Generation2Store::open`、`reserve_world_in`、`record_send_intent`、`claim_dispatch` と接続確認用 `resource_ledger/probe.rs` の挿入。メタデータ計数は `claim_metadata_count` の claim 挿入を観測。ターン確定は `generation2/turns.rs` の結果更新直前|正規の合成1ターン。状態 DB で execution 実績を照会。研究側は receipt の進捗・execution・整理・会計の増分とファイルハッシュを照合|
|通信・Fake| `ResourceGateway::transport`、`PinnedTransport::send_inner` の入口、RawWire 呼出しと応答取得、reqwest の send と応答ヘッダー。診断・接続確認・モデル一覧・計数も該当する送信境界を共有|予約不要の従来 Fake での合成1ターンと、既存の予約付きループバック TLS。ループバックサーバー自身が送信受信を照合|

負例モードでは、到達が記録された場合にも通常の台帳パス、製品 DB、DNS や HTTP の利用に進まないテスト専用ガードを置く。ガードへの到達自体が負例の失敗になる。資格情報の正例・負例には実 OS 保管を使用しない。

## 操作・段階

操作名は [実行拒否表](EXECUTION_DENIAL.md) と Python の共通 `DENIED` を使用。正しい protocolVersion・trial ID・operation ID を持つ JSON Lines を送る。許可リストの拒否理由は `ResearchExecutionDisabled`。準備前と準備直後、導入完了、再起動、破損、空 staging のある隔離状態を分ける。通常の restore は新規宛先におけるメモリ上の束縛を許し、研究試行を正規名前空間から開けない。監視 `allocationStatus/Stop/Update` および資格情報の別起動は、通常試行の不在による `ResourceUnavailable` を確認する。実バイナリの既存 Python 統合試験で、現行と旧 DEV の起動・restore・fork を別に検証する。

## 実測

試験・配布用バイナリのソースは `c3a4b88c22092b7791e10f04ab5f9c2f7458a881`。Windows x64、Rust 1.99.1、`experiment-dev`。

試験 exe SHA-256 は `8e47af3cf911fa06601dfbd6b6ee1ea9cb99d3d30941602f750d6cd0ac99dfae`。同じ Rust ソースの配布用 DEV worker SHA-256 は `ab67170ca3df9398883000299040e20cacc600f080541146dcd8c5e164f73a16`。配布用バイナリでは試験用環境変数の文字列が存在しないことを併せて確認した。

合成正例10件で35の観測点すべての到達を確認。16子プロセスの負例では、56の操作名を7状態境界に渡した392件が `ResearchExecutionDisabled`。通常起動・一回限りの監視と資格情報・誤った研究用追加引数・restore を含め、35点の禁止到達は各0。正規 restore 宛先のメモリ上の UUID 束縛は1件で、資格情報アダプターへの到達は0。拒否前後の研究状態のハッシュが一致し、正常ターン・G2 execution・整理・会計の増分は0。正常 checkpoint の同じ入口で、確定容器および空の staging を入れた負例を現行・旧 DEV で確認した。空 staging は隔離のままで、導入操作の再要求でも公開されない。空のファイルを任意に通常 DB パスへ置いた場合は、通常版の新規 DB 作成との区別ができないという既存の制約がある。

初回 Red では試験子プロセスの起動・区間マーカーがなく、0件判定に失敗した。試作した合成移行用 DB の schema を version 7 に揃え、計測正例で実移行が成立することを確認した。禁止境界の実装修正は不要だった。配布用の起動引数処理を、実匿名 pipe を持つ試験子プロセスでも呼べる関数に抽出した。

## 再現手順

```powershell
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib --no-run --target-dir target/b1-final
python -B -X utf8 -m scripts.tests.ir06_evidence <Cargo が表示する試験 exe> target/b1-evidence/ir06-final.json
```

証跡の JSON は各子プロセスの起動方法に対応する状態、操作 ID、拒否理由、観測点別件数、合成台帳の移行前後 digest、研究試行ファイルの前後ハッシュを保持する。既存証跡は保持する。
