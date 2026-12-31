# #329 500ターン合成 HTTP と幅390pxの箱庭

旧基点は `0d222b18cac505e5ebdf5dc63df27e8a7912ccef`、調査開始時の公開 main は `22d8b4d94ee1c511edd3ecf6b0703c370fba628f`。#315 が入った `686cc110ef7342312401574521938ec5b0c10943` に候補を載せ替えた。#315 の差分に Rust とロックファイルの変更はない。検証したコードは `codex/issue-329-synthetic-regression` の `5cec0698f65a037eee21721936687f2fab20c388`。 [#329](https://github.com/mikoto2000/Mederium/issues/329) · [#318 の先行記録](../issue-318/RUN_RESULTS.md) · [#315 の検証](../issue-315/RUN_RESULTS.md)

互換 HTTP は R33 / AC95・AC96・AC98〜100、箱庭は R46 / AC137 と #307 の配置・操作条件を対象にした。通常観察のツリーと複数場は #318 の関連回帰として確認した。 [受け入れ条件](../../quality/ACCEPTANCE_CRITERIA.md) · [#307](https://github.com/mikoto2000/Mederium/issues/307)

## 500ターン合成 HTTP

Windows x64（10.0.26300）、Rust 1.99.1、ロック済み依存、`RUST_MIN_STACK=33554432`。各試行は新規のユニットテストプロセスで、合成メモリー SQLite、固定の抽選入力、180秒刻みの試験時計、OS が割り当てたループバックポートを使用した。通常構成の `approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count` を各基点につき3回実行した。比較時は両基点に同一の一時診断を入れ、TCP 接続一覧は合成待受に関係する状態とホスト全体の件数だけを記録した。並行した UI 試験の接続はホスト全体の集計に含まれる。

| 構成 | 回 | 結果 | 経過 |
| --- | --- | --- | ---: |
| 旧基点 | 1 | 正常500ターン、HTTP 応答504件 | 97.22秒 |
| 旧基点 | 2 | 正常500ターン、HTTP 応答504件 | 96.67秒 |
| 旧基点 | 3 | 正常500ターン、HTTP 応答504件 | 106.47秒 |
| 調査開始時 main | 1 | 正常500ターン、HTTP 応答504件 | 116.48秒 |
| 調査開始時 main | 2 | 正常500ターン、HTTP 応答504件 | 122.36秒 |
| 調査開始時 main | 3 | `turn=231` で `Transport(Connect)`。判断要求235を未受付 | 47.22秒 |
| 修正候補、通常構成 | 1 | 正常500ターン、予算枯渇時の要求増分0、受付・応答件数と計上実績が一致 | 132.52秒 |
| 修正候補、RawWire（`experiment-dev`） | 1 | 正常500ターン、予算枯渇時の要求増分0、ソケットの受付と応答書込みは0件 | 105.33秒 |

main の3回目では受付・本文読取・応答書込みが234件まで完了した。次の判断要求は、合成サーバーが待受を続ける間に `SYN_SENT` のまま残った。reqwest の分類は `request=true, connect=true, dns=false, timeout=true`、I/O は `TimedOut`、生の OS エラー番号はなし。設定済みの10秒の TCP 接続期限と観測された待機時間は整合する。サーバータスクの終了記録はテスト失敗後だった。

失敗直前のサンプルでは、合成待受に関係する `TIME_WAIT` が225件、ホスト全体の TCP/IPv4 `TIME_WAIT` が1,207件だった。ホストの TCP/IPv4 動的ポート範囲は49,152からの16,384ポート。観測で確定した失敗点は TCP 接続確立で、SYN が完了しなかった要因と過去の失敗との同一性は未確認。旧基点での過去の接続失敗は今回の3回では再現しなかった。 [以前の375・408・453ターンの失敗](../issue-318/RUN_RESULTS.md)

候補のテストは、失敗時にサーバータスクの状態、受付・処理・応答書込み件数、最後の実行通番と用途を報告する。通常のループバックでは応答件数をソケットの受付件数と計上実績に照合し、予算枯渇時の要求件数が増えないことを検査する。RawWire では同じターン・会計アサーションを通し、ソケット受付と書込みの件数が0であることを照合する。上表の `turn` はテストの0始まりの値。 [互換 HTTP テスト](../../../crates/mederium-desktop/src/resource_driver/tests/registration_contracts.rs)

候補に含まれる Rust の関連試験は45件合格。互換 HTTP 21件、transport 17件、停止と再試行境界3件、経路承認と送信前の受付4件を個別に実行した。使用量 Unknown の保持、再送禁止、停止後の追加送信0、未承認経路と再起動後の承認ハンドル失効を確認した。

```powershell
$env:RUST_MIN_STACK = '33554432'
$issue329Test = 'approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count'
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib $issue329Test -- --test-threads=1
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib --features experiment-dev $issue329Test -- --test-threads=1
```

## 幅390pxの箱庭

旧基点と調査開始時 main の `npm run test:resources-ui` は、幅390pxの iframe で「世界のマークと選択ボタンが左ペインの53%を超える」という複合アサーションに失敗した。#307 の追加アイコンを含む実表示では、左ペイン132.59pxに対し選択ボタン53.59px（40.4%）、マーク12.23px、開閉26px、追加ボタン各32px。2つの追加ボタンの右端はともに125.59pxで、左ペインの `scrollWidth` と `clientWidth` はともに132pxだった。

既存仕様に沿って、選択ボタンのマーク、独立した開閉・選択・追加、追加ボタンの右端、横方向の収まりを検査する。直接390pxを指定した Chrome では、長い世界名のアクセシブル名、各ボタンのクリック可能性、キーボードでの開閉と選択、場追加のフォーカス表示・フォームへの移動・取消後の復帰を確認した。候補の差分はテストに限定した。 [箱庭の Playwright 試験](../../../ui/tests/e2e/garden-additions.spec.mjs)

#315 統合後の Chrome Playwright は、箱庭、通常観察のツリー、観察仲間、設定と入出力の52件が合格。Chrome の標準レイアウト一括入口は390pxの `navigation` と1182px・500pxの `multi-scope` を含む20ケースを通過し、`reasoning` の結果を返さず終了した。同じ24シナリオを実時間の Chrome で再検証し、全件が合格した。Chrome は159.0.8154.113、Node.js は24.22.1。UI 単体78件、通常版の UI ビルド、UI の整形、製品境界と文書検査、改善台帳の契約12件が合格した。

## 安全性と証跡

差分は合成テストと記録のみ。製品の接続、再送、タイムアウト、承認、予算、停止、資格情報と内部情報の境界を変更する差分は0件。合成 HTTP の診断は状態・件数・用途・エラー型に限定した。依存関係とライセンスの追加は0件。

専用 worktree の `.workflow-state/issue-329/` に、各基点と候補の `*-http-*.log` と TCP 集計の `*-http-*.json`、390pxの失敗・修正後結果、統合後の Playwright と実時間のレイアウト結果を保存した。外部送信を伴う試験、Rust ワークスペース全体、実 WebView2、OS 表示倍率、全OS、リモート CI は今回の検証範囲外。最終確認時の公開 main は #315 統合時の SHA と一致し、#313 との統合回帰は未実施。
