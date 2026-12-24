# Issue #222 評価器の実装・合成検証

2026-12-24 JST。評価器の実装と合成検証を独立レビューに引き渡す。[Issue #222](https://github.com/mikoto2000/Mederium/issues/222) · [CLI と版付き契約](EXPERIENCE_EVALUATOR.md) · [初回比較準備案](EXPERIENCE_COMPARISON_PLAN.md)

- 作業開始時の GitHub main は `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。検証中に PR #208 の研究ノートだけが main に追加されたため、作業ブランチを `fcd7c6ea8abb4a8af75ff31e5a03b8c1395d56bc` に載せ替えた。設計原本は `d7ced359a38148e840d2bd5a629c54a223b7fd27`、作業ブランチは `codex/issue-222-experience-evaluator`。設計専用 worktree を保持した。
- オフライン CLI とテストを追加し、Native の既存 exporter テストで CLI を検証した。製品の生成・状態遷移・画面・記憶・会計・保存/承認契約と従来 reader に製品差分はない。関連は R29〜32、R34、NFR01、ADR0021、AC95〜100。要件の変更と依存追加は0件。新規コードは既存の MIT ライセンス下で、Python 標準ライブラリと既存 reader を使用する。
- t5 の停止変種は正常セットと同じ A の発話を残し、観測5・欠測7・明示沈黙0/5とした。根拠と修正は[未決事項の記録](../product/OPEN_ISSUES.md#2026-12-24-222-体験比較の受入文言と実行前の確認)を参照。

## 受入条件別の証拠

| 受入項目 | 合成検証の結果 |
| --- | --- |
| 追加設計1・暫定1。責務、規則版、入力・機会・分母・読取専用 | 集合/計画・公開範囲・試行窓・設定本文 SHA を照合。5軸、活動、旧8指標、機械規則の選択と、評定なし・失敗・判断不能・適用外を別々に確認。許容差や品質の合否は未確定。 |
| 追加設計2・暫定5。再評価、5軸独立、条件・反復、根拠抽出 | Aの場整合の候補5件は判定2・判断不能1・適用外2。Bでは世界活用の1件と過剰候補の窓1件を別軸に計上。A/Bの2反復で試行固有 ID、試行別分母、合計と範囲を確認。機械規則のみによる実行、5軸の単独選択、固定票の再実行を確認。 |
| 追加設計3。人との校正、読取専用 | 架空の固定期待票と意図的に変えた別票で、ラベル不一致・一方だけの機会・根拠一致を区別した。採点者2名による独立校正は未実施。入力・拒否前後の SHA、別出力、既存出力衝突、ハードリンク拒否、入力本文を実行しないことを確認。 |
| 全履歴1。1,000イベントを超える指定範囲 | 1,201件の全 ID・sequence・turn ID・ターン番号を比較。Python の固定試料と Native exporter の公開 JSONL で CLI を通過。Native の非公開イベントによる sequence の飛びを欠測に算入しない。 |
| 全履歴2・3、暫定4。未完・信頼境界 | 同一ターンの複数公開イベント、明示沈黙と行動の同居、Stop、Unknown、保存失敗、未開始、結果未確定、窓の切り出しを確認。順序逆転・重複 ID・確定ターンの終端欠落・別試行の根拠・設定版不一致は拒否。停止済み A の観測を B に補わず、正常比較の集計から外す。 |
| 活動1・2。開始・進行・完了・遷移 | Aの返却は到達＋別の住人による確認で閉鎖分母1、自然完了1。Bの引き出し調べは局所進展、休止後の再開、窓末尾継続を区別し、分母0で率 null。対象が曖昧な完了主張、放棄・中断、並行休息、終点なし、話題転換のみ、開始不明を確認。 |
| 暫定2・3・4・6、活動3。実環境と独立レビュー | 初回の準備案は日常ラウンジ／オリジナルのマイクラ肝試し、各100正常ターン×1、同一の3住人とローカル DeepSeek V4.1 Flash 1214。原版・配備と接続、送信/収集の同意、隔離と有限予算、期限/停止を確定する段階。実比較・独立レビュー・CI・外部反映は保留。 |

## 検証コマンド

| コマンド | 結果 |
| --- | --- |
| `python -B -m unittest scripts.tests.test_experience_evaluation scripts.tests.test_comparison_evaluation_result scripts.tests.test_selected_evaluation_result scripts.tests.test_local_evaluation_result scripts.tests.test_garden_result` | 27件成功（評価器16件、比較 v3・単一 v1/v2・固定 Garden の回帰11件）。主要な規則実装の前に Red を確認。 |
| `cargo test -j 4 -p mederium-desktop --lib --locked --offline comparison_export_captures_over_one_thousand_events_with_an_independent_reader -- --test-threads=1` | 1件成功。Native の合成 exporter から同一の公開バイト列を引き継いだ。 |
| `cargo test -j 4 -p mederium-desktop --lib --locked --offline local_evaluation -- --test-threads=2` | 28件成功、既定の ignored 2件。比較・単一・固定の入口を含む。 |
| `cargo test -j 4 --workspace --locked --offline -- --test-threads=2` | 574件成功、既定の ignored 28件。子プロセスが出した再掲4件を除外。 |
| `python -B scripts/check_product.py` | 成功。3 crate、サービス境界、IPC/CSP を確認。 |
| `python -B scripts/check_docs.py` | 377 Markdown のリンクと契約を確認。 |

Rust は `RUST_MIN_STACK=16777216` を指定し、単独の `CARGO_TARGET_DIR` にビルドした。ワークスペース回帰の開始後に main の文書更新を取り込み、載せ替え前後の製品・評価器・テストコードのバイト一致と、載せ替え後の Python・文書・製品境界の全検査成功を確認した。Windows の合成検証。WebView2 実機操作と他 OS は未検証。

## 固定原本と SHA-256

保持場所はローカルの `F:/project/mederium/target/issue-222-review-evidence-v1`。各ケースの `source/<comparisonId>` に集合原本、その兄弟試行ディレクトリに試行ヘッダー・結果・公開イベント原本を置いた。各ケースの `report` に評価出力がある。全82ファイルの照合と、正常ケースの JSON／Markdown 2ファイルのバイト一致を確認した。全ファイルの相対パスと SHA-256 は同じ場所の `SHA256SUMS.txt`（`bd7355fcba27c194220036c6fc2fb1417486c78474cb17349077bb6962c98c23`）で確認できる。

| 原本または出力 | ファイルの SHA-256 |
| --- | --- |
| `normal/source/c79c975b-5c2c-5a43-8712-da0a07123070/comparison-started.json` | `80b7a9cc8dab64b2d360bf97f1ca10a2417c791943ac96dbcde0597642f77232` |
| 同じ集合の `comparison-result.json` | `000cdea9e586850d6c4199a93728d74a804f6a8788f3b99c2e1d9113032b5f08` |
| `normal/request.json` | `595ed596bd0d71ea19e49f8d4d8856692c2549671a64cd74f4f41a347a75914b` |
| `normal/settings.json` | `0bdfa43d540d37f8baa9b5e1160e79f4e1302251f60d43cfdbf080b4b930dfd4` |
| `normal/ballot.json` | `55ec15ac2507be4de0a6850db235d86656cc412eb4ecd54fd4ba9d69e7f3cab6` |
| `normal/calibration.json` | `1802dca7cae945e127decb5abe42c1d633ed1e8c90af31fdbbf0db8c54db44ea` |
| `normal/report/report.json` | `cb328b932fd44df2b1254f43a7e8971c6536717f7618aa5864dd77c67e5e80ee` |
| `1201/report/report.json` | `330a01f2679556999dc88e32340efe1ec6574c3d41bb0db1ec5772ac1119a797` |

入力形式逸脱・保存先衝突・出力隔離を実装者が確認した。評価 CLI の経路は公開ファイルの読み取りと出力だけを使う。プロンプト・鍵・DB・会計・住人状態への入口や外部接続は提供しない。合成検証で実 LLM・707e・有料 API・実利用 DB・実観察成果物を使った回数は0。実運用での許諾、意味判定の評価者間一致、実モデルの品質は未確認。評価結果の公開や実比較の開始承認は別工程。

## 独立レビュー指摘の修正

2026-12-24 JST。独立レビューの修正対象は候補 `799830f5c0a68bfcfa6fb3457b677ee3d5e6f274` の必須2件。取得済みの `origin/main` は `6369824d93156600164c077032c711d660f8d9ea`。PR #219 の更新は Windows のアプリアイコン、ビルドスクリプト、起動検査の4ファイルで、評価器と共通 reader の差分はない。同基点へ載せ替えて確認した。ネットワークを使うリモート照会は省いた。

| 受入項目 | 修正と証拠 |
| --- | --- |
| 追加設計1・2、暫定1・5。過剰適応の根拠範囲と比較集計 | 1–10窓に t11、11–12窓に t10を同じ試行の根拠として混ぜた合成票を両方向で検証。修正前は採点され、修正後は当該試行の過剰適応だけが `ExperienceWindowVoteInvalid` で失敗する。両条件の過剰適応の集約・差は出ず、世界整合と沈黙の集計は成立する。窓の端のターンを証拠とする正常票は採点できる。 |
| 追加設計3、全履歴2・3。出力先の事前確認と読み取り専用境界 | UNC、デバイス・拡張パスは字句検査で拒否する。ドライブ種別と親ディレクトリ列の確認を出力名の存在確認・入力読込より前に行う。ネットワークドライブは `GetDriveTypeW` を `DRIVE_REMOTE` にするモックで、`CreateFileW` が呼ばれないことを確認。存在しない親・不適合な親のモックも、出力名の確認をせず拒否した。既存出力と原本が保全される回帰も通過した。 |
| 全履歴1、暫定4・5、活動2。正常ケース・部分試行・全履歴 | 固定8ケースの82ファイルを再照合。全原本、全 Markdown、JSON の採点・状態・照合結果は初回候補と一致し、JSON で変わったのは修正した2ソースの SHA-256。正常ケースを別出力先に再実行し JSON と Markdown のバイトが一致。Native exporter から CLI へ渡す1,201件の全 ID・順序・ターン対応も再確認した。 |

新規4テストは修正前に失敗し（サブケース9件）、修正後に成功した。評価 CLI、比較 v3、単一 v1/v2、固定 Garden は同じ Python コマンドで31件成功。取得済み最新 main 上で Native の `cargo test -j 4 -p mederium-desktop --lib --locked --offline local_evaluation -- --test-threads=2` で28件成功、既定の除外2件。1,201件テストを含む。文書377件の検査と製品境界検査も成功。依存・要件 ID の変更なし。

修正後の原本と出力は `F:/project/mederium/target/issue-222-review-evidence-v2`。全82ファイルの `SHA256SUMS.txt` 自体の SHA-256 は `f76b9650077fbbddb8d011d6322125656d5474a313805cbcc797f2e73275e196`。正常レポートの SHA-256 は `a819f32af246d12502149930fa1c7baaea387786c5322c806066314f2247d7dc`、1,201件レポートは `c4b8f2f1300df5cc605d941510b79c8c79555991df1a4cd5d2e2d151fd03e086`。

外部通信、実利用DB、実 LLM の利用は0件。ネットワークドライブへの実接続、実モデルでの比較、評価者による独立校正、修正後の独立再レビューは未実施。Rust ワークスペース全体の574件は初回候補の記録であり、今回の更新基点では上記 Native 評価範囲を再実行した。
