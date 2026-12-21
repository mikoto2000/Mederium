# IMP-089 オフライン計測判定

対象は [Issue #168](https://github.com/mikoto2000/Mederium/issues/168) の「測定と製品の出力判定をそろえる」部分。基点 main は `8c900bc058513496f37b90edc4623b701e9cefde`。旧キャッシュ候補は別 worktree に保全した。12月21日の現行 v6 試行では入力905・読込896が報告されたが、本文が保存されていないため製品の判定と再利用の由来は不明。

過去試行の一時スクリプトに代わるリポジトリ上の測定入口として、Python の `classify_response` へ合成応答をメモリ内で渡す。Python は型付きメタデータを付け、Rust に標準入力で送る。製品と同じ互換 Responses・HTTP・明示出力上限の判定を使い、単一の出力テキストを抽出してから、通常の判断と同じ `parse_decision_v4` と `Decision::new` を適用する。現行の判断プロンプト版は `decision-v6`。当該行動、種別、送信した推論モードは凍結時点の製品側状態から受け取る。種別をプロンプト本文から推定しない。

## 実行

```powershell
cargo +1.99.1 build -p mederium-desktop --bin mederium-measure-decision --features decision-measurement --locked --offline
python verification/prompt-cache-measurement/test_measure.py target/debug/mederium-measure-decision.exe
cargo +1.99.1 test -p mederium-desktop --lib --features decision-measurement --locked --offline offline_decision_measurement_matches_compatible_responses_fake
```

`CARGO_TARGET_DIR` を設定している場合はテストにその下の実行ファイルを指定する。別のオフライン呼び出し元からは `measure.py <validator>` の標準入力に、UTF-8 JSON メタデータ1行と LF、その後に元の応答バイト列を渡せる。メタデータは `http_status`、`max_output_tokens`、`reasoning_mode`（送信時の製品の型付き値）、`current_activity`（`null` または `text` と `kind`）。上限はメタデータ2,048バイト、応答1 MiB（1,048,576バイト）。Native と同じ受信上限を、リダイレクトを拒否した後、応答状態・HTTP エラー本文・usage を解釈する前に適用する。CLI の引数に入力本文や資格情報を渡さない。

出力は HTTP 状態、受信分類、固定語彙の応答状態と未完了理由、抽出分類、判断分類、報告済みトークン数。受信拒否時は抽出・判断が `null`、usage は `unavailable`。抽出拒否時は判断欄が `null`。抽出に成功しても、送信モードが `nonReasoning` で正の推論内数を報告した場合は、製品と同じ順序で判断 JSON より先に `unsupported` とする。usage 全体は `reported`、`missing`、`invalid` を区別し、報告内の `cached_input` は `null`、0、正の値を保つ。事後計上の推定値は集計へ取り込まない。入力本文や認証情報を出力・保存する処理、接続先の入力、通信・DB・IPC は備えない。製品との同時ビルドは拒否する。依存追加なし。

## 確認

- 合成の同じ文・同じ種別を旧近似判定が拒否する Red を確認。通常の製品側と測定入口の Green で継続として受理した。型違い、重複キー、位置指定、壊れた応答、欠落・空白・複数の出力、非完了と HTTP エラー、usage と出力判定の独立性を合成で検査した。
- 再レビュー後の結果は Python の実行入口6件、製品のメモリ内 Fake 照合2件、既定 feature の Rust ワークスペース542件が合格（既定除外25件）。推論内数の欠落・0・正を通常モードと非推論モードで比較し、1 MiBの直前・一致・直後、1,100,422バイト、リダイレクトとHTTPエラーの優先順を確認した。書式、製品境界、文書も合格。Clippy は既存の type_complexity を除外して実行し合格。通常の feature 設定では計測バイナリのビルドを Cargo が拒否する。
- 実配備の再試験、707e の保持・分離、キャッシュ最適化の採否、クリーンスタートは未実施。独立レビュー待ち。既存 R33、R39、AC95〜100、AC117 を照合し、新しい製品要件を採番しない。
