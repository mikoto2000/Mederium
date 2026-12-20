# #163 観察をはじめる準備の検証記録

- 対象は R08/R16/R17/NFR02、AC46/AC111/AC112、IMP-017。
- 基点は #199 統合済みの main `8dc2fa1e5578872c38d1d9709f477f9823f9709e`。作業ブランチは `codex/issue-163-onboarding`。
- 実装・テストの最終コミットは `024dbef0f99a55d46834b9c94577a5da8e0f31b2`。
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

## 確認範囲と残件

Playwright は通常の ResourceApp と Tauri adapter に合成サービスを渡す。Native の Fake と隔離DBで評価・精算・Unknown・観察の既存回帰を確認した。実機では専用開発保存先を使用した。WebView2 の一連の操作に Fake の評価送信・精算・観察開始を組み込む試験は未実施。外部接続先、実キー、実利用、Windows 以外、利用者の操作時間は未検証。独立レビュー、main 統合、統合後の回帰は保留。

認証済み `gh issue view 163 --json projectItems,labels` で所属 Project 項目・Issue ラベルは0件。認証済み `gh label list` で進捗相当のリポジトリラベルは0件。アカウントの Project 一覧はトークンに `read:project` がなく照会できなかった。
