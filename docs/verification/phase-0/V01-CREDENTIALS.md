# V01 資格情報

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R09 / AC09 / C30。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 資格情報に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: native の windows_dummy_credential_crud。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

Windows Credential Manager の専用ダミー CRUD・Local persistence・削除後取得拒否: PASS。サンドボックス内は OS error 5、権限切替後成功。

## 未検証・残余リスク

macOS Keychain / Linux Secret Service / ロック / 拒否 / 未提供 / 保存先変更 / 接続先変更 / セッションメモリ導線 / ログ・DB・ZIPへの注入経路は未実測。登録済み秘密を返す製品 IPC 自体は未実装。

## 設計反映と判断根拠

keyring-core 1.1.0 + windows-native-keyring-store 1.1.0。識別子は明示 target、persistence=Local、同一資格情報へのアクセスを直列化する。コア同梱 mock を秘密保存に使わない。

公式資料・正本: [keyring-core](https://docs.rs/keyring-core/1.1.0/keyring_core/)、[Windows store](https://docs.rs/windows-native-keyring-store/1.1.0/windows_native_keyring_store/)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 で製品 adapter の拒否・ロック・再取得禁止・秘密混入試験を通すまで実キー機能は無効。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

