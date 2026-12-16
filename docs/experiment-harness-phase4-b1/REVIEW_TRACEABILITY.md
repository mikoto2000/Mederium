# 受入条件とレビュー指摘

|受入条件|主な証跡|判定の前提|
|---|---|---|
|1–5、17|[両版の正常対照と研究容器の open](PERSISTENCE_FORMAT.md)、`research_format_open.rs`|独立形式。所有ロックは別扱い|
|6–7|[入力契約](RESEARCH_SEED_CONTRACT.md)、共通ベクトル、Rust/Python 負例|製品コマンドでの等価性は B2|
|8–9|[導入と復旧](INITIALIZATION_AND_RECOVERY.md)、`research_store::tests`|同期段階の故障注入はプロセス／電源断の保証と区別|
|10–13|研究初期観測、通常観測 v3 の既存回帰|座標と増分を分離し、正規評価・usage は欠測と区別|
|14–15|[Native の許可リストと Python の拒否](EXECUTION_DENIAL.md)|控えた操作は正規の通信・進行まで到達しない|
|16|[IR-06 の実入口と正負の計測](IR06_EVIDENCE.md)、正規名前空間への不在、ファイル差分|37点の到達0と、永続ファイルの不変を個別に照合。旧 DEV の互換証跡は実バイナリ負例で確認|
|18–20|feature 境界、既存回帰、B2 への引継ぎ|既存 grant／lease、見積り、Unknown、最終送信は従来経路に限定|
|21–22|本資料、ソースとテスト、Issue #147、実装ドラフト PR|正式完了は独立レビューと main 統合後|

P4A-IR-01 は研究指定の状態と正規実績の分離、P4A-IR-02 は実行拒否、P4A-IR-06 は外部台帳・資格情報への副作用前拒否、P4A-IR-07 は旧版 open の副作用測定に対応する。既存契約の変更点は DEV で明示された新しい起動契約だけ。通常 open、定義 v2、観測 v3、checkpoint compatibleBuild、予算、停止、同一 execution ID の再送禁止、Unknown 保全、ユーザー向け公開境界は既存経路を維持する。

P4A-IR-01・02・07 は既存 CLOSED を維持する。P4B1-IR-01〜03 は対応済み・独立再レビュー待ち。P4A-IR-06 は実装検証結果を提出し、正式なクローズは独立再レビュー後に判断する。各指摘の Red・Green と確認事項は [独立レビュー対応](INDEPENDENT_REVIEW_RESPONSE.md)を参照。

新規依存なし。既存の `serde`、`uuid`、`sha2`、`base64`、`windows-sys` と Python 標準ライブラリを使用し、マニフェスト・lockfile・ライセンス構成の差分はない。
