# Phase 0 実行記録

2026-11-28、Windows11 AMD64。コマンドはリポジトリ root 基準（npmのみprefixまたは専用cwd）。安全な要約を保持し、個人のパス・生HTTPヘッダー・OSログ・生providerエラーは保存しない。

| コマンド・対象 | 期待 | 実測 |
|---|---|---|
| `python -m unittest discover -s verification/phase-0/logic -v` | 会計/状態/記憶/復元の不変条件 | 18 tests PASS |
| `cargo test --manifest-path verification/phase-0/native/Cargo.toml --locked` | SQLx/HTTP/資格情報 | 4 tests PASS、0 failed、実行約0.11秒（build除く）。最初sandboxでSQLxのみ成功、socket10013/keystore5拒否、権限切替で成功 |
| `cargo test --manifest-path verification/phase-0/boundaries/Cargo.toml --locked` | 3crate依存・fake交換 | 1 test PASS |
| `cargo build --manifest-path verification/phase-0/tauri-security/Cargo.toml --locked` | Windows Tauri build | PASS。初回Windows icon欠落をbuild内生成resourceで修正 |
| `verification/phase-0/tauri-security/target/debug/mederium-phase0-webview-probe.exe` | 非表示WebView security | 最終12/12 PASS、exit0。初回8/8後、資産再build前は11項目で期待件数12に不一致、最終資産で再buildし全true |
| `npm test --prefix verification/phase-0/ui-contract` | fake service/Markdown拒否 | 2 tests PASS、0 failed |
| `python verification/phase-0/measure.py` | 3/20人格入力サイズ | 合成27633/27830 bytes、repoサンプル+合成履歴9373/9397/9394 bytes。tokenizer未実測 |
| `npm audit --registry https://registry.npmjs.org --json` | advisory照会 | 87依存、既知0件。既定mirrorは400、公式registryで再実施 |
| `python verification/phase-0/audit_osv.py` | Rust lock一意依存監査 | 505 packages、3packageに4ID（glibの2IDは同一問題）、内容はV07 |
| `python verification/phase-0/inventory.py` | 推移license/MSRV | 2lock計643行（一意505）。初回3未取得manifest、fetch後再生成、未取得0 |
| `python scripts/check_docs.py` / `git diff --check` | 文書整合 | 77 Markdown/31 AC対応/19指摘/40未決ID/12結果、PASS。diff whitespace PASS |

TDD: 初回review5テストはstubで9失敗、Green5成功。予約/guard/fragment/ZIP/revisionの追加はstubで5失敗+1error後Green6成功。memory CAS/有限性はstubで2失敗後Green2成功。runtime並行SQLiteはsandbox TEMP書込拒否で失敗し、workspace配下のTemporaryDirectoryへ限定後成功。OS実機/ライセンス/SSR adapter例には形式的なRedを要求しない。最初のnative ready stubは実装検証にならないため削除し、実adapter試験に置換した。probeのテストのみで製品TDD完了とはしない。

最終レビューで未吸収債務による無料推論停止も追加。Redはdebt引数未対応の1error、Greenは6件成功（review群）。全体18件へ増加。

Gitの最初のtest commitにPython cacheが入り、直後の `1592264` で削除とignoreを追加した。最終treeにcache/ビルド/DBは含まない。fixtureのダミー以外に秘密は使用しない。製品テストbridgeは製品自体が未作成のため検証不能、現treeではverification外にbridge実装なし。

WebView終了時にclass unregister警告1412が出た。securityの自己検査終了コードとは区別し、配布時の終了処理品質は未確認。hardlink非対応によるincremental cacheコピー警告も機能試験不合格には数えない。

初回PR CIは追加した12結果ファイルのEOF余分空行でwhitespace失敗。文書末尾を修正しcheckerにも追加した。未commit差分だけの検査に加え、`git diff --check origin/main`でPR全体を確認する。製品機能の不合格とは区別する。

最終自己レビューでキャンセル検証を補強した。mockがリクエスト受信した後、応答待ちのHTTPクライアントtaskをabortしてJoinError::is_cancelledを直接確認する。サーバーtaskのabortだけをHTTPキャンセル成功とはしない。中止は利用者側待機の終了で、provider処理停止・無課金の証拠にはならない。

記憶triggerの定数比較も実際のprobe関数へ置換。99/100turn、20%選択、100未満のtoken超過、固定部分過大を入力して判定を確認。Red1失敗→Green。例示値の算術比較だけを判定ロジックの検証に数えない。

PR #3マージ後の正本照合でschedulerの期待値誤りを検出。正本はmax(前開始+間隔,前完了)であり、完了後にさらに180秒待つ仕様ではない。後続PRでhelperと期待値を訂正。Redでは旧780が期待600に失敗、Greenでは600秒推論なら600で次開始・100秒推論なら180で開始を確認。全18件PASS、確定R02/AC02/既存設計は変更なし。

同じ照合でH-08の旧表も修正。管理適用のcommitと公開/経験のcommitを同一視せず、EVENT_CATALOGのThemeIntroduced/AgentJoined/Leftはpublication_pending消費時の原子性と明記。ARCHITECTURE/UIの「次境界」も管理安全境界と明示し、予算待ちで即時適用する確定済み対応へ揃えた。

横断照合ではUI値域表の「予算0は活動不可」をAGENT活動予算0と確認済無料のapp/world金銭0へ分離。D07の旧definitions限定も、前回承認されたfull閲覧復元＋永続guardへ整合した。checkerにこれら旧表現の再混入検査を追加。Q22も承認済み設計と未検証品質を区別した。新たなプロダクト仕様変更ではない。
