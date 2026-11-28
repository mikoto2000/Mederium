# V08 境界

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: NFR01 / AC14 / C14。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 境界に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: boundaries Cargo workspace、ui-contract。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

3 Crate 最小probeのdomainは依存0、engineはdomainのみ、driverはengineのみ。2つのfake Storeで同じ元気計算。React ViewをTauri globalなしのApplicationService fakeでSSR成功。

## 未検証・残余リスク

完全なengine effect契約、実ストレージ間同値、実IPC ApplicationService、非同期 cancellation/lifetime、Web/WASMは未検証。小さな型のコンパイルで移植全体を保証しない。

## 設計反映と判断根拠

2crateならengine/domain境界の検査が弱く、6crateなら小規模MVPに過剰。3crate維持。engine公開型をRust標準/独自DTOに限定、Tokio/SQLx/OS型をnativeへ閉じる。

公式資料・正本: [ADR0009](../../adr/0009-platform-independence.md)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1で依存graph lintとfake contractを製品へ導入。Web/WASM buildを開始しない。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

