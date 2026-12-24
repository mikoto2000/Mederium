
# 評価の途中再開　独立実装の引継ぎ

2026-12-25 JST。[Issue #254](https://github.com/mikoto2000/Mederium/issues/254) のうち、照合済みの状態から行う判定と履歴・確認画面を実装した。実装基点は `21a5e2340a25aaa7f292416f4b6096ed3b239a4a`。設計は #254 の `a53b97cdb46a0e5d16e2345f228c92ed38a459fb`（tree `66a8e4494f4770eda47dbb49145bef895ff40369`）と [#253](https://github.com/mikoto2000/Mederium/issues/253) の `7f4dbc2d659ce38570e7be8a61a9fc58c892d433` を照合した。準備の持続力・記憶特性と通常・圧縮記憶整理を共有の対象とする。

## 実装と接続点

- [再開判定](../../crates/mederium-desktop/src/local_evaluation/resume.rs) は、照合済みの試行を入力とする。正常な Native 行を数え、裏付けのある異常・中断行を Native の連番に含める。目標到達後の追加行は不整合。正常確定前は最初の未開始が証明された準備ステップ、または準備後の次の Native ターンを選ぶ。目標到達時は確定済み記録の公開を選ぶ。
- 比較判定は凍結済みの順序の最初の未完了スロットを選び、引渡し済み子の元の検証済み参照を返す。子と親の両期限・残り枠を新規生成に適用する。期限内の引渡しが証明された子から親の不足参照を補う操作と、子の公開を確定する操作はそれぞれ単独の操作として返る。後続スロットの開始には改めて親子の証拠を照合する。
- [履歴と確認の表示](../../ui/src/EvaluationResumeControls.tsx) はサービスが渡すページ、進捗、停止理由、送信先、費用確認、残り枠・期限を用いる。実行の確認にはサービスが発行する照合値を渡す。サービス側で照合値が変わると費用確認を取り直す。開始と公開確定は別のコールバック入力で、履歴表示・ページ移動・確認閲覧・取消からは実行操作を発行しない。

`TrialCheckpoint` に渡す前に、評価 DB の同一性、凍結計画、Native 確定と公開 prefix の一致、通信終端と結果・報告 usage・口座別精算、記憶保全を共有の証拠から照合する。`Preparation::NextUnstarted` は正規順序で先行準備が済み、当該ステップに開始証拠がない場合に使う。時計の入力は時計ガードと耐久高水位で検証した現在 UTC のミリ秒。枠の真偽は、次の仕事に適用する一次・用途・累計・トークン配分を共有側で確認した結果を使う。比較は親と子の ID・スロット・原計画と世代を照合してから、凍結順の入力を作る。引渡し済み参照を組み立てる際は目標、usage・全精算、公開再読取、DB 解放、停止と期限内の証拠が必要。

## 合成検証

対象の実装コミットは `58ce163`、`643d404`、`18f1262`、`cb69400`。Rust は単一と比較それぞれで失敗を確認してから実装し、目標到達後の余分な Native 行についても個別の Red を確認した。UI は HTML fixture のみの状態で3件の失敗を確認してから表示・操作を実装した。

| 検証 | 結果 | 関連する受け入れ条件 |
| --- | --- | --- |
| [Rust 合成 fixture](../../crates/mederium-desktop/tests/support/selected_evaluation_resume.rs) を Rust 2021・`-D warnings` 付きの `rustc --test` でコンパイルして実行 | 15件成功。Native #1・#3 の正常確定と中断 #2、準備の継続、目標後の公開、残量と期限、拒否理由、A1 → B1 → A2 → B2、先行参照 | #254 AC-1・AC-2 の純粋判定 |
| [Playwright の独立 fixture](../../ui/tests/e2e/evaluation-resume.spec.mjs) | 3件成功。履歴・ページ移動・取消、費用確認付きの明示再開、未報告 usage・完了表示、公開確定 | #254 AC-1・AC-2 の操作境界 |
| `npm test`、`npm run build` | 既存 UI 62件、TypeScript と製品 UI ビルド成功 | #254 AC-3 の既存 UI 回帰 |
| `python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'` | 既存形式 reader・評価器25件成功 | #254 AC-3 の既存形式回帰 |
| `python -B scripts/check_docs.py`、`python -B scripts/check_product.py`、Git 差分チェック | 成功 | 要件記載と既存の製品構造 |

元ログは専用 worktree の `.workflow-state/issue-254-resume/`。Rust の合成入口は `crates/mederium-desktop/tests/selected_evaluation_resume.rs`。共有部の合同試験と重複するビルドを避けるため、今回はこの入口を `rustc` で直接実行した。

関連は [R29〜31、R33、R35、R36、R39・R40、R44](../product/REQUIREMENTS.md) と [AC128〜131](../quality/ACCEPTANCE_CRITERIA.md)、#224 AC-01〜07、#221 AC-01〜08、#230 AC1〜4。製品要件の採番と IMP-067・IMP-099 の状態は現行どおり。

## 接続・合同検証で残る作業

#253 の v4・永続受付・絶対期限・正常確定／終端の共有インターフェースを確認後、隔離 DB の再開 open と復旧照合、ロック下の再確認、新セグメントと世代発行、親子の参照と reader、アプリケーションサービス／Tauri IPC／履歴 UI を接続する。プロセス停止と再起動を使う合同 Native 試験で、最終確定・公開間、未確定精算、準備、記憶、比較引渡し、競合時の原本保全を検証する。既存の通常観察・管理下評価・権限の Native 回帰、再開手順、独立レビュー、CI はその段階で実施する。

先行差分の自己確認では、純粋判定にファイル・DB・ネットワークの副作用がなく、UI に Tauri 呼出し・データの生ログ表示・接続資格情報の項目がないことを確認した。再開時の本番ロック、実行直前の再検証、DB での Unknown・予約・元記憶の保持、v4 の情報境界は合同検証対象。依存追加・ライセンス変更は0件。実利用データ・実LLM・707e・有料API・#243 の評価実行は0件。独立レビュー前のローカル作業として、専用 worktree とコミットを保全する。
