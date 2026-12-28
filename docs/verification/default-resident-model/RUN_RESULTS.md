# 新規住人の既定モデルの検証

2026-12-28。対象は [#279](https://github.com/mikoto2000/Mederium/issues/279)、[R17](../../product/REQUIREMENTS.md)、[AC40](../../quality/ACCEPTANCE_CRITERIA.md) の登録時初期選択、[IMP-020](../../product/IMPROVEMENT_BACKLOG.md#imp-020) と [IMP-022](../../product/IMPROVEMENT_BACKLOG.md#imp-022)。初回の基点は `6b6c945`。#281 の統合後に [`17a973b`](https://github.com/mikoto2000/Mederium/commit/17a973b79df54dd77ee868cbf3732089ef881d47) へ再ベースした。

| Issue の条件 | 軽量検証 | 統合候補で確認する項目 |
|---|---|---|
| 複数住人を迎える操作の簡素化 | UI テストで初期選択、同名モデルの接続先表示、評価2項目の初期オフを確認。IPC アダプターの保存・解除は各1コマンド。合成ブラウザーで連続登録・個別選択・未設定の登録要求を照合 | Windows 通常版で連続登録と保存後の表示を確認 |
| 実効値、既定変更、退役 | UI テストで登録済み住人の個別値と未設定を確認。合成 SQLite で新規作成と 0070 からの移行、古い更新版の拒否、既存住人の割当保持、退役と解除のコミット・ロールバック、再オープン後の保持を確認。入力中の退役と選び直しは合成ブラウザーで確認 | Windows 通常版の再起動と別世界表示、利用中モデルの削除拒否、退役モデルの指定拒否 |
| 関連回帰 | 既存 UI テストを含め71件通過。Native の管理境界・IPC テストを追加。合成ブラウザーで #281 の貼付・取消・連続登録と評価確認を確認 | 場移動・住人移住と複製、住人ファイル、#277 ワールドセット、#163・#209・#211〜#213 の準備。承認した評価だけ送信し、取消・再送・開始の境界を Native Fake で確認 |
| 利用手順と設計判断 | README、R17、AC40、Q42/Q44、IMP-020・022 を更新 | 独立レビュー、統合後に手順と通常画面を照合 |

対象テストの Red はモデル選択と IPC の2件。Green は `npm test` 71件。SQLite の軽量確認は Python の合成インメモリ接続で移行を適用し、製品の更新 SQL と退役トリガーを実行した。

TypeScript と Vite の製品ビルド（`npm run build -- --configLoader native`）、UI/Rust 書式、製品構造、文書、台帳検査器12件、起動設定とアイコンの静的検査2件は成功。追加 Playwright ケースは JavaScript の構文を検査した。共用の npm 依存に Playwright がなかったためケース一覧は取得できていない。起動検査の全件実行は内部の Cargo 呼び出しで Windows の cp932 デコードエラーを観測して中断し、静的検査2件を個別実行した。

## #281 統合後の軽量検証

GitHub の main とローカル `origin/main` が `17a973b` で一致し、[#281](https://github.com/mikoto2000/Mederium/issues/281) は完了で閉じている。main の公開済み移行は `0070` まで。今回の差分は `resources_0071.sql` 追加と `SCHEMAS` 登録で、公開済み SQL に差分はない。合成 SQLite ファイルに新規作成と `0070` からの移行を適用し、再オープン、更新版照合、既存住人の割当保持、退役と解除の原子性を確認した。

`npm ci --offline --ignore-scripts --no-audit --no-fund` で専用 worktree に依存を導入した。`npm test` 71件、`npm run build`、`npm run format:check`、`cargo fmt --all -- --check`、製品・文書・台帳・起動設定の静的検査が成功した。

自動割当のループバックポートでヘッドレス Chrome／Playwright を1 workerで実行し、4件成功。#281 の貼付ケース、500 px と1182 pxのナビゲーション・登録時評価確認、#279 の通常登録ケースを実行した。#279 では合成 PNG のプレビューを閉じて破棄し、再度開いて別の画像と初期選択モデルが同じ登録要求に入ることを確認した。続く登録に画像は残らず、モデル変更・退役・選び直しを Fake で確認した。システムクリップボードや実サービスを使っていない。

## 安全性の点検

既定が持つのは登録 ID と更新版。Native の停止時排他とセッション・epoch、SQLite の状態を照合する。資格情報、推論、予約、使用量の操作経路を呼ばない。有効な登録 ID と更新版の確認は一つのトランザクションで行い、モデル退役が失敗した場合は既定も維持される。評価確認に進んだ登録要求と確認結果を一組で保持し、既存の送信条件の照合を使う。追加依存なし。実データ、資格情報、実LLM、有料APIの使用なし。

## 未実施の検証

- #277 の統合後に、明示したモデルの再利用とサンプル取り込み直後のモデル未設定を統合試験に追加する。
- `cargo test --workspace --locked` と `cargo test --locked -p mederium-desktop --features app-shell --lib resource_registry_tests` で Native を確認する。重いビルドは専用の F: の `CARGO_TARGET_DIR` を使用する。
- `npm run test:resources-e2e` の全件実行はポート `4175` を専用に確保して行う。隔離した開発データと Fake を使い、Windows WebView2 で設定保存、連続登録、再起動表示、#281 との組み合わせを確認する。
- PR、独立レビュー、CI、main への統合と回帰確認を後続工程で行う。

統合時の枠の目安は、Native ビルドと回帰でキャッシュあり5〜15分、初回20〜40分・一時領域15〜25 GB。Playwright は依存と Chromium が導入済みなら2〜5分、Windows の隔離データによる操作・再起動確認は10〜20分。実測値は統合候補で記録する。
