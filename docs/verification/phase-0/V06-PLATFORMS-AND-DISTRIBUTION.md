# V06 OS・配布

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R12,R13 / AC12,13。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: OS・配布に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: tauri-security Windows build/run、公式配布/E2E資料。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

Windows11 AMD64/MSVCで最小Tauri debug build/run成功。WebView2を実使用。配布なし。OS表はSUMMARY。

## 未検証・残余リスク

macOS/Linux build/run、installer install/uninstall、署名/公証、GitHub Releases、WebdriverIO native E2E、ARM64は未検証。実機がなく、公開releaseや購入は実施しない。

## 設計反映と判断根拠

Windows NSIS/MSI、macOS app/DMG、Linux deb/AppImageを候補として維持。署名証明書・Apple資格/公証費用は取得時の見積り判断待ち。現時点で金額を確定しない。embedded WebdriverIO候補は通常製品buildから外す。

公式資料・正本: [Tauri distribution](https://v2.tauri.app/distribute/)、[WebDriver](https://v2.tauri.app/develop/tests/webdriver/)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

Windows native基盤のみ条件付き。Linuxの依存unsoundness解消ゲートをV07に追加。他OSの実機を確保し、配布前にinstall/sleep/keystore/E2Eを実施。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

