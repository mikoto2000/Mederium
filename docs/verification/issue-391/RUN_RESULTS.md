# #391 利用量の現行導線と合成回帰

基点は公開 main `c2600811e438a7eaa571ce9dc266d6216c957fc4`（PR #392 統合後）。通常版「利用量 → 利用量を振り返る」に13件の期待を移した。製品差分は `AccountingReviewRequired` と `StaleBudgetSnapshot` が共有する案内文言1箇所。送信準備で拒否された対象に、利用実績を確認できる画面名を案内する。 [#391](https://github.com/mikoto2000/Mederium/issues/391) · [#340 の実行記録](../issue-340/RUN_RESULTS.md)

独立レビュー後の集約修正と PR #393・#395・#397 統合後の候補は、末尾に記録した。

## 基点と置換後の対応

基点では全269件中256件成功・13件失敗・skip/flaky 0件。先行独立調査の公開 main `10b9c55` では251/264件成功で、失敗名と最初の失敗条件は同じ13件。下表の行は `c260081` の最初の失敗位置。

| 基点の spec・失敗行 | 旧テスト名 | 失敗原因と旧仕様との差 | 置換後のテスト・確認点 |
| --- | --- | --- | --- |
| observation-companion · 256 | companion recovery opens the budget of the failed request's world | 旧予算不足を返し、拒否された世界から離れた状態で専用予算へのボタンを待った。現行の案内は世界・場・タブに限定される。 | companion accounting guidance opens recorded usage for the rejected world。会計保留を同名2世界で切り替え、元の世界だけに案内を表示。遷移後に見出しフォーカス、世界IDと用途を確認し、明示検索で当該世界を読む。接続保留から設定への既存導線も確認。 |
| observation-companion · 339 | companion settings and usage open in their top-level pages without writes | 専用予算への旧リンクが撤去済み。 | 同名テスト。設定フォーカスと下書き保持、統合画面の用途選択と明示検索、書込のない IPC を確認。 |
| observation-companion · 537 | companion and usage keep an explicit empty-world state | 専用予算の空表示を待った。仲間だけ空にした基点 fixture には利用量の世界が残っていた。 | 同名テスト。観察仲間・箱庭・削除済み世界の入力を空に合わせ、各画面の空表示、世界選択・検索・書込が生じないことを確認。 |
| observation-companion · 695 | companion keeps a confirmed diary in the original target at 410px | 日誌確定後に専用利用量リンクを待った。 | 同名テスト。元の世界・場に凍結した日誌、Fake 承認1回、取消、出典、折り返しを確認し、現行の明細で日誌用途・場ID・43トークンを照合。別世界に切り替えて分離を確認。 |
| observation-companion · 695 | companion keeps a confirmed diary in the original target at 1182px | 410px と同じ旧リンク。 | 同名テスト。1182px で同じ条件を確認。 |
| observation-companion · 714 | companion correction preserves the exact previous usage | 旧リンクのため専用の訂正操作まで到達しなかった。 | companion usage shows exact known and corrected values at their original acceptance times。大整数 `9007199254740993` と訂正済みの6を、元の受付 UTC・用途・世界で各一度読む。出所、精算状態、合計を照合。旧入口の訂正操作は未確認。 |
| observation-companion · 761 | companion can page and confirm an unknown execution older than 100 records | 旧世界セレクトが無く、旧期間の選択と17トークンの手動精算は未到達。 | companion reads a pending Unknown after two full pages without settling it。受付 UTC 順で50・50・1件を読む。101件目の Unknown の通信・数量・精算状態、判明分200、別世界の分離、読取 IPC を照合。元の手動精算は未確認。 |
| period-usage-adjustments · 37 | period reference is confirmed separately from the enforced budget and graph | 廃止済み期間カードの調整後参考値を待った。 | recorded usage and CSV selection exclude historical period adjustments。既存差額と取消を含む合成入力で、実行記録の通常観察1000・観察仲間40を集計、累積図、明細および Fake CSV 対象と照合。旧調整の新規作成・取消・予算残量は旧仕様の操作。 |
| period-usage-adjustments · 128 | numbered adjustment worlds stay distinct from a real name with that suffix | 旧調整対象の世界セレクトが撤去済み。 | recorded usage distinguishes duplicate world names from a real numbered name。同名2世界と番号付き実名の表示、選んだ世界ID・用途・明細を照合。 |
| world-usage-chart · 24 | world account history at 1182px | 専用グラフの取得失敗表示を待った。 | recorded usage graph retries a read and shows the same receipt-based totals at 1182px。明示検索を同じ条件で再試行し、受付 UTC、判明分・報告と明細確認分、タッチ・キー・強制配色・幅・欠測・明細・Fake CSV の条件を照合。 |
| world-usage-chart · 24 | world account history at 500px | 同じ旧エラー表示。 | 500px で同じ確認。 |
| world-usage-chart · 24 | world account history at 320px | 同じ旧エラー表示。 | 320px で同じ確認。 |
| world-usage-chart · 141 | keyboard selection survives ordinary same-period settlement | 廃止済み「グラフを再取得」を待った。自動更新は旧予算期間の動作。 | keyboard graph selection survives detail paging and clears for a different query。同じ検索内のページ送り中の Home・End・矢印・Tab、時点とフォーカスの保持、世界切替・新規検索での表示消去と遅延結果の破棄を確認。 |

