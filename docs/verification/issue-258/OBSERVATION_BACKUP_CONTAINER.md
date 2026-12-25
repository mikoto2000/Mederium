# Issue #258 第2段階 観察状態バックアップ（論理コンテナ）検証

2026-12-25、第2段階のうち論理コンテナの層を実装した。

## 実装した範囲

- `crates/mederium-desktop/src/observation_backup.rs`
  - 閉じた manifest（`format` / `formatVersion` / `scope` / `packageId` / `source` / `committedAt` / `files`）
  - 論理 ZIP の書き出しと、manifest に基づく厳密な検証付き読み取り
  - 正準相対パス、重複・大小文字衝突、未宣言項目、レコード件数・サイズ・SHA-256 の不一致、切り詰めの拒否
  - 上限（96 MiB、型付きレコード100万件、4096項目）は初版候補
- 利用者判断により、エクスポート時の暗号化は行わない。

## 実行した検証

`cargo test -p mederium-desktop --lib observation_backup` の結果は 9 passed; 0 failed（2026-12-25、`F:/project/mederium/target` 共有でコンパイル含め 1m27s）。

- 往復の一致（manifest・各論理ファイル）
- 未知の形式版の拒否
- 親参照・絶対パス・大文字・連続スラッシュの拒否
- manifest と同名パスの拒否
- 未宣言項目・欠損・ハッシュ不一致・件数不一致・切り詰めの拒否

## 未検証・残り

- 確定観察状態の捕捉（停止境界・未確定検出）
- 新世界への一括受入とロールバック、冪等性
- 参考消費履歴の復元と表示、予算の分離
- 通常 UI と Native 入口の配線
- 暗号化前提の設計記述と利用者判断の整合の詳細化
- 独立レビュー、負荷測定、実機操作確認
