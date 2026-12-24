
# Issue #218 観察ログの検証記録

着手時の `origin/main` は `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。検証中に進んだ `6369824d93156600164c077032c711d660f8d9ea` を専用ブランチへ取り込んだ。2つの基点で比較対象のUI・公開投影・SQLスキーマが同一であることを確認した。独立設計 `2a5cbd6` を取り込んだ専用ブランチは `codex/issue-218-observation-log`。関連は R11・R16、AC69・AC109、IMP-047・056・065・086。 [Issue #218](https://github.com/mikoto2000/Mederium/issues/218) · [設計](../../design/OBSERVATION_LOG_PAGING.md)

## 実装と選定

- 通常取得と過去ページは各50公開イベント。SQLiteは51件まで読み、境界を判定する。過去閲覧は150公開イベントまで保持する。新しい側から切り詰め、読み位置の行が外れる場合は上方への移動を案内する。
- 受領通知は最近20件と省略案内を表示する。公開ページの順序や沈黙の集約には含めない。読み進めている間は公開イベントと通知を固定し、新着を検出すると「最新に戻る（新着あり）」を表示する。
- 世界・場を照合してから、現在の最古公開イベントより小さい順序番号を降順取得し、返却時に昇順へ戻す。同じ読み取りトランザクションで照合と取得を行う。順序番号の文字列を使い、JavaScript の整数精度を越える履歴でもカーソルを丸めない。
- 追加ページ・タブ復帰・幅変更では公開イベントと行内の位置を復元する。沈黙が前方ページとつながった場合は元のイベントを含む集約行を使う。最新窓との重なりを失った範囲からは明示操作で最新へ戻る。

## Issue の受け入れ条件

| 条件 | 証拠 |
| --- | --- |
| 1. 直近表示の上限と収まり | 合成 SQLite で空と上限を超える通常取得、過去取得の空・50件ちょうど・51件以上、通知別枠を確認。1182×832、500×832、500×555 の Chrome で最新の下端、会話欄の高さ、横スクロールなし、状態・予算を確認。 |
| 2. 同じ欄で過去を取得 | 狭幅で初期にない古い範囲を同じログへ前方追加。失敗で位置・カーソル・フォーカスを維持し、同じカーソルを Enter で再試行。タブ往復後も前の取得が終わるまで二重取得を防ぎ、旧応答を採用せずに再取得できる。沈黙だけの212件で上限を越えて最初まで到達し、追加呼出しなし。 |
| 3. 閲覧位置と復帰 | 可変行高のログで、ページを越える沈黙の行位置を同じ幅・タブ往復・幅変更後に1 CSS px以内で比較。新着140件と受領通知増加でも表示窓を維持し、最新窓との重なりを失った下端では追従しない。最新へ戻る操作でログへフォーカスが移る。既存回帰で下端追従も確認。 |
| 4. 順序と沈黙 | Native で同一ターンの疎な順序番号201件をページ横断し、途中で新着を追加しても元の列と完全一致。Chromeでページ境界の沈黙を集約し、ウィンドウ上限より長い連続沈黙を確認。UI単体で発話・テーマ・入退出・欠落を区切りとして扱う既存契約を回帰。 |
| 5. 保存・情報境界 | 公開と同種のSelf・Management、Placeの未知種別、失敗沈黙、公開・正常沈黙の余分なpayloadを最新と過去から除外。合成DBでデータ版と保存済み通知を確認。ブラウザーの照会操作から書き込み0件。世界切替後の応答は破棄し、アダプター試験ではStop後の操作世代を復元できないことを確認。 |
| 6. 長期合成比較 | 同じ2,042件・20,042件の混在履歴で、基点の1,000件と50件・100件候補について取得数、投影バイト数、行数、スクロール高、表示・更新・ページ追加・タブ復帰時間を比較した。 |

## 長期合成履歴の比較

Windows の Chrome 159.0.8154.113。各幅・履歴長・候補にウォームアップ1回と計測5回。発話の可変行高と公開テーマ・入退出・沈黙を含む。表は初期描画行数とログの内部スクロール高（CSS px）。

| 画面 | 公開イベント総数 | 基点1,000件 | 候補100件 | 採用候補50件 |
| --- | ---: | ---: | ---: | ---: |
| 1182×832 | 2,042 | 995行 / 126,824 px | 95行 / 12,148 px | 48行 / 6,214 px |
| 1182×832 | 20,042 | 1,000行 / 127,547 px | 100行 / 12,871 px | 50行 / 6,505 px |
| 500×832 | 2,042 | 995行 / 179,964 px | 95行 / 17,179 px | 48行 / 8,754 px |
| 500×832 | 20,042 | 1,000行 / 181,134 px | 100行 / 18,223 px | 50行 / 9,160 px |
| 500×555 | 2,042 | 995行 / 179,964 px | 95行 / 17,179 px | 48行 / 8,754 px |
| 500×555 | 20,042 | 1,000行 / 181,134 px | 100行 / 18,223 px | 50行 / 9,160 px |

合成の公開イベント配列は基点457,101–460,839 B、100件候補44,179–46,117 B、50件候補22,241–23,161 B。50件候補で4回ページを追加した際の保持件数は100→150→150→150。画面には150行以下が残り、タブ往復後も同じ窓を復元した。3つの画面で最新の会話と状態・予算にアクセスでき、ログ高194–525 pxで内部スクロールを確認した。通常のスクロール距離と受け取る量が100件候補の約半分になる50件を選んだ。

Chromeの時間はローカルVite・Fake IPC・操作待ち込みの中央値／95パーセンタイル（ms）。20,042件、500×832の例。

| 方式 | 初回 | 連続更新 | 過去ページ追加 | タブ復帰 |
| --- | ---: | ---: | ---: | ---: |
| 基点1,000件 | 484.8 / 586.8 | 60.9 / 115.9 | — | 272.6 / 366.6 |
| 候補100件 | 430.2 / 449.8 | 27.4 / 37.3 | 116.0 / 184.9 | 218.8 / 316.1 |
| 候補50件 | 454.8 / 540.7 | 23.6 / 51.3 | 129.0 / 156.6 | 253.5 / 318.6 |

基点は過去ページ操作がないため、その時間は欠測。2,042件・500×832の初回中央値は50件344.2 ms、100件325.0 ms。時間差は画面条件によって変わり、上限は取得件数と幾何の比較で選んだ。共有Windowsホストで計測し、処理時間の採用しきい値は設けていない。

SQLite 3.49.1 の新規インメモリDBで各条件15回。非公開行が疎／密な区間と、末尾に非公開10,000件を挿入した条件を実行した。SQLは新方式の初回・過去取得で整数主キーの範囲検索になり、ソート用一時B-treeは発生しなかった。50件候補の直近取得は最大51行、公開列の投影は20,725–20,813 B。基点の1,000行は393,052–395,044 B。末尾10,000件の非公開行で丸めたSQLite VM命令数は約1,300から31,300へ増えた。取得行数が一定でも非公開行を読み飛ばす処理がある。SQLiteのタイミングはSQLのみで、Tauriの往復やReact描画を含まない。

## 回帰結果

| コマンド | 結果 |
| --- | --- |
| `cargo test --offline --locked -j 1 -p mederium-desktop --test resource_player` | 4件成功。Red では通常取得201件と上限50件の差で失敗。 |
| 既存デスクトップ単体テスト実行ファイル | Native変更 `0218e35` 時点のビルドを再利用。Windows CIと同じ8 MiBのスタックとローカルTCPを許可した実行で321件成功、27件は既定の除外。最新の公開履歴4件は上の統合後ビルドで検証。 |
| `npm test` / `npm run build` | 58件成功、通常フロントエンドビルド成功。 |
| `node node_modules/@playwright/test/cli.js test --workers=1` | Chromium実時間の全36件成功。旧実装のRed、タブ往復で取得が重なるRed、修正後の回帰を保存。 |
| `npm run test:resources-ui` | 観察・通常幅・狭幅を含む先行14–15件は成功。仮想時間の起動で一部の設定画面が結果を出力せず、20秒の一時コピーでも欠測。対応する設定画面は実時間の全36件で成功。 |
| `python scripts/test_tauri_startup.py` | 最新main取り込み後、4件成功。 |
| `python scripts/check_product.py` / `python scripts/check_docs.py` / 台帳スキーマ回帰 | すべて成功。台帳回帰12件。 |

## 情報境界のレビュー

照会は読み取り専用で、IPCで受け取る値は世界・場・カーソルのみ。カーソルは正の64ビット整数を表す正規形の文字列とし、UIのローカルコマンド許可に追加した。出力は既存の公開種別・可視性・フィールドの許可リストで選ぶ。正常沈黙の表示は固定文言。ターン実行、LLM入力、記憶、精算、エクスポートのコードとSQLiteスキーマに差分はない。追加依存は0件。最近の公開窓を外れた正本を消去する処理はない。

## 再現

```powershell
$env:RUST_MIN_STACK = '8388608'
cargo test --offline --locked -p mederium-desktop --test resource_player
cargo test --offline --locked --workspace
cargo test --offline --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib actual_registry
npm test
npm run build
$env:MEDERIUM_PLAYWRIGHT_CHANNEL = 'chrome'
node node_modules/@playwright/test/cli.js test --workers=1
npm run test:resources-ui
python scripts/check_product.py
python scripts/check_docs.py
python scripts/test_tauri_startup.py
```

SQL比較は [measure_sql.py](../../../verification/observation-paging/measure_sql.py)、Chrome比較は [measure_browser.mjs](../../../verification/observation-paging/measure_browser.mjs)。Chrome比較用に基点を別のフォルダへ展開し、合成fixture `ui/tests/fixtures/resource-ui.html` だけを同じものにする。計測は基点の画面と現行候補を通常の React エントリから起動する。

```powershell
$base = 'f23b7bbf258a687ae2e2ebb99c8541b82bd963e5'
$dest = '.workflow-state/observation-paging'
New-Item -ItemType Directory -Force $dest
git archive --format=zip --output="$dest/baseline.zip" $base
Expand-Archive -LiteralPath "$dest/baseline.zip" -DestinationPath "$dest/baseline"
Copy-Item -LiteralPath ui/tests/fixtures/resource-ui.html -Destination "$dest/baseline/ui/tests/fixtures/resource-ui.html"
python verification/observation-paging/measure_sql.py $base "$dest/sql.json"
node verification/observation-paging/measure_browser.mjs "$dest/baseline" "$dest/browser.json"
```

## 残る確認

初回のRust全体回帰はサンドボックスのローカルTCP／Windows試験フォルダ制限で33件が失敗した。既存の実行ファイルを再試行した際の既定スタック不足は、CIと同じ設定にして解消した。最新版の全Rust回帰とTauri IPCモックは別のRustコンパイル／リンクが続き、同時に重いビルドを行わない条件のため待機枠内に開始できなかった。アダプターのFake試験とIPC登録・権限の静的検査は成功した。

実ユーザーデータ、実LLM・有料API、配布物、実際のWindows WebView2上での手動操作、他OSは対象外。レビュー、PR、マージとマージ後回帰は今回のローカル実装とは別工程。