## 受入条件と確認範囲

| #391 の受入条件 | 合成で確認した範囲 | 残る検証 |
| --- | --- | --- |
| 1. 基点再現、原因、修正の対応 | 上表の13件。保留案内は旧文言で Red、文言修正後に関連2件で Green。 | 廃止された予算率、同期間の精算による自動再取得、旧調整の作成・取消は履歴として参照。 |
| 2. 現行導線と広域回帰 | 340-D1 の世界・用途・遅延結果、D2 の出所・欠測・Unknown・調整値分離、D3 の訂正済み DTO の一意な投影、D4 のページング・大整数・グラフ・CSV 条件、D6 の料金・通知案内を確認。R49／AC150〜154・AC156、346-2〜3、R16／R43・373-1〜8 の関連ブラウザー回帰を照合。 | D3 の実際の訂正・精算と同一IDのネイティブ再送制約、D4 の実 CSV 内容・ファイル保存・容量、D5 の旧DB保全と移行はこの合成検証の対象外。AC の過去の予算部分は #340 の適用範囲と照合する。 |
| 3. 合成と実環境の区別 | Windows 上のブラウザー、ループバック Vite、Fake IPC。CSV は同じ条件の書き出し要求と保存取消を Fake で扱う。 | WebView2・OS 停止通知表示とクリック・読み上げ実機・利用者DB・接続先・公開 CI は未検証。 |

R36・R47・R49・R50 と 340-D1〜D6 は証跡の参照先。R/AC の採番や受入条件の本文改訂は行っていない。版差は未決事項の #340 節に記録した。 [受入条件](../../quality/ACCEPTANCE_CRITERIA.md#issue-340-利用量読取りの先行範囲) · [未決事項](../../product/OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作)

## 独立候補の実行結果

製品・テスト候補 `49fd8b0b39e343484dfd9cf04bd67916a635740b`。同一 lockfile のローカル依存、Windows Edge 159.0.4402.78、Node.js 24.22.1、Playwright 1.66.1、Vite 8.4.0 を使い、基点と候補を各4ワーカーで除外なしの全件実行とした。

| 検証 | 結果 |
| --- | --- |
| 基点の Playwright 全件 | 256/269件成功、旧13件が失敗 |
| 独立候補の Playwright 全件 | 269/269件成功。置換対象13件と既存の256件が通過。skip/flaky 0件 |
| 対象3 spec | 18/18件成功。13件のうち既存名を4件保持し、9件を現行操作に合わせて改名 |
| 単体・UI | `npm test` 82/82件、Chrome 159.0.8154.113 の UI レイアウト20/20件。レイアウトは既存のループバック限定設定を全20場面に適用 |
| ビルド | `npm run build` と `npm run build:memory-dev` が成功 |
| 静的・文書 | 製品境界、旧機能の退役回帰36/36件、起動設定とビルドスクリプトのオフライン検査4/4件、Prettier、文書検査、台帳契約12/12件が成功 |

