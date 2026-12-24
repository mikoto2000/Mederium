# Issue #242 世界の累積確定トークン消費量

実装検証の基点は GitHub main の `21a5e2340a25aaa7f292416f4b6096ed3b239a4a`。設計原本は `67c81116fcf8375d04de6c654e8e2026a511bccb`。専用ブランチは `codex/issue-242-usage-chart`。[R47](../../product/REQUIREMENTS.md#r47)、[AC141〜145](../../quality/ACCEPTANCE_CRITERIA.md#ac141-145)。

## Red

- 合成 SQLite の先行試験は確定時刻の時計差し替えとグラフ取得メソッドが存在せず、`E0599` で失敗した。
- UI の先行試験は専用アダプターのメソッドと数量・率の整形が存在せず、2件失敗した。

## 実装の境界

世界口座の表示用レシートを同一トランザクションに書き、既存残高との照合を要求する。通常版 IPC は選択中の世界と現在期間だけを受け付ける。確定量、時刻、上限、集約点、取得状態を返す。IPC に実行 ID、接続・モデル、資格情報、非公開記憶、usage 証跡を追加していない。グラフ照会は予算時計・精算・復旧・通信を実行しない。新規の依存関係とライセンス変更は0件。

## 実行結果

Windows x64、Rust 1.99.1、Node.js 24.22.1。SQLite の通常精算とブラウザー試験は合成データを使用した。

| コマンド・操作 | 結果 |
|---|---|
| `cargo test --offline --locked -j 2 --workspace -- --test-threads=2` | 664件成功、既定の除外30件。Windows の既知のスタック制約に合わせて `RUST_MIN_STACK=16777216` を指定した。 |
| world_chart_reads_settlement_time_and_signed_corrections | 初回記録、同一実行の再試行、世界精算と日時行の原子性、訂正承認と反映時刻の分離、1,250→950→0、手動期間更新、旧期間の遅延精算、時計エラーを合成 DB で照合。 |
| world_usage_chart の通常試験 | 同秒合成、欠測・逆行・未来・残高不一致、2^53 を超える数量、600件の区間集約、別世界・別期間、両照会の索引利用を確認。 |
| `npm test` / `npm run build` | UI単体65件成功。通常版 UI ビルド成功。 |
| `npm run test:resources-e2e -- --workers=2` | Chrome 76件成功。グラフは 1,182・500・320 CSS px、上限変更、0・途中・100%・超過、上限なし、ハイコントラスト、キーボード・タッチ、失敗後の再取得、遅延した旧期間応答、過去検索と復旧を確認。 |
| `npm run test:resources-ui` | Chrome の2試行で利用量の両幅を含む先頭16シーンを通過。1,182 px の既存 reasoning シーンで仮想時間内に終了結果が得られず、中断。基点 main の別ディレクトリでも同じ 1,182 px の reasoning で停止した。Edge 試行も終了結果を得られなかった。Playwright では reasoning の両幅を含めて全件成功。 |
| `cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test actual_registry_uses_resource_context_and_closes_retired_and_remote_commands` | 通常 IPC 1件成功。正規の選択世界・期間、DTOの項目、範囲外と余分な引数、外部オリジン拒否を検査。 |
| `cargo build --offline --locked -p mederium-desktop --bin mederium --features app-shell,custom-protocol` | 通常版 Debug ビルド成功。 |
| 通常版 Windows WebView2 | 専用 worktree の新規 DB でサンプルを登録。利用量の設定から上限 1,000 を保存し、確定量 0・0.00%・100% の破線・UTC を確認。Home で開始点へ移動し、手動期間更新後のゼロ表示と過去検索の0件表示を確認。OS の CSV 保存画面を開いて取消し、設定の復旧画面を確認。DB の読取照合では期間2件、現在期間の確定量0、実行0件。 |
| `python scripts/check_product.py` / `python scripts/check_docs.py` / `python scripts/test_tauri_startup.py` | 製品境界、Markdown 398件、起動設定4件が成功。 |

Windows WebView2 の操作は新規サンプルのゼロ利用範囲。正負の会計差分は通常の Native 精算入口を使った合成試験で検査した。OS のファイル保存は取消まで。CSV バイトと全ページの既存回帰は Rust およびブラウザーで検査した。既存データを用いる試験、実LLM、macOS/Linux 実機、独立レビュー、CI、統合、main 回帰は未実施。

## 長期計測

`world_chart_long_period_measurement --ignored --nocapture --test-threads=1` を単独実行。Core i9-12900（24 論理プロセッサ）、開始時 CPU 使用率49%。Debug の通常 Native ライブラリ、合成 SQLite。受領証跡には簡略化した合成値を使った。「再オープン直後」は SQLite 接続の再オープン後の最初の照会。OS のファイルキャッシュは維持した。

| 項目 | 測定 | 参考目標 |
|---|---|---|
| 180日・10万件 | 再オープン直後 203.1 ms、ウォーム19回の p95 265.1 ms | ウォーム p95 500 ms 以内。達成。 |
| 365日・100万件 | 再オープン直後 1.871 s、ウォーム2回 1.869 s と 2.180 s | 再オープン直後 2 s 以内。達成。 |
| 応答サイズ・終点 | 全試行で 482 点以下・128 KiB 以下・同じ読取の確定値に一致 | 482 点・128 KiB 以下。達成。 |
| 10万件の照会と精算 | 各20回。精算 p95 は単独 176.8 ms、照会並行 269.0 ms。差は 92.2 ms。 | 10% または 20 ms の大きい方以内。未達。 |

`EXPLAIN QUERY PLAN` で表示用レシートの期間・revision 主キーと、未確定判定の世界・期間索引を確認した。期外の明細と外部送信本文を読み込まない。現在の照会と精算は一つの SQLite プール接続を共有するため、精算は照会が読取りトランザクションを返すまで待つ。通常 snapshot から集約呼出しを分離し、利用量タブ可視時の同一スコープの照会頻度を制限した。並行精算の参考値を満たす読み取り構成は独立レビューの判断事項として記録する。長期データでの DOM 更新時間と通常 snapshot 単体の性能は計測していない。
