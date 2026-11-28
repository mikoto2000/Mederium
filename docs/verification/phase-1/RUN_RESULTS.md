# Phase 1 実行記録（作業中）

base `6a77ca83aff89414087a3f42490035cbe5a20454`。Windows x64、Rust 1.99.1、Node 24.22.1、Python 3.12.10。今回の依頼は[ALPHA_TASK](../../development/ALPHA_TASK.md)。まだPhase 1完了とは判定していない。

## Red → Green の証拠

| 対象 | Red | Green |
|---|---|---|
| 元気固定容量 | `energy`が0を返すstub、期待80でassertion failure | domain unit PASS、overflow/負残量/B0を含む |
| SQLite基盤 | 接続/予約/精算stubのStorageエラーで6件失敗 | accounting integration 6 PASS |
| 設定・秘密URL拒否 | save/catalog stubがStorageを返し2件失敗 | configuration integration 2 PASS |
| UI導線 | 「準備中」のstubでキャッチコピー/導線が不在 | React SSR 2 PASS、型検査とVite build PASS |
| Fake Gateway | GateClosed stubで正常応答/予算拒否の2件が失敗 | native storeとFakeで2 PASS。予約/intent/guardを経て推論し同ID再送0 |

追加回帰として精算entry挿入失敗のtriggerによるtransaction全rollback、予約後のguard追加、OSプロセス間lock（別プロセス拒否/owner終了後再取得）を確認した。固定sourceでのworkspace回帰はPASS。ファイルDBの定義保存/再open/Paused復元もPASS。予約直後・intent直後・部分精算後に子プロセスをexit(71)で終了させる3経路もPASS（デストラクタ/正常closeなし）。通常試験に有料API・実LLM・実キーは一切使用していない。

Windowsダミー資格情報テストを明示的に実行しPASS（Local persistence、別connection revisionから取得不可、専用dummyの削除）。実キーは扱っていない。旧Phase 0のPython18回帰もPASS。

製品コマンド登録を使ったMockRuntime IPC試験はPASS（snapshot、外部origin拒否、get_credential/report/shell拒否、set_credential=GateClosed、秘密sentinelを返さない）。この試験はRust cfg(test)だけで、製品に報告bridgeを追加しない。初回Windows loader errorはCommon Controls v6 manifestがtest exeに付かなかったためで、同manifestを全実行targetへlinkして解消した。通常権限asInvokerを維持する。

初回の埋込なしdebug実行が他アプリのdev port1420を読んだため、そのMederiumだけを閉じた。dev portを1426/strictPortに変更し、通常の再現手順はcustom-protocolによる埋込buildとした。他プロジェクトやそのserverは変更していない。

## Windows実画面の確認

`cargo build -p mederium-desktop --features desktop-shell,custom-protocol --offline`で埋込版をbuildして起動。computer-useによる実WebView操作で以下を確認した（ブラウザの代替mockではない）。

1. `http://tauri.localhost/`からMederiumを表示し、費用/キー保管未解放の表示を確認。
2. サンプル世界/場/アリス・ルナ・シオンを画面から登録。
3. M01で世界名を編集して保存。
4. アプリを終了・再起動し、同じ3人格と編集した世界名を確認。Paused/自動再開なし。
5. M06で利用者が許可したLANのURLと認証なしを登録し、保存済みカードを確認。登録は推論を起動しない。
6. 検証用アプリを終了。他アプリやサーバーの設定は変更していない。

サンプルから開始し全Markdown手書きを必須としない導線を確認。モデルprofile/agent紐付けの保存はnative統合試験で確認し、全フォームのキーボード/エラー/未保存/拡大/全26画面のE2E達成とはしない。登録成功後の新規フォームは新draftへ切り替え、失敗時は入力を保持する。

`cargo clippy --workspace --all-targets --offline -- -D warnings`: PASS。Rust/JSの全lock依存のlicense宣言を棚卸し。OSV通知のglib/chrono/proc-macro-errorはWindowsの`cargo tree --target x86_64-pc-windows-msvc --features desktop-shell -i ...`でいずれも到達なし。

## 安全性・残件

- G1: 作業中。純粋domain/engine、set-only adapter、atomic予約/送信意図/部分精算/guard/復旧を構築。OSダミーと製品登録のMockRuntime IPCはPASS。実キー保管と実送信は製品IPCで無効。OS拒否/lock全行列とrelease IPCは未完了。
- G2: 2プロセスの同一保存先排他はPASS。実sleep、実行中turn/commitとの復帰は未検証。自動連続実行は未解放。
- G3/G4: 対象phase前。実通信・全会計・記憶圧縮は未実装/未解放。
- G5: 完全ZIPは未実装。Phase 0のvalidate_zipは転用していない。M-11はPhase 5へ。
- G6: Linux native禁止を維持。macOS未検証。公開配布なし。
- M-12: 別pool接続で並行同revision/新旧revision、重複/矛盾/遅延/部分/差分訂正/二重解放/SQL失敗rollbackを確認。期間会計全体はPhase 3、電源断は未検証。

バイナリ/DB/資格情報/環境設定はGitへ追加しない。依存棚卸しと採用理由は[DEPENDENCY_POLICY](../../development/DEPENDENCY_POLICY.md)。最終のCI/PR/merge/cleanupは確認後に記録する。

自己レビューは[SECURITY_REVIEW](SECURITY_REVIEW.md)。外部承認/全gateの達成宣言とはしない。現在の成果はWindowsの設定・永続・安全な基盤であり、実キー保管/実送信/連続ターン/全会計/記憶/Alphaは未解放・後続phase。P2へはfake経路を追加できるが、G2未達の自動連続実行は解放しない。

許可された無課金LANの3推論は[Phase 0補完](../phase-0/LAN_SUPPLEMENT.md)に分離。製品からの実LLM呼出しは0回、製品gateは未解放。

## PR/CIの追跡

[PR #5](https://github.com/mikoto2000/Mederium/pull/5)。初回head `2b25fdd`のCIで、親Cargo workspace追加によるP0 native/tauri-securityの所属誤認と、初期commitのCargo.toml末尾空行を検出した。root workspaceのexcludeに隔離probeを明記し、不要空行を除去。両probeのlocked/offline metadataと、main基準の全PR差分whitespaceを確認し、新headでCIを再確認する。検査をskip/無効化していない。

次head `edb60ef`では製品Rust全回帰/Reactと文書検証がCIでPASSし、Windows checkoutのCRLF変換によるPrettier差を検出した。.gitattributesでtextのLFを明示し、PNG等のbinaryを除外した。formatterの検査条件は緩和しない。

head `6e06c62`ではDocumentation/windows-probes/windows-foundationがすべてPASS。製品のrelease最適化でも実コマンド登録のMockRuntime試験は4 PASS/1 ignored（OS dummyは別実施）だった。実release WebViewの全行列とは区別する。

資格情報エラーの追加TDD: `os_result`不在のコンパイル失敗を確認後、OS errorを一律`CredentialUnavailable`へ変換する共通関数を実装。PlatformFailure/NoStorageAccess/NoEntry/BadEncoding/BadDataFormat/BadStoreFormat/TooLong/Invalid/Ambiguous/NoDefaultStore/NotSupportedByStoreの11分類へdummy sentinelを注入し、詳細が戻らないことを確認。不正revisionのdeleteもOS呼出し前に拒否。通常実行3 PASS/OS dummy 1 ignored。この注入試験は実OSをlock/拒否状態にした実測の代用ではなく、その残条件と製品gateは維持する。
