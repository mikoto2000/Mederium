# #163 観察をはじめる準備の検証記録

- 対象は R08/R16/R17/NFR02、AC46/AC111/AC112、IMP-017。
- 基点は #199 統合済みの main `8dc2fa1e5578872c38d1d9709f477f9823f9709e`。作業ブランチは `codex/issue-163-onboarding`。
- 初回実装・テストの最終コミットは `024dbef0f99a55d46834b9c94577a5da8e0f31b2`。
- 独立コードレビュー前のローカル検証。push、PR 作成、main 統合は独立レビュー後の工程。

## 操作比較

| 合成入力 | 変更前 | 変更後 |
| --- | --- | --- |
| 接続先なし | 箱庭の不足一覧から設定へ移動し、設定画面で接続先追加を選ぶ。保存後、箱庭に戻っても対象モデルの登録ボタンは設定内で探す。 | 準備から接続先追加を開く。保存後に次のモデル登録を選ぶ。準備とフォーム間のタブ切替は0回。 |
| 有効なモデルと世界なし | 世界の登録と接続先の確認が別々に並ぶ。モデルが現在の設定で使えるかは設定を照合する。 | モデルの準備状態を同じ画面で表示し、サンプルまたは自作の世界を開く。Fake のサンプル経路で接続先・モデルの再入力と送信は0件。 |
| 同名モデル・設定変更 | 準備画面上の既存の応答確認一覧や設定カードから送信先を見て選ぶ。 | モデルごとの不足と接続先を並べ、対象の確認を直接開く。受理と反映のリビジョンが異なると反映待ちを表示する。 |

変更前の操作数は基点の画面構成から数えた。変更後はテスト操作を記録した。利用者の迷った回数や体験時間は計測していない。

## 安全性の自己確認

読み取りの準備表示は Native のモデル契約・承認経路・資格情報の状態・接続保留と開始前判定を使う。準備を読む処理は秘密の読み取り、送信予約、dispatch claim を行わない。React の直接表示からは既存フォームと確認ダイアログを開き、送信承認・精算・再送・開始のコマンドは従来の境界で検証する。保存後の再読込を再試行する際は読み取りだけを行う。依存・ライセンス・IPC コマンド追加なし。

## 実行結果

| コマンド | 結果 |
| --- | --- |
| `$env:MEDERIUM_PLAYWRIGHT_CHANNEL='chrome'; npm run test:resources-e2e` | 23件成功。500px・1182pxの既存5タブ・復旧・観察回帰、空の状態、保存拒否時の入力維持、読取失敗時の再読込、取消とフォーカス、登録済みモデル、同名モデル、変更反映待ち、混在参加者、予算待ち、開始不可時の入口。 |
| `npm test` | 55件成功。 |
| `npm run build`、`npm run format:check`、`cargo fmt --all -- --check`、`git diff --check` | 成功。 |
| `$env:RUST_MIN_STACK='8388608'; cargo test --workspace --locked` | 542件成功、既定の ignored 25件。Fake の記憶特性評価・精算・容量適用を経た隔離DBを再起動して評価済み状態と単回実行を確認。 |
| `$env:RUST_MIN_STACK='8388608'; cargo test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked` | 通常 IPC を含む300件成功、既定の ignored 26件。 |
| `python scripts/check_docs.py`、`python scripts/check_product.py`、`python scripts/test_tauri_startup.py` | 成功。起動時保存先検査は3件。 |
| `cargo run -p mederium-desktop --features app-shell,custom-protocol --locked` | Windows WebView2 の通常入口を専用開発保存先で起動。520pxでキーボードから接続先設定を開き、モデルの上限エラー、確認の取消、合成の接続先・モデルと自作世界・場の保存を確認。再起動後は観察から準備に戻り、合成世界をサンプルで作り直して既存モデルを再利用し、世界予算を保存。通常終了前の隔離DBで住人3人、dispatch claim 0件、resource execution 0件、run intent 0を確認。 |

TDD の最初の Red は空の箱庭に共通準備がないことによる失敗。Windows 実機で開始不可時の観察側入口が表示されないことを再発見し、Playwright で再現してから修正。最終の Playwright 全件と WebView2 で確認した。Windows の既定スタックで既存500ターンfixtureにスタックオーバーフローが出たため、再実行には既存 CI の `RUST_MIN_STACK=8388608` を指定した。

## 初回実装の確認範囲と残件

Playwright は通常の ResourceApp と Tauri adapter に合成サービスを渡す。Native の Fake と隔離DBで評価・精算・Unknown・観察の既存回帰を確認した。実機では専用開発保存先を使用した。WebView2 の一連の操作に Fake の評価送信・精算・観察開始を組み込む試験は未実施。外部接続先、実キー、実利用、Windows 以外、利用者の操作時間は未検証。独立レビュー、main 統合、統合後の回帰は保留。

認証済み `gh issue view 163 --json projectItems,labels` で所属 Project 項目・Issue ラベルは0件。認証済み `gh label list` で進捗相当のリポジトリラベルは0件。アカウントの Project 一覧はトークンに `read:project` がなく照会できなかった。

## 独立レビューの指摘対応

2026-12-20。レビュー対象は `8dc2fa1e5578872c38d1d9709f477f9823f9709e` から `9231441b2a876321c463a37373240febf3444cc8`。作業中に #200 が統合されたため、専用ブランチを最新 main `3ebfc2ba69e4e848fe76eb4b309e3bcb9b5dfcde` へローカルでリベースした。修正の Native コミットは `0e60175faba2defe8f36eea534056ad32d65a08a`、最終コードとテストのコミットは `d93bc889e751832911bac3326df735b1548f44ff`。リベース前の検証対象 `14ada3806829279dc8bef984c1f4e93e3a569363` との比較で、Rust・UI・依存ロック・Playwright 設定・保存先テストのファイル差分は0件。