基点と候補の両方で React の既存のリスト `key` 警告が出る。Windows の既定 CP932 で起動設定検査の Cargo JSON をデコードできなかったため、同じ検査を `python -X utf8 -B scripts/test_tauri_startup.py` で再実行した。基点アーカイブで依存ライブラリの出力ファイルを上書きできなかった MSVC のエラーは、専用 worktree の Cargo 出力先を再利用して解消し、基点でも該当1件が成功した。

## #379 との合同回帰

`49fd8b0` と #379 の固定候補 `f632332e2a8432351efaacb0a267c2bdd144a498` の一時合成で、Playwright **280/280件成功**。skip/flaky 0件。独立候補の13件を含む280件を同じ Edge 設定で実行した。共有 fixture `resource-ui.html` の競合1箇所では、#379 の初回スナップショット保留フラグと #391 の合成利用量設定を両方保持した。解消後の同ファイルの SHA-256 は `563926a16cf450a710acf3fe148b557d63ba47b0b6b24207e7223d1c85a7fbf4`。競合解消と合同検証は一時コピーに限定した。#380・#382 など他の未統合ブランチとの合同回帰は未実施。 [Issue #379](https://github.com/mikoto2000/Mederium/issues/379)

## 境界と依存関係

製品の差分を保留文言1箇所と照合した。拒否の分岐、案内の対象、設定・既存復旧への遷移、実行契約、権限宣言の差分は0件。読み取り側は合成 DTO と Fake の `query_usage_history`／`export_usage_history`。日誌、設定、接続保留の対照では既存の Fake の承認・取消・明示保存を使い、利用量の照会・表示は許可リストの IPC と照合した。Playwright は外部オリジンを拒否する設定で実行し、通信を捕捉した対象ケースでは外部リクエスト0件。Chrome レイアウトはブラウザーの外部要求をローカルプロキシで拒否した。Native ソース、依存マニフェストとロックファイル、ライセンスの差分は0件。利用者 DB、実 LLM、製品起動および公開リポジトリへの書き込みは実施範囲外。

## 独立レビューの必須指摘への対応

`4fb83fe` の独立レビューでは、24時間照会の Fake が同じ6分枠内の受付を3点で返すことを指摘された。修正後の Fake は照会区間を Native と同じ240枠に分け、数量が判明した記録を枠内で加算し、枠内で最後に受け付けた時刻を点に使う。24時間では開始と終了の間に **00:03 の1点（判明分1,250・報告と明細確認分1,000）** が入る。2時間では同じ記録が30秒枠に分かれ、00:01・00:02・00:03について両系列を比較できる。欠測の記録は明細に残る。

旧 Fake と現行期待の組合せで4件すべて Red を確認した。Green では1182・500・320px でエラー後の再検索、両系列、タッチ・強制配色、欠測と同じ絞り込みの CSV 要求を確認した。ページ送りでは第1・第2ページの全期間グラフが一致し、00:03 の選択とフォーカスを保持する。世界切替時の遅延応答破棄も従来の検査を継続した。DTO を直接照合して両期間の点列と50件・1件の各ページを確認した。

`dee52354e71f052ed33ff3b62a64d87bbadc4a87` を `codex/issue-391-ux-independent` に保持した。専用ブランチを PR #393 の `d8500e13d3b749bfa1885057ad5846b59d5698e0` に載せ替えたコード候補は `aff9a2b953bad8c3087da549b96d53c92368ad03`。共有 fixture の競合1箇所は #382 の場単位評価と #391 の合成利用量をともに初期化して解消した。#379 の `eaa849f202cfd185bfc395b7a72594071e481b30` とは別の一時コピーで照合し、#379 の初回スナップショット保留も保持した。独立レビュー対応と載せ替えによる追加の製品コード差分は0件。 [#382 の実行記録](../issue-382/RUN_RESULTS.md) · [Issue #379](https://github.com/mikoto2000/Mederium/issues/379)

