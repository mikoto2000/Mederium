# #406 Playwright 検証基盤の棚卸し

[Issue #406](https://github.com/mikoto2000/Mederium/issues/406) / [IMP-037](../../product/IMPROVEMENT_BACKLOG.md#imp-037)（採用・検証中、4.5/5検証基盤）/ [TEST_PLAN の実行手順と判定](../../quality/TEST_PLAN.md#r23とplaywright)。

## 照合基点と実施範囲

2027-01-02 の独立設計調査の証拠基点は [`658d35246a0af69ed045d92592d14fa920d154aa`](https://github.com/mikoto2000/Mederium/commit/658d35246a0af69ed045d92592d14fa920d154aa)。PR #396 のマージ版 `fb182ea` から設計基点までの差分は [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の改善台帳で、#406 が台帳に紐付けられた。

前回の照合基点は [PR #408 の固定マージ版 `7c88620871fee5e4ccda024cc345bfdf425c9f27`](https://github.com/mikoto2000/Mederium/commit/7c88620871fee5e4ccda024cc345bfdf425c9f27)。設計基点からの公開差分は `resource-app.spec.mjs`、共有 fixture `resource-ui.html`、#378 の実行記録、IMP-123 の台帳詳細。 [設計基点からの差分](https://github.com/mikoto2000/Mederium/compare/658d35246a0af69ed045d92592d14fa920d154aa...7c88620871fee5e4ccda024cc345bfdf425c9f27)

今回の作業基点は [`c89d8a05199c431327405017ba114959f0ad2bf6`](https://github.com/mikoto2000/Mederium/commit/c89d8a05199c431327405017ba114959f0ad2bf6)。GitHub の `main` とローカル `origin/main` の一致を確認した。[PR #409](https://github.com/mikoto2000/Mederium/pull/409)（#382、マージ `db100a8475e35b01f03d2a0744775c56ca6bdc00`）と [PR #411](https://github.com/mikoto2000/Mederium/pull/411)（#380）の統合を含む。

追跡済みの設定・テスト定義・Git 差分と公開済みの検証記録を静的に照合した。Playwright・標準 Chrome・Native・製品実機の新規実行は今回未実施。過去の作業ツリーに保管された生ログ一式は未確認。製品起動、実サービス送信、実ユーザー DB・OS 資格情報操作、Actions の設定変更・実行は今回の対象外。

## 1. 対象画面・環境・結果

### PR #408 固定版のテスト定義

`npm run test:resources-e2e` の対象は、この固定版では `ui/tests/e2e` の31 spec。次の表の spec 名は `.spec.mjs` を省略し、各ファイルを主な対象画面に置いた。複数画面を通るケースも含む。共同ヘルパーの `preparation-journey.mjs` と `usage-review.mjs` は spec 数に含めていない。 [固定版の spec 一覧](https://github.com/mikoto2000/Mederium/tree/7c88620871fee5e4ccda024cc345bfdf425c9f27/ui/tests/e2e) · [Playwright 設定](../../../playwright.config.mjs)

| 主な対象画面 | PR #408 固定版の spec |
|---|---|
| 通常・コンパクト観察、履歴、観察先、復旧、狭幅・リサイズ | `resource-app`、`compact-observation`、`issue-218-resize`、`observation-navigation`、`observation-paging`、`observation-world-tree` |
| 観察仲間・日誌、会計保留、ツリー状態 | `observation-companion`、`observation-companion-followup`、`companion-hold-guidance`、`companion-tree-state` |
| 箱庭、世界・場と住人の管理、評価、画像 | `garden-actions`、`garden-additions`、`garden-deletion`、`garden-management`、`place-evaluation`、`resident-cards`、`resident-deletion`、`resident-membership`、`resident-model-display`、`avatar-paste` |
| 初期準備・再進入・読取待機、モデル・接続確認 | `preparation-entry`、`preparation-loading`、`model-onboarding` |
| 利用量・精算案内、期間、累積グラフ | `usage-history`、`period-usage-adjustments`、`world-usage-chart` |
| 設定、ワールドセット、トレイ確認 | `settings-contents`、`settings-file-transfer`、`tray-confirmation`、`world-set-checkbox-layout`、`world-set-samples` |

### PR #409 以降のテスト定義

PR #409 で `auto-evaluation-start.spec.mjs` が追加された。作業基点 `c89d8a0` は PR #411 による既存 spec・共通ヘルパーの更新も含み、追跡済み spec は計32件。追加と更新は Git 上のファイル一覧で確認した。PR #409 以降の全件実行は未確認。 [PR #409 の追加ファイル](https://github.com/mikoto2000/Mederium/blob/db100a8475e35b01f03d2a0744775c56ca6bdc00/ui/tests/e2e/auto-evaluation-start.spec.mjs) · [作業基点の spec 一覧](https://github.com/mikoto2000/Mederium/tree/c89d8a05199c431327405017ba114959f0ad2bf6/ui/tests/e2e)

### 実行版別の実績

| 対象と実行版 | 検証環境 | 結果・範囲 |
|---|---|---|
| #181 導入時のナビ、観察、休眠、住人管理、利用量、初期設定、モデル設定、推論強度、復旧。マージ `5ddba5637e7b9e11f7d5901949b33eb4b22e8cbb` | Windows、既存 Chrome、Playwright 1.66.1。幅500・1182px | 18/18（9導線×2幅）。現行 `resource-app` にも基本行列がある。復旧 fixture で React の描画中更新警告を記録。Chrome の詳細版・再試・除外数は記載なし。 [PR #181](https://github.com/mikoto2000/Mederium/pull/181) |
| #391 観察仲間、利用量の振り返り（期間修正の後継導線・累積グラフ）、関連準備・箱庭・取り込み。PR #399 マージ `9b04edd1c0597bac72aaaacb3a8ff7b15fc187a9` | Windows、Edge、Playwright 1.66.1。先行対照は Edge 159.0.4402.78 | 関連16 spec 140/140（置換13＋既存127）、候補の skip・flaky 0。広域305件は初回303件成功、時間切れ2件は隔離した単独再試で2/2。広域の除外数は完了報告に記載なし。 [#391 実行記録](../issue-391/RUN_RESULTS.md) · [マージ後報告](https://github.com/mikoto2000/Mederium/issues/391#issuecomment-8306509554) |
| #371 合同回帰の Fake IPC 全体。PR #401 マージ `a47c69613feb2b24ad7036d65e1b4d3d2017547b` | 合同候補の記録は Windows Edge、Playwright 1.66.1。完了報告にはブラウザーの詳細版の記載なし | 322/322。関連25 spec 282/282（時間切れ・再試・除外0と合同候補に記載）。#375 待機13件、#378 準備入口6件、#391 の置換を含む3 spec 18件も成功。内訳は重複する。マージ版と独立 GO 候補 `ffa98191` の Git tree 一致を照合。 [#371 合同検証記録](../issue-371/RUN_RESULTS.md) · [322件の完了報告](https://github.com/mikoto2000/Mederium/issues/371#issuecomment-8307330831) |
| PR #401 マージ版 `a47c69613feb2b24ad7036d65e1b4d3d2017547b` の標準の画面操作・レイアウト | Windows、標準 Chrome headless の別スクリプト `test:resources-ui`。Chrome の詳細版は完了報告に記載なし | 20/20。狭幅観察は実効500×555pxの条件で成功。500×499pxの対照は下記。 [#371 合同検証記録](../issue-371/RUN_RESULTS.md) · [マージ後報告](https://github.com/mikoto2000/Mederium/issues/371#issuecomment-8307330831) |
| #376 世界未登録でのモデル形式・応答確認、観察ナビ、準備入口、観察仲間、世界非所属の接続確認の利用量。PR #396 マージ `fb182ead5fb923879c306f678f32697b4e6d9297` | Windows、Edge headless、Playwright 1.66.1。Edge の詳細版・再試・除外数は完了報告に記載なし | 関連6 spec 121/121。`model-onboarding` 47、`resource-app` 39、`observation-navigation` 7、`usage-history` 10、`preparation-entry` 6、`observation-companion` 12。 [#376 実行記録](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) · [マージ後報告](https://github.com/mikoto2000/Mederium/issues/376#issuecomment-8307351396) |
| #378 AC3 と #376 の合同回帰。PR #408 マージ `7c88620871fee5e4ccda024cc345bfdf425c9f27` | Playwright／Fake IPC。固定版の完了報告にホスト OS、ブラウザーと詳細版、再試・除外数の記載なし | 関連4 spec 106件成功。`resource-app`、`preparation-entry`、`preparation-loading`、`model-onboarding`。世界未登録でモデル確認へ進めることと、世界を先に作って場を選ばず準備へ戻り、モデル設定を続ける追加回帰1件を含む。候補 `8369623` とマージ版の Git tree 一致を照合。 [#378 追補](../issue-378/RUN_RESULTS.md) · [106件のマージ後報告](https://github.com/mikoto2000/Mederium/issues/378#issuecomment-8308060629) |
| PR #409 以降の全 spec、同梱 Chromium・Firefox・WebKit、macOS・Linux の画面回帰 | 同梱 Chromium の手順あり。確かめた Windows の既存 Chrome／Edge 記録は上記 | 作業基点 `c89d8a0` を含む PR #409 以降の全件実行、およびこれらの別ブラウザー・OSでの同等範囲の合格記録は未確認。WSL の資格情報合成試験は下記の別層。 [TEST_PLAN](../../quality/TEST_PLAN.md#r23とplaywright) |

PR #401 から #396 の間で、#396 のマージ後回帰6 spec のうち `preparation-entry` を除く5 spec と、共有 fixture の `resource-ui.html`・`usage-history.mjs` が変わった。後続の #408 では `resource-app.spec.mjs` と `resource-ui.html` を更新し、関連4 spec の106件を検証した。322件・121件・106件はそれぞれの実行版・対象範囲に適用し、重複する spec がある。最新 `main` の全件成功を示す実行記録は確認できていない。 [#401 から #396 の差分](https://github.com/mikoto2000/Mederium/compare/a47c69613feb2b24ad7036d65e1b4d3d2017547b...fb182ead5fb923879c306f678f32697b4e6d9297) · [#408 の差分](https://github.com/mikoto2000/Mederium/pull/408/files)

#378 はウィザード再進入・途中再開の範囲を完了として利用者判断でクローズされた。観察開始時自動評価との合同回帰（#378 AC5 の評価・送信境界）は未確認で、#382 側に記録済み。 [#378 のクローズ記録](https://github.com/mikoto2000/Mederium/issues/378#issuecomment-8308113530) · [#382 の残件](https://github.com/mikoto2000/Mederium/issues/382#issuecomment-8308115002)

## 2. 旧13件の修正と狭幅観察の判定

旧13件は `observation-companion` 7件、`period-usage-adjustments` 2件、`world-usage-chart` 4件。#391／PR #399 で、現行の利用量・世界／用途選択、明細・累積グラフ・CSV 要求、観察仲間の承認・取消の導線へアサーションを置き換えた。マージ版の Git tree は候補 `41fe441` と一致する。101件目の Unknown は合成読取・表示を確認済み。手動精算と実 CSV ファイルは未確認。 [旧ケース・失敗箇所と置換先](../issue-391/RUN_RESULTS.md#基点と置換後の対応) · [マージ後報告](https://github.com/mikoto2000/Mederium/issues/391#issuecomment-8306509554)

| 標準 Chrome の観察場面（実効 CSS ビューポート） | #391 の基点と候補の会話欄 | 結果 |
|---|---|---|
| 500×499px | ともに174.0625px | 実効高の35%（174.65px）に約0.59px届かない既存未達。#391 マージ時の標準20場面は基点・統合版とも19/20。#401 の追加対照でも基点と統合版で同じ未達。 |
| 500×555px | ともに230.0625px | 両版で35%の基準を満たす。#401 の標準20/20で成功した狭幅条件も500×555px。 |

ウィンドウに指定した寸法と実効 CSS ビューポートは別に記録する。再確認の際は同じ `observe` fixture を使い、実効寸法を固定し、会話欄・操作欄の計測値、既存の35%判定、Fake IPC 件数を比較する。 [#391 の寸法別対照](../issue-391/RUN_RESULTS.md) · [#401 の両条件の報告](https://github.com/mikoto2000/Mederium/issues/371#issuecomment-8307330831) · [狭幅観察の未決事項](../../product/OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)

## 3. 検証層ごとの保証範囲

| 層 | 既存証拠で確認できる範囲 | 残件 |
|---|---|---|
| ブラウザー＋Fake IPC | 実 React コンポーネントと `TauriResourceAdapter` に合成の `nativeCall` を渡し、表示・操作・引数・件数・取消を照合。Vite の待受はループバックで、Playwright 設定で Service Worker、trace、動画、スクリーンショットを無効にしている。外部オリジンの拒否は個別 spec のルーティングや実行環境の隔離で確認する。 [合成 fixture](../../../ui/tests/fixtures/resource-ui.html) · [Playwright 設定](../../../playwright.config.mjs) | 作業基点の全 spec の実測は未確認。Fake の呼出し検査の範囲はブラウザー側の境界まで。 |
| Native / Tauri MockRuntime・合成 SQLite | コマンド登録、永続化、移行、精算、記憶保全には個別の Native 記録を使う。#396 マージ後報告は `resource_probe` 5件、`usage_history` 10件成功。広域 Native は載せ替え前の実測を採用した #376 の記録で556件成功、14件失敗、37件 ignored。失敗14件は変更前の `7700819` でも再現。 [#376 実行記録](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) · [マージ後報告](https://github.com/mikoto2000/Mederium/issues/376#issuecomment-8307351396) | 広域 Native の全件成功・最新 SHA での同範囲再実行は未確認。OS キーストア、実 WebView2、実利用者 DB は別の証拠を要する。 |
| 実 OS 資格情報 #130 | PR #302 で OS 別アダプターを統合。Windows 合成34件、Linux（WSL Ubuntu 24.04）合成39件、macOS／Linux アダプターの型検査が成功。Windows の実ストア用2件は ignored。 [#130](https://github.com/mikoto2000/Mederium/issues/130) · [PR #302](https://github.com/mikoto2000/Mederium/pull/302) · [実行記録](../issue-130/RUN_RESULTS.md) | ダミー資格情報を用いた実ストアの登録・取得・更新・削除と再起動後の永続性、ロック・拒否・未提供、Windows 実ストア互換、非 Windows 製品の G6 は #130／G6 で確認する。 |
| 実 WebView2 と DB | #341 の Windows Debug 実 WebView2 と隔離した合成 v73 DB で過去ページ、コンパクト往復、場切替、再起動を確認済み。 [#341 実機検証記録](../issue-341/RUN_RESULTS.md) | #401／#396／#408 の現行導線全体の実機、配布環境、実機での拡大表示・支援技術、実利用者 DB・実 LLM は未確認。 |
| Windows 正式配布の通知 #195 | PR #194 の最終修正で、隔離実機の最小化・別アプリ前面時に Windows 通知履歴への登録を確認。実機での履歴登録と、クリック相当のイベント注入は別の記録。 [#195](https://github.com/mikoto2000/Mederium/issues/195) · [通知の検証記録](../observation-stop-notification/RUN_RESULTS.md) | 正式 AppUserModelID、バナーの目視、最終配布候補での OS 通知クリックによる観察画面表示と非自動再開は #195 で確認する。 |
| 公開 CI | Windows Chrome の手順を Product Foundation に定義済み。再照合時の GitHub API で Product Foundation と Documentation はともに `disabled_manually`。作業基点の Actions 実行0件。判定は **NOT RUN**。 [Product Foundation の状態](https://api.github.com/repos/mikoto2000/Mederium/actions/workflows/product.yml) · [Documentation の状態](https://api.github.com/repos/mikoto2000/Mederium/actions/workflows/docs.yml) · [作業基点の実行一覧](https://api.github.com/repos/mikoto2000/Mederium/actions/runs?head_sha=c89d8a05199c431327405017ba114959f0ad2bf6) | 公開 CI の合格記録は未確認。 |

## 4. 台帳・テスト計画と追加検証

台帳の一覧・詳細は IMP-037「採用／検証中」、対応フェーズ4.5/5検証基盤で一致する。対象は R08／R15／NFR02、AC46 の準備・入力・不足理由、AC55 の原因通知・モデル情報・復旧案内に該当する画面導線。受入条件全体や G6 の判定は既存の正本と各層の証拠に従う。 [IMP-037](../../product/IMPROVEMENT_BACKLOG.md#imp-037) · [TEST_PLAN](../../quality/TEST_PLAN.md#r23とplaywright) · [受け入れ基準](../../quality/ACCEPTANCE_CRITERIA.md)

| 追加で証拠が必要な項目 | 扱い |
|---|---|
| 最新 SHA での全件判定が必要になった場合 | 隔離したオフライン環境で既存の Playwright 全件を実行し、実行 SHA、対象 spec、ブラウザー・版、ホスト OS、件数、失敗名、再試・除外と証跡を記録する。#391 の置換、#371 のカード、#376 のモデル確認、#378 AC3 の設定継続は既存回帰を再利用する。 |
| 500×499px の既存未達 | [狭幅観察の未決事項](../../product/OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)から別課題候補として扱う。既存の500×499px／500×555pxの対照を再使用し、#360 の390pxタイムアウトとは別に追跡する。 [Issue #360](https://github.com/mikoto2000/Mederium/issues/360) |
| 実配布・実 OS の確認が必要になった場合 | 資格情報と通知は既存の [#130](https://github.com/mikoto2000/Mederium/issues/130)／[#195](https://github.com/mikoto2000/Mederium/issues/195) に集約する。その他の現行導線の実 WebView2、対象 OS、拡大表示・支援技術は、必要な対象を絞って隔離した合成 DB で行う別検証の候補とする。 [実機検証条件](../../quality/TEST_PLAN.md#os-検証と-e2e-選定) |

### 今回の文書検証

- `python -B scripts/check_docs.py` は Markdown 485ファイルの検査に合格。`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` は12件成功。`git diff --check` は問題なし。
- 固定版の31 spec と表の名前が重複なく一致し、作業基点の32 spec には PR #409 の追加1件が含まれることを確認した。IMP-037 の一覧・詳細の採否／対応状況／フェーズと履歴を照合し、#407 の紐付けと最新基点の他の IMP を保持した。
- 文書差分は公開済みの非機密情報のみを含む。秘密値・利用者データ・ローカル証跡の追加、実行制御・承認・送信・情報境界・予算・停止・再開・資格情報・CI のコードや設定の変更は0件。
