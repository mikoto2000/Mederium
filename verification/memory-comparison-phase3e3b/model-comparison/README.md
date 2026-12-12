# E3の固定条件と再現手順

基点 `6c2f138`。このディレクトリのスクリプトは通信のない事前検証。非生成APIでの再確認と停止条件は比較報告に追記した。実験の詳細な判断は [比較報告](../MODEL_COMPARISON_RESULTS.md) を参照。

```text
python -B -m unittest discover -s .
python -B preflight.py SOURCE_ROOT NEW_REPORT.json
python -B integrity.py SOURCE_ROOT NEW_PROTECTION_SNAPSHOT.json
python -B integrity.py SOURCE_ROOT NEW_PROTECTION_SNAPSHOT.json
```

SOURCE_ROOTは既存の隔離検証成果物の親。P1・P2は以前の製品ネイティブの送信前ファイル、P3は終了済み隔離DBをSQLiteのimmutable読み取り専用で開き、固定された範囲のバイトを再構築する。既存の送信ボディSHA-256を最初に検証し、SYSTEM・USERとtruncationの正規化SHA-256がモデル・推論強度・出力指定を変えた仮想ペイロードで一致することを検証する。出力にはハッシュと容量などのメタデータのみを書く。合成本文、秘密、DB、レスポンス、APIヘッダーを出力しない。

`manifest.json` は互換性ゲートを通過した場合の事前案と観測結果を区別する。実装されている予算計算は検証用であり、製品の予約・精算契約の代用には使用しない。入力数未確認、既済額・未確定額込みでの超過、11件上限は送信不適格。50,000トークンの上界はこの事前検証で計測した値ではない。通常製品の設定にあるAstraプロファイルの登録件数は、SQLiteの読み取りだけで確認した。OpenAIへのモデル情報確認はレスポンス本文を保存せず、HTTPステータスと指定ID一致だけを記録した。

隔離成果物の保全は過去の試験ディレクトリをハッシュで比較する。既存の依存インストールとPythonキャッシュは対象外。試験結果のデータベース、過去の生成結果、素材、Embedding・参照トレースは対象に含む。

既存のオフラインRust回帰は `cargo test --locked --offline -p mederium-desktop --test response_contract --test resource_response`。追加の `cache_usage_probe.rs` はこのビルドで得た `mederium_desktop` と `mederium_domain` のrlibを `rustc --test --edition=2024` の `--extern` に指定し、同じビルドの `debug/deps` を `-L dependency=`、依存のビルド出力を `-L native=` に指定して実行する。正のキャッシュ書込カウンターを含む、固定の偽レスポンスだけを使う。
## 独立E3-Bの実験用クライアント

`python -B astra_direct.py SOURCE_ROOT` は通信なしで固定SHAを照合する。`python -B astra_direct.py SOURCE_ROOT SOURCE_ROOT/p3e-3b-e3b-direct-NEW` は、承認された独立実験を新規ディレクトリで実施する。公式鍵は既存の認証用環境変数から受け取る。既存の実行ディレクトリを上書きしない。実送信の仕様・停止と再開判断は [比較報告](../E3_RUNNER_REVIEW.md#独立したe3-bとapi利用枠による停止) を参照。候補本文と利用履歴はGit管理外に保存する。
