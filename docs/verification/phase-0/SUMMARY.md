# 第2回レビュー・Phase 0 総合報告

## 16.1 総合結果

2026-11-28。追加5件は全てAcceptedとして先に設計修正した。前回14件/ADR0010・0011、180秒/100ターン/20%、Tauri/3Crate/actor/ApplicationServiceを維持。製品ひな形・本実装・製品migrationには未着手。

**Phase 1: CONDITIONAL GO。** Windowsの最小Tauri/OS store/SQLx/reqwestに成立性の実測根拠があり、純粋domain・ports・fake・Windows基盤へ進める。ただし今回Phase1は開始しない。全Vは複数観点の一部が未実測のためPARTIAL。未検証経路を製品で有効にする許可ではない。

重大残件はLinux glibのunsoundness、製品統合での会計crash/guard/秘密/最小権限、実sleep/排他。制限・解消条件は16.10。プロダクト仕様を変更する追加人間判断は現在不要。署名費用・追加OS実機確保・有料API品質試験は実施時に別判断が必要。

## 16.2 レビュー指摘対応

| ID | 妥当性判定 | 修正内容 | 検証結果 | 残件 |
|---|---|---|---|---|
| H-08 | Accepted | 管理安全境界、FIFO/revision、run_intent、公開待ち | 待機再開/Paused維持/全退出fake PASS | 実queue crash/sleep統合 |
| H-09 | Accepted | lifecycle外の永続scope guard、全入口検査 | 全状態×入口拒否、DB再open保持PASS | 製品scope CAS/送信直前race |
| M-08 | Accepted | 未吸収のみ繰越、未吸収優先減額・吸収済みのみ現在還元 | 債務A/B/C算術PASS | 追記台帳/周期全行列 |
| M-09 | Accepted | cap0/予約0/確認済無料/本人余力は可、負残高/guard不可 | 境界fake PASS | 実model無料確認 |
| M-10 | Accepted | 出典/日付/revision/検証区分付きprofile | Mock/Doc候補3例、SSR service PASS | 実provider/導入UX |

理由・対象ファイル・AC27〜31/C30〜34は[対応記録](../../quality/reviews/2026-11-28-basic-design-re-review.md)。前回AC16〜26/C16〜29は維持。

## 16.3 技術検証結果

詳細は[索引](README.md)。PASSはprobeの指定範囲だけで製品機能の合格ではない。

| ID | 検証項目 | 判定 | 実測環境 | 主な結果 | Phase 1への影響 |
|---|---|---|---|---|---|
| V01 | 資格情報 | PARTIAL | Windows11 AMD64 | dummy CRUD/Local保存/削除PASS | 製品失敗・漏洩行列後に実キー解放 |
| V02 | LLM | PARTIAL | reqwest loopback mock | JSON/usage/model指定、実LLM0回 | provider実対応はP3 gate |
| V03 | 会計 | PARTIAL | Python SQLite/SQLx | 並行原子予約/部分精算/債務A〜C | 製品crash行列まで有料送信禁止 |
| V04 | IPC/WebView | PARTIAL | Windows Tauri2 | 12項目PASS、SSR安全Markdown | 製品build/bridge検査必須 |
| V05 | scheduler | PARTIAL | fake clock | max(前開始+180,前完了)、600秒完了なら600で次開始、埋合せなし | 実sleep/排他前は自動実行不可 |
| V06 | OS/配布 | PARTIAL | Windows debug | 最小Tauri build/run | 未確認OS/配布を保証しない |
| V07 | 依存 | PARTIAL | lock/OSV/npm | Rust3package通知、npm既知0 | Linux実行gate、NOTICE審査 |
| V08 | 境界 | PARTIAL | Rust3crate/React SSR | domain依存0、fake交換 | 製品graph/contractをP1に追加 |
| V09 | 文脈/導入 | PARTIAL | 合成日本語 | 3/20名27633/27830bytes | tokenizer/UXまで上限候補維持 |
| V10 | network | PARTIAL | loopback/fake IP集合 | pin/no_proxy/redirect拒否/timeout | LAN/HTTPS全行列まで経路無効 |
| V11 | 記憶 | PARTIAL | SQLite/fake | scalar coverage/CAS/有限停止 | 復旧統合と品質評価を分離 |
| V12 | 復元 | PARTIAL | SQLite/ZIPモデル | guard/hash/path/revision | 完全portable機能はP5 |

## 16.4 LLM 接続互換性

