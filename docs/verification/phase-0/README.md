# Phase 0 結果索引

2026-11-28。検証対象は main `0695525e68994c24974b529654234051accf4a9f` と本PRの隔離probe。追加5件の修正を `14ba6e7` で先に確定してから検証した。

**[総合報告・Phase 1判定](SUMMARY.md)**、[再現手順と実行記録](RUN_RESULTS.md)、[元の検証計画](../PHASE_0_PLAN.md)、[検証コード](../../../verification/phase-0/README.md)。

| ID | 結果 |
|---|---|
| V01 | [資格情報](V01-CREDENTIALS.md) |
| V02 | [LLM互換性](V02-LLM-COMPATIBILITY.md) |
| V03 | [会計](V03-BUDGET-ACCOUNTING.md) |
| V04 | [Tauri security](V04-TAURI-SECURITY.md) |
| V05 | [scheduler](V05-SCHEDULER.md) |
| V06 | [OS・配布](V06-PLATFORMS-AND-DISTRIBUTION.md) |
| V07 | [依存](V07-DEPENDENCIES.md) |
| V08 | [境界](V08-PLATFORM-INDEPENDENCE.md) |
| V09 | [文脈・導入](V09-CONTEXT-AND-ONBOARDING.md) |
| V10 | [network](V10-NETWORK-AND-TIMEOUT.md) |
| V11 | [記憶](V11-MEMORY.md) |
| V12 | [保留・復元](V12-RECOVERY-AND-PORTABILITY.md) |

PASSは指定環境の実測成功、PARTIALは一部のみ、DOC-VERIFIEDは資料確認、NOT-TESTEDは未実行、BLOCKEDは前提不足、DEFERREDは明示gateまで延期、FAILは実測不合格。全Vは複数条件を含むため総合PARTIALとし、内部のPASSを個別記録した。

環境: Windows 11 10.0.26300 / AMD64、Rust/cargo 1.99.1、MSVC、VS2022 Community、Node24.22.1/npm11.19.1/Python3.12.10、Python SQLite3.49.1。WebView2実使用、インストール候補157/158系。実使用runtimeの厳密版は取得未実施。macOS/Linux実機なし、WSL列挙はアクセス拒否。

有料LLM許可なし、既存LLMへの接続先指定なし。本物のキーを探索・読取しない。HTTPは新設loopback mockのみ、LAN構成変更なし。依存取得/公式資料/公開依存監査への通信は推論利用と別。OS資格情報は専用ダミーのみで試験後削除。
