# #268 自動評価の定義本文と保存境界

2026-12-27 JST。基点は GitHub の `main` と照合した `e09ec5ba885cee7c14ed48082eb03c5aedcbd1b7`。利用者が選んだ方針は、#243 に向けて上限を見直し、同じ定義を原文のまま比較に使うこと。以下の数値、エラーの表示、互換方式は実装前の提案。関連する製品契約は [R42](../product/REQUIREMENTS.md#r42-設定本文の保存とモデル容量imp-059)、[AC123](../quality/ACCEPTANCE_CRITERIA.md#ac123-長い定義と容量超過r42--imp-059)、[IMP-059](../product/IMPROVEMENT_BACKLOG.md#imp-059)。[Issue #268](https://github.com/mikoto2000/Mederium/issues/268)

## 現行契約の照合

| 経路 | 実際の上限と単位 | 根拠 |
| --- | --- | --- |
| 通常版の登録・保存・編集 | WORLD、PLACE、SOUL とも本文固有の文字数・バイト数上限なし。空本文を含め受け付ける。名前は空白のみ不可、100 Unicode スカラー値まで。登録済み WORLD／SOUL は停止中訂正、PLACE は許可された通常の編集を使う。 | `ResourceEditors.tsx`、`catalog.rs::normalize_world/place/agent`、ドメイン `configuration.rs::Definition::validate`、`generation2/management.rs`、SQLite の JSON データ列。[登録・訂正](../design/IMMUTABLE_DEFINITIONS.md) |
| 通常版の推論 | 本文ごとの上限なし。持続力・記憶特性は本人 SOUL、判断・発話は用途別に WORLD・PLACE・本人 SOUL と文脈を組み立てる。出力枠込みのモデル文脈をトークンで、エスケープ後の個別リクエストをバイトで検査する。通常送信の JSON 保護枠は 1 MiB。モデルと用途により、保存できても送信できない。 | `resource_payload.rs`、`resource_binding.rs`、`responses_payload.rs`、`transport.rs`。[送信境界](../design/IMMUTABLE_DEFINITIONS.md#r42-の送信境界) |
| 製品のファイル境界 | ワールドセット v1 の WORLD・PLACE・SOUL は各 1 MiB の実バイト。住人定義 ZIP の SOUL も 1 MiB。いずれも梱包・入出力の制約。 | `world_set.rs::BODY_LIMIT`、`resident_portability/archive.rs::validate_definition`。[ワールドセット v1](../design/WORLD_PACKAGE_TRANSFER.md) |
| 通常版の単一 Fresh 入力・プレビュー・開始 | 登録済みの世界・場・住人を ID で選択し、DB から読み込む。本文個別の上限なし。各原文を含む計画全体がコンパクト JSON で 120 KiB 以下。開始時にも計画を組み直して承認を照合。 | `local_evaluation/selected_plan.rs::Frozen::read_in`、`selected.rs` |
| 通常版の比較入力・プレビュー・開始 | UI の各本文の `maxLength=16384` は UTF-16 コード単位。登録済み定義からコピーする操作は draft へ直接格納する。Native の `TextDefinition::validate` は各本文を 16,384 UTF-8 バイト以下かつ空白のみ不可とする。2条件の WORLD・PLACE と共有3人の SOUL の計7本文を含む計画全体もコンパクト JSON で 120 KiB 以下。プレビューと開始は共通の `Comparison::read`。 | `ComparisonEvaluationControls.tsx`、`local_evaluation/multi.rs` |
| 成果物の書出し・再読込 | 単一は `selected-started.json` と各 `selected-result*.json` に計画・原文を含む。比較は親の `comparison-started.json` と各 `comparison-result*.json` に計画・原文を含み、子は計画ハッシュ・条件・住人キー等で参照する。比較親は 128 KiB、v4 の selected 結果は 2 MiB。書出しはコンパクト JSON と末尾 LF を含むバイト数。比較の初回・再開後の公開物は書出し後に照合する。 | `local_evaluation_storage.rs`、`local_evaluation/multi_result.rs`、`selected.rs`、`multi.rs` |
| 保存一覧・単一再開 | `selected_resume.rs` は started を 128 KiB、v4 の selected 結果を 2 MiB で読取。単一再開は原本 DB から現在の計画を再構成し、保存計画・binding と照合するので 120 KiB の計画検査も再適用。保存一覧は単一と比較の両方を読む。 | `local_evaluation/selected_resume.rs` |
| 比較再開 | 親 started、初回結果・各世代結果を 128 KiB で読み、保存済み選択を `Comparison::read` に戻すため 16 KiB・120 KiB が再適用される。比較子の started は 128 KiB、v4 子結果は 2 MiB。世代の意図ファイルは 4 KiB。 | `local_evaluation/comparison_resume.rs`、`selected_resume.rs`。[途中再開の設計](RESUME_DESIGN.md) |
| 独立 CLI・体験評価 | `comparison_result` は比較親を 128 KiB で読み、本文ごとに UTF-8 16 KiB を再検査。比較子は started 128 KiB、v4 結果 2 MiB。 `selected_result` は単一 started 128 KiB、v4 結果 2 MiB。単一本文の個別バイト検査はなく、reader は空文字を拒否するため空本文を許す登録・Native 計画と既存の差がある。 `experience` は比較 reader に加え親 started の事前読取にも 128 KiB を使う。 | `scripts/evaluation/{comparison_result,selected_result,experience}.py` |
| 固定合成・管理下 worker | 通常版の選択評価とは別の入口。オフライン等の worker 定義は専用の入力契約（空白・制御文字・秘密様文字列、固定 ID 等）を持ち、JSONL 1 MiB／行。research seed の 512 KiB は包絡全体。固定 Garden v1 の素材も別契約。 | `experiment/mod.rs`、`experiment/research_seed.rs`、`scripts/experiment_harness/core.py`。[管理下評価](MANAGED_EVALUATION.md) |

16 KiB の本文検査だけを変えると、複数の長い本文、二条件で共有する WORLD／PLACE の複製、JSON のエスケープで 120／128 KiB の検査に当たる。逆に reader 全般のファイル上限だけを変えても、UI・Native・再開の個別制限が残る。

## 提案する有限上限

| 対象 | 上限（等号を含む） | 適用 |
| --- | --- | --- |
| 評価の WORLD・PLACE・SOUL | 各 1,048,576 UTF-8 バイト（1 MiB） | 通常版の単一 Fresh・比較の計画検査、再開時の復元、対応する v4 reader。製品の登録・編集・SQLite には適用しない。 |
| 原文を含む計画 | コンパクト JSON 8,388,608 バイト（8 MiB） | 単一・比較のプレビュー／開始・再開および独立 reader。計画そのものを既存の直列化規則で測る。 |
| 原文を含む started・比較親 result／各世代 result | 8 MiB + 8 KiB（8,396,800 バイト） | 物理ファイルの UTF-8 JSON と末尾 LF。8 KiB は現行の計画と文書の差を引き継ぐ。4試行、メタデータ最大値、世代付き親結果で余白を検証。 |
| 原文を含む単一 v4 result／各世代 result | 8 MiB + 8 KiB + 2 MiB（10,493,952 バイト） | 物理ファイルの読み書き。併せて計画以外の結果検証用サイズを 2 MiB 以内に保ち、上乗せ分を本文のために使用。 |
| 本文を持たない比較子・世代意図・イベント等 | 現在の用途別の枠 | 比較子 started 128 KiB、v4 子 result 2 MiB、世代意図 4 KiB、公開イベントの 4,096件・8 MiB など。 |

1 MiB は製品の既存の可搬本文境界と同じで、現行の 1 MiB 送信保護枠に収まる本文を個別サイズだけで落とさない。比較の計画には最大7本文が別スロットで入るため、通常の UTF-8 本文を全スロットに持てる 7 MiB に、メタデータとエスケープの余裕を足して 8 MiB とする。たとえば 7本文を各 1 MiB の引用符だけで構成すると、JSON は本文部だけで 14 MiB になり計画枠で拒否される。本文枠、計画枠、通信枠は独立して満たす必要がある。本文・計画の超過理由を区別し、計測したバイト数と上限を表示する。本文を短縮・置換して継続せず、プレビューと開始で同じ判定を行い、超過時は新規試行作成・外部送信へ進まない。

- Native 側で定義・計画・文書の枠を用途別の共通定義に集約する。Python は同じバイト値を使い、同じ境界 fixture を両側で検査する。 `experience` の事前読取も親の専用 reader を再利用する。CI で 1 バイト差と拡張対象の漏れを検出する。
- UI は本文の `maxLength` を外し、妥当な Unicode の UTF-8 バイト数を表示して超過を案内する。Native が最終判定を持つ。既存定義をコピーした場合は元の値を state から渡し、textarea から取り直さない。貼付経路も CRLF／CR・末尾空白を保持できることを確認する。ブラウザの textarea 正規化より前の貼付文字列を捕捉して保持するか、既存定義からコピーする導線で原文一致を実証する。手入力の改行規則と、既存原文のコピーの扱いを区別する。
- 計画の上限は、確認値計算・試行領域作成より前に検査する。Native 側で定義に到達した後は、本文の長さを測る前の追加 clone や巨大な直列化を避ける。JSON は上限付き出力先へ直列化して早期終了できる。単一 DB 読込で余分な DTO 項目を複製しない。IPC は既存のデコード経路を使うため、入力のデコード前に有効な境界があるか、通常版で最大サイズの応答・開始が実際に通るかを実装時に確認する。
- 保存は初回・再開とも公開前に物理サイズを確認し、既存の原子的公開・読戻し・digest を使う。読取には pin と上限付き I/O を使い、旧版や小さい文書を広い枠に一律変更しない。形式判定までに広い枠が必要な親・単一文書は、判定後に旧版の物理上限も照合する。世代を順に照合して直前と現在の文書だけを保持する。大きな原文が最大64世代で繰り返される場合のディスク量と走査時間、一覧を複数表示するときのメモリ量を実測する。親 64世代だけでも約 512 MiB の上限規模になるため、プロセス内に全世代を展開しない。
- 条件 A/B の差分宣言、共有住人の識別子と重複拒否、比較の非空本文、所属・revision、承認・経路・用途別送信、予算・期限、Unknown・精算、公開範囲を維持する。UTF-8 不正・孤立サロゲートは拒否し、エラーに原文や秘密を出さない。単一 reader の既存空文字差はこのサイズ変更では拡大せず、別の互換判断として記録する。

## 互換性と原文の証拠

計画・成果物の構造はそのままにし、同じ v4 内で上限を拡張する。選択形式 v1、計画ハッシュ、開始・結果の照合値、子参照、再開世代・連鎖、DB schema は従来の規則で扱う。既存のハッシュを再計算して書き換える移行は不要。従来上限で受理された比較 v1／子 v3、単一 v1／v2、従来 v4 を新 reader で読めることを確認する。再開に必要な binding がある v4 は、旧作成物でも現在の再開資格を満たせば再開できる。古いアプリ・reader は拡張範囲の新成果物を拒否する場合があるため、新成果物の読取には更新済み版が必要と手順に記載する。旧版での再開や再生成を互換策に使わない。

元の UTF-8 バイト列に SHA-256 を取り、Fake で観測した所定の入力セクション、隔離 DB の各原文、公開計画を JSON デコードした本文、reader の出力を原文とバイトでも比較する。SOUL を A/B で同一とし、世界・場は宣言された差分だけを許す。送信 JSON 全体のハッシュは、文脈とエスケープが入るため本文の証拠に代用しない。再開では元公開ファイル・開始時照合値の不変性、既発行 prefix の保持、追加世代と A/B 子の照合を別途確認する。内容のログ出力や本文ハッシュフィールドの追加は不要。

## 受入条件ごとの検証計画

| #268 の受入条件 | 合成検証と合否 |
| --- | --- |
| 1. 上限・単位・設計根拠 | R42／AC123 と上表をレビュー。各枠の適用点を UI、IPC、Rust、Python、ファイル別に確認。製品の登録・保存・再読込を Fake または通信なしで走らせ、評価枠超過の原文でも製品側が保存し、モデル容量超過のときは既存理由で送信しないことを確認。 |
| 2. 37,142 バイトを単一／比較で無改変 | 新規の合成世界・場・3人を用意。37,142 バイトの一人を、単一の選択と比較の既存定義コピー操作で選ぶ。プレビュー・承認・開始を通常 IPC と Fake の組合せで実行。A/B の隔離 DB・準備・判断・発話の所定の範囲、原文を持つ成果物、単一／比較 reader と体験 CLI で前節の一致を確認。Fake のモデル文脈は R42 の既存式で十分な値を選び、通信枠は維持する。 |
| 3. 境界・多バイト・不正・再開 | 三種類それぞれの本文枠、計画枠、文書枠で上限−1／上限／上限＋1。ASCII、日本語、補助文字、結合文字、CRLF・末尾空白、引用符・バックスラッシュ等の JSON 増分を使い、UTF-16 と UTF-8 を区別する。空白のみの比較本文、UTF-8 不正、孤立サロゲート、不正形状・差分・住人キー、本文1バイト改変、読取上限超過は拒否。120 KiB 超のプレビューおよび 128 KiB 超の親・単一文書も実際に作って照合。A の確定途中で停止し、再開して A 完了→B を確認。子完了後・親公開前の中断も試し、照合のみで補完する場合は送信ゼロ。Unknown、期限、改変された計画・前世代等は再開・次試行を拒否。旧 v4 の途中結果と過去 reader fixture を更新前のバイトで再検証。 |
| 4. 独立レビュー・通常 CI・main 統合 | 実装許可後、通常入口の Mock IPC／UI、Rust Native Fake、独立 Python CLI、既存 R42・再開・管理下評価の回帰を通す。独立レビューで最大サイズ、読み書き境界、旧版、送信安全契約、原文一致を確認。対象 SHA の通常 CI と通常マージ後の main 回帰が揃ってから #243 の開始前準備へ戻す。 |

新規依存の提案はない。実装時の確認対象は既存の Rust/Serde、Python 標準ライブラリ、Windows のファイル境界と Fake。実データ、実 LLM、#243 の実試行は今回の検証資料に入れない。

## この設計作業での検証

Windows／Python 3.12.10。既存の v4 比較 fixture を一時領域に生成し、本文と定義・計画・子結果参照の digest を整合させ、実際の `python -B -m scripts.evaluation.comparison_result` を実行した。本文は U+3042 の反復と残余分の ASCII `x`。下記の物理サイズはいずれも従来の 128 KiB 未満。

| UTF-8 本文バイト | 開始ファイルのバイト | CLI 結果 |
| ---: | ---: | --- |
| 16,384 | 19,205 | 終了 0 |
| 16,385 | 19,206 | 終了 3、`SelectedEvaluationResultInvalid` |
| 37,142 | 39,963 | 終了 3、`SelectedEvaluationResultInvalid` |

37,142 バイトの合成本文の SHA-256 は `4c0954277289f766391ed2cac91d59ae79f638f69bdef4af5817f196d5fee9eb`。同じ本文を含む合成の単一 v4 成果物（開始ファイル 38,631 バイト）では、`python -B -m scripts.evaluation.selected_result` が終了 0 を返し、出力の本文 UTF-8 バイト列と SHA-256 は一致した。単一 reader のサイズ域と比較 reader の本文制限の差を確認した。

比較・単一 reader の既存 unittest は11件成功。固定 SHA の既存 Rust テストは、比較の差分・住人キーの検証、Native Fake の比較 Fresh と比較再開、Native Fake の単一再開の4件が成功した。非同期の3件は Windows のテストスレッドのスタックを 32 MiB に設定して再実行した。合成 reader の fixture には一時領域を指定した。

提案変更後の通過、37,142 バイトの Native 評価・UI、最大世代の資源測定、独立レビュー、通常 CI と main 統合は未実施。
