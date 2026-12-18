# #173 生成待機プロファイルの検証

[Issue #173](https://github.com/mikoto2000/Mederium/issues/173) / [PR #175](https://github.com/mikoto2000/Mederium/pull/175) / IMP-041 / R15 / AC70〜72 / ADR0018

- Red は未指定の Debug 起動でのログ欠落と、旧集計で生成待機の項目が欠けていることを確認した。
- 固定の偽応答で既定 120 秒と明示 180 秒の実効上限、HTTP 成功、全体タイムアウト、操作による中断、HTTP エラーを確認した。既存の接続先別設定の解決テストと、重複・欠損・旧形式の分析テストも通過した。
- 安全性レビューでは、送信境界で確定済みの上限と固定の終了値だけを追加し、送信本文、応答本文、URL、資格情報をログへ渡さないことを確認した。有限リング、キュー、保存先分離、通信許可、会計、再送の処理は既存の経路を使う。新規依存なし。
- 実LLM、配布アプリの手動操作、Windows以外での実機動作は未検証。

## 実行結果

GitHub Actions の Documentation と Product Foundation は停止中。リポジトリで承認済みの代替手順に沿い、ローカル検証と差分の自己レビューを実施した。

| 対象 | コマンド・結果 |
|---|---|
| Rust ワークスペース | `cargo test --workspace --locked` 526件合格・25件既定除外 |
| 起動設定 | Debug・Release それぞれの実プロセスで未指定・`0`・`1` を確認。Release は `cargo test --release --locked -p mederium-desktop --lib profile_environment` 2件合格 |
| 生成待機の分析 | `python -B -m unittest discover -s scripts -p test_profile_analysis.py -v` 2件合格 |
| 実験経路 | 実験ワーカー15件・実験DEVライブラリ326件・Python/Rust接続契約9件。600ターンの偽通信と固定ループバックHTTPSを含む |
| 通常デスクトップ | Tauriのコマンド登録を含むライブラリ285件、`desktop-shell,custom-protocol` ビルド、Tauri起動3件 |
| UI・静的検証 | UI54件・ブラウザー18例、フロントエンドビルド・書式、製品境界・文書・補助安全契約が合格 |

通常マージ `6c7983fdf08767c17c373ca1e7fd80f953999af3` と検証済み head `b593b61ba32a27fa989e37fb0957edb932251309` のtreeは完全に一致した。mainでプロファイル12件、接続先別の実効上限1件、分析2件、UI54件、製品境界・文書の回帰を再実行し、すべて成功した。
