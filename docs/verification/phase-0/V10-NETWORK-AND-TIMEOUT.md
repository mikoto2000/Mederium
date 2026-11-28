# V10 LAN・長時間推論

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R08,R09 / AC16 / C16。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: LAN・長時間推論に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: native reqwest tests、logic/test_runtime.py。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

probe.localを許可loopback SocketAddrへresolve固定しPOST成功、no_proxy、302を追跡せず返却、100ms全体timeout、task cancel成功。IPv4/IPv6 loopback/RFC1918/ULAの分類、混在global/空結果/IPv4 linklocal拒否を決定的試験。

## 未検証・残余リスク

実LAN/auth HTTP、mDNS解決、IPv6 ULA/linklocal interface、HTTPS自己署名拒否、DNS変化時の鍵binding、proxy環境注入、connect/first-byte/read各timer、180秒超の実HTTP負荷は未実測。mock hostname固定は実mDNSではない。

## 設計反映と判断根拠

reqwest clientはendpoint/承認revisionごとに構築、redirectなし/no_proxy/許可全IP集合検査/pinを必須化。HTTPキー例外は専用キー/明示承認/同一接続先だけ。600/1800/7200秒は未校正候補、今回は100msの機構検証のみ。

公式資料・正本: [reqwest builder](https://docs.rs/reqwest/0.13.5/reqwest/struct.ClientBuilder.html)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

未検証LAN経路は製品で無効。P3のDNS/IP/資格情報/HTTPS/全timer行列が通るまで有効化不可。ネットワーク構成変更なし。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

