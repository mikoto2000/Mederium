# Issue #242 世界の累積確定トークン消費量

初回実装検証の基点は GitHub main の `21a5e2340a25aaa7f292416f4b6096ed3b239a4a`。設計原本は `67c81116fcf8375d04de6c654e8e2026a511bccb`。専用ブランチは `codex/issue-242-usage-chart`。[R47](../../product/REQUIREMENTS.md#r47)、[AC141〜145](../../quality/ACCEPTANCE_CRITERIA.md#ac141-145)。

## Red

- 合成 SQLite の先行試験は確定時刻の時計差し替えとグラフ取得メソッドが存在せず、`E0599` で失敗した。
- UI の先行試験は専用アダプターのメソッドと数量・率の整形が存在せず、2件失敗した。

## 実装の境界

世界口座の表示用レシートを同一トランザクションに書き、既存残高との照合を要求する。通常版 IPC は選択中の世界と現在期間だけを受け付ける。確定量、時刻、上限、集約点、取得状態を返す。IPC に実行 ID、接続・モデル、資格情報、非公開記憶、usage 証跡を追加していない。グラフ照会は予算時計・精算・復旧・通信を実行しない。新規の依存関係とライセンス変更は0件。

## 初回基点での実行結果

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

## #255 統合後の再確認

GitHub main `b4d92da27cf4cdb2db51ce55e66b229f790574cf` へ載せ替えた。未決事項の #253 と #242 を保持した。載せ替え前 `1efd79269f0f923513d99cc339044f7eaa6b5000` との `git range-diff` で、精算・グラフ取得・描画の差分が一致することを確認した。WebView2 の実機操作は載せ替え前に行い、長期測定は載せ替え前後で実施した。

- UI単体66件、製品ビルド、Prettier、Rust整形、製品構成、Markdown 400件が成功。
- Playwright は74件成功、2件失敗。利用量グラフは3幅とも成功。失敗した既存の単一・比較 Fresh 評価画面の試験は、#255 で変更された期限・リクエスト予算に対して旧表示を期待していた。#242 を適用していない `b4d92da` に対して2件だけを実行し、同じアサーションでの失敗を再現した。
- `cargo test --offline --locked -j 2 --workspace -- --test-threads=2` は680件成功、既定の除外30件。通常版 Tauri IPC の同一テスト1件も成功。
- 長期測定の再試行は開始時 CPU 使用率23%。180日・10万件は再オープン直後208.6 ms、ウォーム19回の p95 234.6 ms。365日・100万件は再オープン直後2.108 s、ウォーム2.081 s と2.148 s。100万件の再オープン直後は参考目標2 sを超えた。
- 10万件と並行した精算の p95 は各20回で単独134.1 ms、照会並行230.1 ms。差は96.0 msで参考目標を超えた。応答サイズ、点数上限、終点の整合は再試行でも成功。

## AC144 独立レビュー指摘の修正

対象候補は `40218a90fef56d7fdd9645fee9f248657c2963d5`、tree `31ec68b6d2bf5afaa47e5a0fe1159631b240ea90`。独立レビューの必須指摘は同一世界・期間の通常更新で時点スライダーからフォーカスが外れる1件。[独立レビュー原本](C:/Users/mikoto/.codex/visualizations/2026/12/24/01a2aa1f-8f75-7d82-b750-d3a4b455982b/issue-242-independent-review/REVIEW.md)

- Red は同一世界・期間・設定 revision の確定値を 950→960 に変更して再現した。更新中にスライダーが消え、新しい応答が届いた後もフォーカスアサーションが失敗した。
- Green は照合済み系列がない間も同じ世界・期間のスライダーをフォーカス可能な状態で保持する。更新待ちをアクセシブルな値として示し、点の操作は照合済み系列が届いてから受け付ける。更新中は古い線と数値の詳細を表示しない。時刻・数量が同じ点を優先し、代表点が変わったときは最も近い日時を選ぶ。利用者が Tab で別の操作に移った場合はフォーカスを戻さない。
- 合成 Chrome では 950→960→970 の通常更新、応答待ち、更新後の矢印・Home/End、別ボタンへの Tab 移動、同じ期間識別子を使った世界変更を再現した。標準グラフ試験で期間変更、取得失敗と再取得、色以外の識別、タッチ、3種類の幅を確認した。
- UI単体66件、Prettier、製品ビルド、製品構成、Markdown 400件が成功。関連 Playwright 9件が成功した。グラフ4件と既存の利用量・復旧5件を含む。実行ログは専用 worktree の `.workflow-state/issue242-focus-red.log` と `.workflow-state/issue242-focus-related.log`。
- この修正は UI 側で行った。Rust・通常 WebView2・実機スクリーンリーダーと長期性能の再試験、独立再レビューは未実施。100万件の再オープン直後と並行精算の性能参考目標は前回測定で未達。