| Playwright 実行対象 | 全件実行 | タイムアウトした既存テストの再実行 |
| --- | --- | --- |
| 独立修正 `dee5235` | 267/269件成功。ワールドセット2件がタイムアウト | 1ワーカーで2/2件成功 |
| `d8500e1` 上の候補 `aff9a2b` | 277/278件成功。住人カード1件がタイムアウト | 1ワーカーで1/1件成功 |
| #379 との一時合同 | 288/289件成功。観察仲間の保存モデル1件がタイムアウト | 1ワーカーで1/1件成功 |

3回ともグラフ4件と残り9件は全件実行で成功した。元基点で成功した256件は、各回で名前を照合し、タイムアウトの再実行を含めて全件の成功を確認した。追加の #382 評価状況9件は載せ替え後と #379 合同の両方で成功。合同解消後の fixture の SHA-256 は `af34459ebec3aec1d8bc8a37faea22ec8afa96856105ead7dc2daf33c7f95893`。全件実行は独立と載せ替え後が4ワーカー、合同が3ワーカー。試験の除外・リトライ設定による成功扱いは0件。

Chrome の標準20場面は独立候補で **20/20**、載せ替え後で **19/20**。載せ替え後の500px観察場面は `d8500e1` 単体と同じく、内部高499pxに対して会話欄151.06pxで、既存の35%基準を下回った。判定を保ち、失敗後も全20場面の結果を収集した。載せ替え後の UI 単体82件、通常・記憶DEVビルド、製品境界、退役回帰36件、台帳契約12件、オフライン起動設定検査4件、整形は成功した。通常ビルドには #382 の検証で報告済みの500 kB超のチャンク警告がある。 [狭幅観察の未決事項](../../product/OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)

101件目の Unknown は引き続き読み取り表示まで。手動精算、実台帳・旧DB・CSVファイル、WebView2・OS通知・読み上げ、実LLM、公開 CI と今回の固定候補の独立再レビューは未確認。

## PR #395 統合後の再比較

独立レビューで限定GO・必須0となった `19d3a5bb36345b69bf56ba11c28a2f3a9ea6bda5` を `codex/issue-391-ux-d8500e1` に保持した。PR #395 を含む公開 main `fee96ff75d451432a6856600a6420e0cc7c99e9a` に載せ替えたコード候補は `ebec48a4842fdb96baa68ea6f21ab205ffb7a594`。共有 fixture の競合1箇所を解消し、#379 の初回スナップショット保留、#382 の場単位評価、#391 の利用量応答を保持した。解消後の fixture の SHA-256 は前回の一時合同と同じ `af34459ebec3aec1d8bc8a37faea22ec8afa96856105ead7dc2daf33c7f95893`。最新基点からの製品差分は初回の会計保留案内1箇所。 [PR #395](https://github.com/mikoto2000/Mederium/pull/395) · [#379 の検証記録](../issue-379/RUN_RESULTS.md) · [#382 の検証記録](../issue-382/RUN_RESULTS.md)

| 検証 | 固定基点と候補の結果 |
| --- | --- |
| 基点 `fee96ff` の Playwright 全件 | 276/289件成功。旧13件が既知の導線で失敗 |
| 候補 `ebec48a` の Playwright 全件 | **289/289件成功**。既存276件と置換13件を試験名で照合。両版とも skip/flaky 0件、候補の再実行なし |
| 標準 Chrome UI 20場面 | 基点・候補とも19/20。残る1件は500pxの観察場面で、両方の実効高さ499px、会話欄174.0625px。35%の基準は174.65px |
| 候補の単体・ビルド・静的検査 | UI単体82/82件、通常・記憶DEVのビルド、製品境界、退役回帰36件、台帳契約12件、オフライン起動設定検査4件、書式・文書検査が成功 |

PR #395 の20/20の証跡では、この場面の実効高さは555px、会話欄は230.0625pxだった。今回の基点・候補は、変更していない単独用ハーネスでも499pxで同じ失敗を再現した。追加の Chrome 対照で既存 fixture の判定を保ち、実効高さを直接499px・555pxに固定したところ、両版とも499pxでは174.0625pxで失敗し、555pxでは230.0625pxで成功した。500px場面の同条件での差は0px。 [狭幅観察の未決事項](../../product/OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)