| 指摘 | 変更と合成回帰 |
| --- | --- |
| P1 精算先 | 開始ガードと同じ条件で Native が現在の世界の精算対象IDを返す。住人評価には評価実行IDを使う。対象が古い履歴に埋もれても復旧画面へ返す。過去の Unknown と別住人の精算を混在させ、世界と住人のボタンが各々の精算を開くこと、表示だけでは書き込まないことを確認した。 |
| P2 応答確認の再読込 | 確認取得と snapshot 読込の結果を区別する。読込失敗では取得済みの上限を保持し、有効な確認IDが最新の Native snapshot にある間だけ承認操作を表示する。確認の取得は1回、承認前送信は0回。失効後は確認を作り直す案内を表示した。 |
| P2 モデル改訂 | 編集開始時の改訂を保持する。変更反映時も出典等の入力を保持し、競合中の保存を止める。利用者が最新の接続先・モデル・上限を再確認した後、保持した入力を最新の改訂で保存する。 |
| P2 招待の適用待ち | 受理済みの招待と適用済みの参加を照合する。受理済みの期間は「招待済み・参加の反映待ち」を表示し、招待を重ねない。適用後に表示が更新される。 |

4件の個別テストは変更前にすべて失敗し、変更後に成功した。Native 側は精算前の台帳から現在世界・住人の実行IDと対象の精算状態を照合し、有効な応答確認IDと承認後の無効化を既存の隔離試験に追加した。[Playwright 回帰](../../../ui/tests/e2e/resource-app.spec.mjs)。

### Windows WebView2 の合成通し試験

`npm run tauri dev` で専用 worktree の開発用アプリを起動し、ループバック上の通常 React 画面に合成サービスを渡した。[共通操作シナリオ](../../../ui/tests/e2e/preparation-journey.mjs)。

1. 応答確認を取得し、直後の snapshot 読込を失敗させた。再読込後、取得済みの上限と承認操作を確認した。
2. 応答確認の承認・実行、持続力評価、記憶特性評価、招待を個別に操作した。
3. 観察画面で開始と停止を個別に操作した。各操作の前には対応コマンドが呼ばれていないことを確認した。

WebView2 の外部リクエストは0件。専用開発 DB を読み取り、dispatch claim 0件、resource execution 0件、run intent 0を確認してアプリを通常終了した。上記の WebView2 経路における応答、評価と開始・停止の実行先は合成サービス。Native の台帳と実行境界は隔離 Rust 回帰で検証した。

### 再検証コマンド

| コマンド | 結果 |
| --- | --- |
| `$env:MEDERIUM_PLAYWRIGHT_CHANNEL='chrome'; npm run test:resources-e2e` | 28件成功。個別回帰4件と合成通し1件を追加。 |
| `npm test`、`npm run build`、`npm run format:check` | UI 55件成功。ビルド・整形は成功。 |
| `$env:RUST_MIN_STACK='8388608'; cargo test --workspace --locked` | 542件成功、既定の ignored 25件。 |
| `$env:RUST_MIN_STACK='8388608'; cargo test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked` | 300件成功、既定の ignored 26件。 |
| `python scripts/test_tauri_startup.py`、`cargo fmt --all -- --check` | 起動時の保存先テスト3件と Rust 整形の確認に成功。 |
| `python scripts/check_docs.py`、`python scripts/check_product.py`、`git diff --check` | 成功。 |

### 残件

独立再レビュー、main 統合と統合後回帰。実 API・実キーを使った WebView2 での実行、Windows 以外、利用者の理解度・操作時間は未検証。製品 DB、707e、実データを使う運用上のクリーンスタートは今回の対象外。

## 再レビューの追加指摘: 応答確認に必要な世界

2026-12-20。独立再確認で前回4件は通過。追加の P2 は、世界が未作成でも既存モデルの応答確認を案内していたこと。Native の `prepare_resource_probe` は現在の世界IDを必要とする。

- レビュー対象 `89b66268956a97901225471daf7aa1816d603355`。修正とテスト `d95126c0014476755fbe2b62a66d7de190ff2342`。基点の GitHub main `3ebfc2ba69e4e848fe76eb4b309e3bcb9b5dfcde`。
- Red は、世界未作成の合成スナップショットで「次の1手」に世界登録が表示されず、応答確認が案内されたことで再現した。修正後は準備と設定の両方から、世界の登録が適用されるまで応答確認の操作を除いた。サンプル・自作の世界登録を選べる。
- Green は、サンプル保存の受理と適用を分けた Fake で確認した。受理後の反映待ちでは確認を開けず、新しい適用済みスナップショットを受け取ると既存モデルの確認が次の操作になる。明示して確認を開き、上限を確認するまでのコマンドは `sample_definitions`、`load_samples`、対象ID付きの `review_connection_probe` の各1回。承認と送信は0回。
- `$env:MEDERIUM_PLAYWRIGHT_CHANNEL='chrome'; npm run test:resources-e2e -- -g 'requires a saved and applied world'` は修正前に対象の案内で失敗し、修正後に1件成功。全件の `npm run test:resources-e2e` は29件、`npm test` は55件成功。`npm run build`、`npm run format:check`、`python scripts/check_docs.py`、`python scripts/check_product.py`、`git diff --check` は成功。
- 今回は React と合成テストの差分。Native の実行・承認の契約は既存の入口を使う。今回の差分で Windows WebView2、Rust 全件は再実行していない。独立再レビューを待つ。
