# V07 依存・ライセンス

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: NFR01 / AC14。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 依存・ライセンスに関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: licenses.json、advisories.json、npm audit。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

Rust lock全体505一意packageのOSV照会でchrono保守停止、glib unsoundness（別IDは同一問題）、proc-macro-error保守停止を検出。npm audit公式registryは87依存・既知脆弱性0。Cargo audit自体は未導入。推移依存license/MSRVを棚卸し。

## 未検証・残余リスク

全LICENSE/NOTICEの配布物生成、全targetでの到達性解析、未利用optional依存の除外確認、全OSネイティブ共有ライブラリと脆弱性は未完。宣言licenseのみから完全適合とは判定しない。

## 設計反映と判断根拠

MIT/Apache系の選択肢とUnicode/ISC/BSD/Zlib等の通知、MPL2 file単位義務を区別。MPLはMITへ再licenseしない。Zustand/Vitest/ZIP Rust crateは今回使わず採用を保留。詳細候補表はSUMMARY。

公式資料・正本: [OSV API](https://google.github.io/osv.dev/post-v1-querybatch/)、[glib advisory](https://rustsec.org/advisories/RUSTSEC-2024-0429.html)、[chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)、[proc-macro-error](https://rustsec.org/advisories/RUSTSEC-2024-0370.html)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

Linux native実行・配布はglib対応（上流修正版/検証済patch/到達性と緩和の審査）まで禁止。P1純粋domainの着手は阻害しない。保守停止依存は新規直接採用せず、release前に推移依存解消を評価。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