Playwright は Edge 159.0.4402.78 と3ワーカー、標準 UI は Chrome 159.0.8154.113 を使用。ブラウザーの外向き通信はローカルで拒否した。会計保留の帰属、観察仲間の明示承認・取消、#382 の評価表示と停止の既存 Fake、#379 の閲覧と観察先の分離をガード回帰として確認した。照会・閲覧・取消の対象ケースで、意図しない承認、送信、観察先変更、停止、精算、保存の IPC は0件。明示操作を試すケースは既存の Fake 呼出しを照合した。

合成 DTO では、24時間の中間点00:03に判明分1,250・報告と明細確認分1,000、2時間では00:01・00:02・00:03の3点を再照合した。グラフの2ページ（50・1件）は同じ全期間の点列を返す。CSV は同一フィルターでの書き出し要求、対象4件と保存取消まで。Unknown は50・50・1件の最後で通信・数量・精算が未確定、集計の判明分が200、別世界の明細が分離されることを確認した。手動精算、実台帳・旧DB・CSVファイル、WebView2実機、実LLM、公開 CI と載せ替え後の独立レビューは未確認。

## PR #397 統合後の再比較

独立レビューで限定GO・必須0となった `5c46e2c20664cfbe2b24f417a1a6024b2a9c37dd` を `codex/issue-391-ux-fee96ff` に保持した。PR #397 を含む公開 main `2d5ea0720e97244d66f247136fa9cdc1b87e9709` に載せ替えたコード候補は `0d5ee969e059b1aad05c8a205f56ad45e9dacc01`。競合はなく、`git range-diff` で6コミットのパッチが一致した。共有 fixture には #380 の所属・配置取得失敗、#379 の初回スナップショット保留、#382 の場単位評価がそろう。共通ツリー、評価用の試験と fixture、Native、依存ロックは公開基点と一致する。製品差分は初回の会計保留案内1箇所。 [PR #397](https://github.com/mikoto2000/Mederium/pull/397) · [#380 の検証記録](../issue-380/RUN_RESULTS.md)

Edge 159.0.4402.78、Playwright 1.66.1、3ワーカー、ループバック限定で全件を比較した。基点は **286/299件成功** で失敗は旧導線13件。候補は **299/299件成功** で旧13件の置換、基点で成功した既存286件、#380 の追加10件を名前で照合した。両版とも除外・不安定0件で、候補の再実行は0件。

#380・#379・#382 の合同ケースでは、箱庭で別の場を閲覧し、住人の配置確認を取り消した後、観察中の場の評価確認を開いて取り消した。元の世界・場 ID が保持され、対象切替、保存、評価、承認、送信、開始停止の呼出しが0件だった。#391 の明細閲覧や用途・世界切替は読取 IPC に限定され、料金の発生や精算につながる実操作を呼ばないことを既存の Fake 呼出しで照合した。

標準 Chrome UI は基点・候補の20場面を、画面寸法・計測値・既存判定・Fake IPC の件数で比較した。全20場面の結果が一致し、両方19/20。実効サイズ500×499pxの観察場面では、会話欄174.0625pxが35%の基準174.65pxを下回った。500×499pxと500×555pxを固定した追加対照でも両版の判定と寸法が一致し、555pxでは会話欄230.0625pxで両方成功した。 [狭幅観察の未決事項](../../product/OPEN_ISSUES.md#382-統合後の狭幅観察レイアウト)

UI単体82件、通常・記憶DEVのビルド、製品境界の静的検査、退役回帰36件、オフラインの起動設定検査4件、整形、文書と台帳契約12件が成功。通常ビルドの500 kB超チャンク警告は継続。

DTO の直接照合結果は PR #395 時と一致した。24時間・2時間のグラフ、同じ検索内でのページ送り、CSV の絞り込み条件と保存取消、101件目の Unknown の読み取り、判明分200と別世界集計の分離を照合した。手動精算、実台帳・旧DB・CSVファイル、WebView2実機、実LLM、公開 CI と今回の固定候補の独立レビューは未確認。
