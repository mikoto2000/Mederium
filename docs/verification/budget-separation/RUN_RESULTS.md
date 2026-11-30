# 活動・金銭分離の検証記録

対象: R05/R08/R10/R15/R17/R18/R22、AC48–54、IMP-028、[ADR0015](../../adr/0015-activity-and-money-separation.md)。依頼: [正本](../../development/BUDGET_SEPARATION_TASK.md)。ベースmain d85dce9、専用branch `codex/budget-separation`。

## 範囲と現在の状態

実装、個別fixture、架空GUI、Windows通常版GUIの確認を実施。[PR #20](https://github.com/mikoto2000/Mederium/pull/20)で最終clean HEAD全ローカルCI・レビュー・マージ・回帰・清掃を追跡する。以下の個別合格と最終結果は区別する。実API/実LLMは無課金・有料を問わず呼び出していない。利用者の保存データを使用・変更していない。新規依存は追加していない。

## Red → Green

| 対象 | Redで確認した不足 | Green/証跡 |
|---|---|---|
| 新規活動口座 | 旧Money Activityへ新規付与できてしまう | new_account_balanceは拒否、legacy schema35 fixtureは生の旧記録を読み込む |
| 純粋活動予約 | 料金不明の単一Requests口座を旧5口座規則が拒否 | domain budget_separation 3件、既存domain回帰 |
| 明示方針 | 未設定/上限なしのnative APIがない | money_policy初期/冪等性、uncapped_inference |
| 料金解析 | OpenRouter is_byokメタデータと指数表記に未対応 | response_contractで報告料・厳密変換・非表現値をUnknown保持 |
| DEV診断 | InspectorDetailに予算診断がない | 独立Inspector read-only試験 |
| IPC | 新金額方針commandのACLがない | remote拒否/local保存の実Tauri registry試験 |
| 確認時の競合 | 画面で確認したprofile/connection/contract revisionの入力がない | revision不一致でStaleBudgetSnapshot、方針変更rollback |

通常の実装中のコンパイル失敗や旧要件を検証する試験の失敗は、最終CI合格とは扱わない。旧Moneyの新規作成を前提にした回帰は新規Tokens/Requestsへ更新し、別のschema35移行fixtureで旧Moneyの読取り・Unknown保全を検証する。

## 主な安全性fixture

- 上限なしRequestsはusage/料金なしでも1回精算し、料金はnull/Unknown。
- native claimは一度だけ。同じIDを再送しない。条件変更後の準備/送信を拒否。
- 保護の再有効化は当期不明料金を拒否。提供元明細による明示記録後は原実行へ金銭制約を付け、既知額・遅延訂正を一度だけ反映。
- schema35の旧Money口座・Unknown保留・global保護・人格/定義をschema36へ保持し、新Money設定を拒否。
- 推論/必要JSON形式、usage、安全上界の方式行列。Tokensの証拠をRequestsへ勝手に切り替えない。
- 期限切れの既知料金は自動採用しない。料金Unknownへの新しい明示設定と条件再確認を経て利用する。過去の単価は再計算しない。

## GUI

実React/CSSと架空データの `npm run test:budget-ui` は、上限なし/保護/旧Money/予算の4状態と3サイズを検証する。明示確認、未確認Tokenの無効化、確認済み方式の選択、新Moneyなし、旧金額の非換算、dialogの横はみ出しと縦収まりを確認。取得画像/実寸は最終記録で追記する。Chromeの指定windowサイズと実content viewportを区別する。

## 未検証・計画に残すもの

実プロバイダーとの新しい接続試験、LLM会話/記憶品質、macOS/Linux実機は未実施。OpenRouterの料金抽出は公式文書とfixtureでの確認であり実接続の成功証跡ではない。BYOK外部費用やnanoUSDで正確に表せない数値はUnknown。網羅的model能力表は作らない。

アプリdefault LLM/新住人template/全tutorial/ZIP import-export/JSONL traceは既存の未実装計画を改訂した。今回先行実装・動作確認済みとしない。ZIPはformatVersion2と旧v1の非破壊変換/再確認条件を設計へ反映し、製品SQLite migrationとは区別する。


## 架空GUIの実測

`npm run test:budget-ui -- --capture` の4状態×3サイズは12件合格。明示確認・選択方式・旧Money保全のDOM操作と、横はみ出し/スクロール可能な中央dialogを検証し、下の代表画像を目視確認した。数値は架空であり実費ではない。

| 指定window | Chrome実content viewport | 状態画像 |
|---|---|---|
| 1182×832 | 1166×737 | [上限なし](images/budget-uncapped-1182.png)、[保護](images/budget-protected-1182.png)、[旧Money](images/budget-legacy-1182.png)、[予算](images/budget-budget-1182.png) |
| 800×600 | 784×505 | [上限なし](images/budget-uncapped-800.png)、[保護](images/budget-protected-800.png)、[旧Money](images/budget-legacy-800.png)、[予算](images/budget-budget-800.png) |
| 500×650 | 500×555 | [上限なし](images/budget-uncapped-500.png)、[保護](images/budget-protected-500.png)、[旧Money](images/budget-legacy-500.png)、[予算](images/budget-budget-500.png) |

小さい画面の長い確認文/フォームはdialog内をスクロールして確認する。既存観察画面のスクロール回帰は別の `test:layout` で維持する。通常/DEV frontend buildと独立permissions/artifact境界、UI単体62件は合格。最終clean HEAD CIは別途記録する。

## Windows通常版GUIと最終確認

作業専用の新規保存先を使う通常版 `app-shell,custom-protocol` を起動し、サンプルの世界・ラウンジ・3人を読み込んだ。予算画面で活動予算とAPI利用料金が別カードであること、未設定の料金方針に案内が出ることを確認した。料金設定ダイアログの任意チェック、0 USDの意味、活動設定の回数推奨・容量100・トークン方式の確認条件を実画面で読んだ。設定は保存せず、観察画面に「API利用料金の上限を設定するか、上限なしで利用するか」と「準備を確認」が出ることを確認して専用ウィンドウを終了した。既存利用者の保存先・キーは使っていない。

最終架空GUIの12件を再実行し、掲載PNGを更新した。接続確認の通常表示から内部口座別の予約一覧を除き、生成回数と利用料金上限は残した。

初回全CI（e492b8f）は製品Rust/UI/レイアウト/ビルド境界の合格後、隔離計数ツールのOption変換で停止した。実APIは実行されていない。エラー型を修正し、料金記録の引数を名前付き構造へ整理、集計をsource別SQL集計へ変更した。混在する既知/不明料金のfixtureとClippyは合格。修正後のclean HEAD全38項目とマージ後の結果はPR #20に対象SHA付きで記録する。


最終差分レビューで、接続試験の事前案内から古いサンプル本文の複製を除き、送信前のnative確認本文を参照する表示にした。活動予算の案内も必須の金銭上限・時計手動確認を要求する旧文言を修正した。

df1375aの全CIは製品Rust/UI62・画面12・スクロール3・通常/DEV frontend境界まで合格後、隔離計数fixtureで停止した。fixtureがsetup前の時刻をsetup後の証拠検証へ渡し、秒境界を越えると証拠が未来となる競合だった。読取り時の現在時刻で検証するよう修正し、同fixture2件は合格。製品の証拠期限・未来時刻拒否は変更していない。最終38項目はこの修正を含む最新clean HEADで再実行する。


## 全ローカルCIと最終文書更新

製品対象コミット `2fbcf615242feaec4bd220c482c0dec21f3dbeb6` のclean HEADで `scripts/local_ci.ps1` 全38項目が合格した。証跡は `F:/project/mederium/.workflow-state/budget-separation-ci-release/summary.json`（passed=true、head一致、38 stepsすべてexitCode=0）。GitHubのDocumentation/Product Foundationは利用者の指定どおりdisabled_manuallyのままで、リモートCIの成功とは扱わない。

全CI後の更新は、本記録と改善バックログへの文書追記だけ。関連IMPの今回の実装範囲と未実装計画、分類/優先度/判断理由/PRを補った。最終HEADについて製品コード・fixture・設定・依存が上記CI対象と同一であること、文書検査と差分whitespaceが合格することを確認してPRへ記録する。コード変更のない文書追記でRust/ブラウザー試験の結果を別コミットへ偽って付け替えない。

通常マージの実SHA、mainへの取り込みとマージ後回帰、専用worktree清掃の最終結果・全コミット一覧は[PR #20](https://github.com/mikoto2000/Mederium/pull/20)を参照。
