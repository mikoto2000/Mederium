# Phase B / IMP-044 実行記録

base main15644fb、専用codex/imp-044-immutable-definitions。AはPR32/33統合・回帰・cleanup済み。本フェーズはC0を開始せずWORLD/SOUL不変化だけを扱う。

## TDDと局所検証

- domainの新規則未定義Red→Green。
- native直接DTO/queue/pending/SQLite差替えの失敗確認→Green。履歴・個別経験・MemoryHead・現在行動保持、file再起動も検証。
- UI登録後本文textareaありのRed→Green、元CRLF本文保持/設定変更/PLACE編集を実ブラウザ確認。
- サンプルdraft API未定義Red→Green、空名の不正サンプルが通るRed→既存domain検証でGreen。読込みだけでは未登録、確定保存atomic、既存世界への再登録拒否。
- 実Tauri command registryのsave_world/save_agentから本文差替え拒否。memory_storage26件、model_contract_storage7件も通過（サンプル追加前の段階。最終workspaceで再検証）。
- UI static80件、native immutable_definitions6件、実Chromium4条件通過。最終HEADの全CIは下に追記する。

テスト互換変更: 設定revision stale試験はSOUL変更から名前変更へ移し、競合検出を維持。旧schema37のfixtureは39triggerを除去して38/39を再適用する。100turnの記憶campaignとnative通信fixtureはSOULマーカーを登録前draftで指定する。campaign途中の旧人格変更は名前/モデルの変更に置換し、固定SOULと過去記憶を併用する検証を維持する。

sandbox内の初回workspaceは通信fixtureの接続制限9件と、旧campaignの登録後SOUL変更1件で失敗。後者を新規則へ修正し、ローカル通信を許す実行環境で全体回帰を再実施する。Chromeもsandbox内起動失敗後、隔離プロファイルを使う同じ4条件をsandbox外で通過。失敗ログはworkflow記録へ保全。

## レビュー

新依存なし。domain/engine依存方向を維持。sample_definitionsは静的本文読取りのみ、load_samplesのvalueは固定構造/サイズ検証、既存世界へはConflict。安全エラーのみIPCへ返す。管理情報送信は元本文を保持。SQLite trigger自体の外部破壊は保護対象外。自己レビューであり第三者レビューの代替と呼ばない。

## 未検証・範囲

実LLM/有料APIなし、持続力評価はC2。ファイル取込/ZIP復元は未実装の契約レビューのみ。実機GUI起動/他OSは未検証。プロファイル以外の新しい診断GUI/世界切替/削除は追加しない。

## 最終CI・PR・main・cleanup

- 実装PR [#34](https://github.com/mikoto2000/Mederium/pull/34)、head `3b89ddfce0eb18641da41139bdf3a152c8a9df3c`、通常merge main `c9c88fc3cc4095275986dcc917061236d5c836ba`。expected headを固定し、保護迂回/強制mergeなし。
- [CI manifest](CI_RESULTS.json): 同じclean HEADで標準48工程を全実行・成功、開始/終了HEAD一致。Rust標準477件成功/0失敗（ignored15は別途ローカル明示試験・実API等であり未実行を合格へ合算しない）、UI80件、実Chromium4条件、通常/DEV×Debug/Releaseのビルド/登録/計測、Clippy、ローカルTLS/native、文書/台帳/隔離安全性を確認した。
- Hosted Documentation/Product Foundationはdisabled_manually、check-runsは0。READMEの常設local CI方針を使用し、過去PRの個別例外を流用しない。自己レビューで重大未解決指摘なし。GitHub reviews/threadsなし、独立第三者レビュー未実施。
- 元worktreeのclean mainをfast-forwardし、`git diff --exit-code 3b89ddf HEAD`でtree完全一致。mainでRust全回帰/UI80件/製品境界/文書検査に成功、main clean。全構成buildは同一treeの上記CIで検証済み。
- IMP-044は採否=採用を維持、対応=完了へ。対象はWindows Alphaの登録定義固定。持続力評価の実装・品質やZIPランタイム/他OS/実機GUIは未実施と分ける。
- 最終記録はmain統合・回帰後の文書専用追補PRへ保存する。追補main確認と専用worktree/ローカル2branch削除の結果は同PRおよびroot作業記録へ追記する。C0はB後片付け完了後。

実装コミット: dd9d4a5 domain、e5ee30b native/SQLite/UI、1236309サンプル確認とfixture初期登録、3b89ddf仕様/受入条件とcampaign変更後の所有者対応。

ローカル証跡はroot `.workflow-state/imp-044/ci-3b89ddf-pwsh/summary.json`と全step log、main-product-tests.log、main-ui-tests.log、各Red/Green/実行環境失敗log、state.mdに保持する。初回Windows PowerShell 5でのCI起動は配列引数伝達に失敗してrust-format前に終了し、同HEADをPowerShell 7 (`pwsh -NoProfile -File scripts/local_ci.ps1 ...`)で全48工程成功。途中失敗を成功扱いにせず保全する。
