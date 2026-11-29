# 通常版UI改善の実行記録

対象: R06/R08/R14/R15/R16/R21/NFR02、AC45〜47、IMP-027。[全画面レビュー](../../ui/PLAYER_UI_REVIEW.md)が採否と未実装範囲を定める。

専用worktree: `codex/playable-ui`、base `5e1286f`（Phase 4マージ後）。GitHub Actionsは利用者指示どおり停止し、ローカルCIを代替とする。新しい実API試験は実施しない。

## TDDと検証

- 空の参照元によるモデル登録のRed→Green、文脈と最大出力の大小関係は維持。
- endpointモデルmetadataのパーサーをRed→Green。ID/既知上限だけを取得し、未確認能力を推測しない。
- 記憶整理の正常時非表示・内部情報非表示のUIテストを3件Redで確認後に修正。
- rendererの内部復旧上限拒否テストでSerde unit variantの余剰field受理を検出。deny_unknown_fields付きの入力structへ修正しGreen。
- 元気の再公開をUI/native双方でRed→Green。本人の内部処理段階は非公開を維持。
- 通常IPCのモック/モード/DEV権限制御、未設定での開始拒否、同commandの失敗receipt保持、生成/会計0件を確認。
- 外部APIを使わないlocalhost fixtureで単一GET /models、本文なし、redirectなし、資格情報echo拒否を検証。制限されたsandboxでの接続失敗は合格にせず、許可されたローカル通信環境で再実行する。

実装・レビューは[PR #13](https://github.com/mikoto2000/Mederium/pull/13)で追跡する。最終headのCI結果・マージSHA・マージ後回帰は同PRと保持したローカルCI reportで確認する。

## 実画面と機能確認（有限の架空データのみ）

Computer Useスキルで、専用worktreeのDebug保存先に初回サンプルを作成した。架空の接続先 `http://127.0.0.1:1/v1` とモデルのみを登録し、送信先承認・APIキー保管・実推論は行っていない。利用者の既存ストアは開かず変更しない。

- 大きな開発ヘッダー/固定警告/フッター注意書きなし、版だけのフッター。
- サンプル→箱庭管理の世界/場所カード・住人グリッド、直接編集ダイアログ、開始不可の理由と設定への導線。
- 通常の世界編集は背景/名前/会話間隔だけ。記憶数/圧縮割合なし。
- モデルの任意メモを空欄で保存でき、保存で通信/進行しない。報告された文脈1,111,111・出力11,111,111で具体的上限を案内し値を保持する。
- 通常予算画面に記憶整理の運用カード/追加段階選択なし。費用・予算と利用明細は維持。
- `windows_native_player_start_selects_real_mode_and_preserves_control_replay`：localhostの固定モデルでStartの可否→明示開始→同ID再実行→1会話の公開・精算を確認。Mock初期設定から切替え、同IDで追加通信なし、他者秘密なし、旧mock会計消費0。
- DEV read-onlyテスト：現在世代で承認済みの上限8を表示し、元の128へ戻さない。UPDATE/DELETE拒否と通常/DEVの分離を維持。

UI 46件、memory player projection 3件、モデル一覧の経路/lease/非推論統合、上記Windows開始fixtureが合格。セキュリティの[自己レビュー](SECURITY_REVIEW.md)を実施。全47 IDの仕様レビューと、実装済み経路の実画面確認を区別する。全PNGのピクセル一致/全OS/新規実API/本番会話品質は未検証。

## 全CIと最終レビュー補正

head `7f9ea96b244d7818936daeb84aced836c3172376` は `scripts/local_ci.ps1` 全36項目に合格（Rust通常405件、UI44件、通常/DEV Debug+Release、権限分離、Clippy、localhost TLS/会話、文書と隔離安全回帰）。Actions2本は `disabled_manually` を維持。

最終レビューで、正常処理中のHeld予約にも精算フォームが出ること、料金区分とモデル登録の課金特性が不一致でも具体的案内がないこと、実行不可の表示に開発工程の文言が残ることを検出した。3件のRedを確認し、Pendingのフォームを除去、不一致はモデル設定への案内と保存前検証を追加、環境/時計の通知を平易な表現へ変更した。料金・予算・実行認可のnative規則は変更していない。UI46件がGreen。

この補正を含む最終コミットについても、clean HEAD固定で全36項目を実行し、PRへ対象SHAと結果を記録する。これは新しい実API試験ではなく、既存のlocalhost/fakeだけを使う検証である。
