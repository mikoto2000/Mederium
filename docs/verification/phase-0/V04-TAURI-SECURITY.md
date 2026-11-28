# V04 IPC・WebView

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R09 / AC09 / C01,C09。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: IPC・WebViewに関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: tauri-security、ui-contract/contract.test.mjs。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

Windows 非表示 WebView 起動。初回8項目PASS。最終12項目の結果はRUN_RESULTSを正本とする。React Markdown SSRでraw HTML・外部画像・リンクを生成しない設定PASS。

## 未検証・残余リスク

release最適化・配布物検査・実キーを扱う製品業務コマンド・ログ無害化全経路・他OS WebViewは未検証。存在しないplugin拒否と、導入済pluginのscope試験は別。

## 設計反映と判断根拠

AppManifest::commandsでcustom command permissionを生成しcapabilityへ許可業務だけ列挙。fs/http/shell pluginは導入しない。CSPにwildcardなし。外部遷移はnative navigation hookでも拒否。

公式資料・正本: [Tauri capabilities](https://v2.tauri.app/security/capabilities/)、[CSP](https://v2.tauri.app/security/csp/)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 製品の最小権限試験必須。test report bridge はverificationだけ、製品へのcopy禁止。製品buildにbridgeなしをP1/Releaseで機械検査。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