| Provider / Endpoint | モデル | 接続 | 構造化出力 | Usage | 料金管理 | 検証状態 |
|---|---|---|---|---|---|---|
| 自作loopback mock | mock | reqwest実HTTP | fixture JSONのみ | 入力3/出力2fixture | 0、mock限定 | MockContractTested |
| OpenAI | gpt-4.1-mini | 未接続 | schema資料確認 | API資料のみ | 単価資料・要再確認 | DOC-VERIFIED、実互換未検証 |
| OpenRouter | 未選定 | 未接続 | model別確認要 | provider差確認要 | model/API価格確認要 | DOC-VERIFIED、実互換未検証 |
| llama.cpp | 未選定/GGUF | 未接続 | server/model別 | 設定差確認要 | 自己管理無料確認要 | DOC-VERIFIED、実互換未検証 |
| Ollama | gpt-oss:20b例 | 未接続 | endpoint/model別 | 未測定 | local経由cloudを無料扱いしない | DOC-VERIFIED、実互換未検証 |
| vLLM | 未選定 | 未接続 | backend/model別 | 未測定 | 配備条件確認要 | DOC-VERIFIED、実互換未検証 |

同梱候補は[model-profiles.json](../../../verification/phase-0/model-profiles.json)。OpenAIのcontext1047576/output32768と価格は[公式モデル資料](https://developers.openai.com/api/docs/models/gpt-4.1-mini)が根拠。未知parameter/tokenizerはnull/未検証、全例productionEnabled=false。更新は新revisionで過去実績を不変とする。API仕様確認と実モデル能力を混同しない。

## 16.5 対応 OS

| OS | CPU | ビルド | 起動 | キーストア | E2E | 配布 | 残件 |
|---|---|---|---|---|---|---|---|
| Windows11 | AMD64/MSVC | debug PASS | hidden WebView PASS | CRUD PASS | 自己検査12 PASS、native操作E2E未検証 | 未実施 | sleep/installer/release/署名 |
| macOS | arm64/x86_64候補 | 未検証 | 未検証 | 未検証 | 未検証 | 未実施 | 実機/Keychain/公証 |
| Linux | x86_64候補 | 未検証 | 未検証 | 未検証 | 未検証 | 未実施 | glib問題、実機/Secret Service |

[公式WebDriver資料](https://v2.tauri.app/develop/tests/webdriver/)はembedded方式で3OS、native tauri-driver単独はWindows/Linuxという区別。今回いずれも実E2E成功とは報告しない。実releaseは作成していない。

## 16.6 採用技術

製品採用版の最終確定ではなくprobe固定版または調査候補。lockごとのlicense/MSRVは[棚卸し](../../../verification/phase-0/licenses.json)。宣言MSRVは対応toolchainの上限ではなく、Rust1.99.1以外の組合せは未検証。

| 技術 | 採用候補バージョン | 採用理由 | 検証状態 | 残件 |
|---|---|---|---|---|
| Rust / cargo | 1.99.1 | installed | Windows build/test | toolchain固定/3OS |
| Tauri / build | 2.12.7 / 2.7.6 | 確定方針、MIT/Apache | Windows起動/IPC | Linux依存、release |
| Tokio | 1.54.1 | native async、MIT | HTTP/SQL使用 | domainへ依存禁止 |
| reqwest | 0.13.5 rustls+json/defaultなし | 接続制御 | pin/proxy/redirect/timeout | TLS/全timer/LAN |
| SQLx | 0.9.1 runtime-tokio+sqlite/defaultなし | transaction | rollback | schema/crash |
| SQLite | Python3.49.1 / libsqlite3-sys0.40.0 | local原子保存 | 一時DB | Rust link内engine版未取得 |
| keyring-core / Windows store | 1.1.0 / 1.1.0 | OS store分離 | Windows CRUD | 他OS store/失敗行列 |
| Serde / serde_json | 1.0.229 / 1.0.154 | DTO | native JSON | 秘密型Serialize禁止 |
| ZIP | Python stdlib probe / Rust版未確定 | 悪性entry機構 | 部分fixture | Rust crate/P5 |
| React / react-dom | 19.3.1、MIT | 確定UI | SSR | WebView統合 |
| TypeScript | 7.0.2候補、Apache2 | 型境界 | registryのみ | Vite組合せ未検証 |
| Vite | 8.4.0候補、MIT | UI build | registryのみ | TS/React integration |
| Zustand | 5.1.0候補、MIT | 必要性未確定 | 未導入 | 不要なら追加しない |
| react-markdown | 10.1.0、MIT | HTML/renderer制限 | SSR安全設定 | WebView/リンクUI |
| unittest / Rust test / node:test | Python3.12.10 / Rust1.99.1 / Node24.22.1 | 最小runner | 計25 tests PASS | 製品matrix |
| Vitest | 5.1.2候補、MIT | UI拡大時候補 | 未導入 | 必要性確認後 |
| WebdriverIO | 10.2.0候補、MIT | native E2E候補 | registry/資料のみ | Node24.22.1適合、bridge分離未測定 |

[glib RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html)は0.18.5に該当しLinux GTK系推移依存。修正版は0.20以上だがGTK3へ無理に差替えない。[chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)と[proc-macro-error](https://rustsec.org/advisories/RUSTSEC-2024-0370.html)は保守停止通知で脆弱性件数と区別。chronoはlockにあるが現在のprobe逆引きgraphでは出ず、unused/optionalをrelease時再確認。MPL2/Unicode等の義務をMIT表記で消さない。OR式は使用可能なlicenseを個別選択、全NOTICE適合は未完。

## 16.7 設計変更

H-08/09は状態・構成・DB・security・export・error・UI、M-08/09は会計・DB・event・LLM・UI、M-10はprofile/設定/UXへ反映。AC27〜31/C30〜34とtrace、結果12本/実行記録/本報告を追加。

ADR0012で実測範囲限定・Windowsから条件付き移行・解放gateを記録。keyring Local/明示target/直列化、Tauri custom command permission/CSP、未確認profile/候補値を具体化。raw8192/summary2048/depth16/calls128/timer600/1800/7200は品質・負荷妥当性確認済みではない。並列1を初期推奨とし製品固定仕様にはしない。

## 16.8 テスト・セキュリティ

[実行記録](RUN_RESULTS.md): 18 Python + 4 native + 1 boundary + 2 SSR tests、WebView12項目。適用可能範囲でRed/Greenを実施。OS/ライセンス調査は形式的Red対象外。実有料API0回、実LLM0回、承認記録/利用実績なし。

ダミーのみ使用、既存キー探索なし。環境固有mirror URLは公式registryへ正規化してnpm ci再現。cache/DB/buildを追跡しない。秘密返却コマンドなし、test bridgeはverificationのみ。今回の最終レビューは自己レビュー＋CIで、外部レビュアーの承認とは区別する。

電源断、実会計統合、実sleep/排他、TLS/DNS race、Linux、モデル品質は未確認。安全機構の成立性と製品全経路の証明を区別し、各Vの残余リスクをPASSへ丸めない。

## 16.9 Git 作業結果

base `0695525e68994c24974b529654234051accf4a9f`、branch `codex/phase-0-feasibility`、専用worktree `.worktrees/phase-0`。設計修正commitとprobe commitを分離。確定commit一覧/PR/CI/merge SHAはGit履歴とPR、最終チャット報告を正本とする（自己の最終SHAを文書へ埋め込む循環を避ける）。

終了時はmain回帰・merge後CIを確認しclean/mergedを照合してworktree/branchを削除する。実施状況は最終チャット報告に記す。未完なら完了と記載しない。

## 16.10 次の作業・解放条件

| Gate | 次工程で必要な証拠 | 未達時の利用制限 |
|---|---|---|
| G1 P1 foundation | 製品graph/fake/型付service、SQLite atomic intent/guard、set-onlyキー/失敗時メモリ明示/漏洩、IPC release検査 | 実キー保管・実送信なし。domain/ports/fake/Windows最小基盤のみ |
| G2 P1/P2 driver | datastore排他、実sleep中/推論中/commit中復帰、異常Paused/intent false、管理FIFO/revision/guard race | 自動連続実行なし |
| G3 P3 transmission | TLS・DNS/pin/URL-key binding/proxy/redirect/全timer、原子予約/部分精算/補充/債務訂正/Unknown/crash全行列 | LAN例外・未検証provider・有料送信無効。無料もguard迂回不可 |
| G4 P2/P4 memory | coverage/staging/追加予約/選択attempt+revision CAS/有限性/本人情報を製品DBで統合、品質は別評価 | 自動圧縮なし、原文/hold保全 |
| G5 P5 portability | full/definitions/参照件数/重複/別installation/会計非巻戻し/全秘密除外/悪性archive全行列 | 完全import/exportなし |
| G6 Linux/native release | glib上流修正/検証済patchまたは影響解析と緩和の審査、全license/NOTICE、各OS store/sleep/E2E/installer/署名 | Linux native実行・配布禁止、未検証OS/CPU保証なし |

既存P1〜P6の責務を維持し[実装計画](../../development/IMPLEMENTATION_PLAN.md)へgateを追加。有料品質検証はprovider/model/専用key/用途/回数/出力/費用/期限/停止条件の別許可後のみ。CONDITIONAL GOをその許可に代用しない。
