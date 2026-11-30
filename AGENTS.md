# 開発指示

- 最初に README.md、docs/README.md、docs/development/DESIGN_TASK.md を読む。基本設計依頼の段階では本実装や Tauri ひな形作成をしない。
- 確定した企画仕様を守り、暫定案と未決事項を区別する。矛盾は OPEN_ISSUES.md に記録して提案を示す。勝手にスコープを拡張しない。
- 実装許可後は t_wada の TDD に従い Red → Green → Refactoring を短く回す。失敗するテストを先に確認し、小さなコミットを積む。
- フェーズごとに専用 Git worktree とブランチを作成し、検証、PR 作成、レビュー・CI 確認、マージ、マージ後回帰確認、worktree 削除まで行う。権限や CI が不足する場合は未完了として報告し、強制マージや他者の変更の破棄をしない。
- LLM、時計、乱数、ストレージを差し替え可能にする。通常テストは有料 API に接続しない。実 API テストは明示許可・予算設定を要する。
- API キーをログ、SQLite、テスト fixture、エクスポート、UI 返却値に含めない。任意コード実行をエージェントに提供しない。
- 変更した要件 ID、テスト結果、未検証事項、セキュリティレビュー結果を記録する。依存関係の必要性・ライセンスを確認する。
- MVP は Tauri v2 / Rust / React / TypeScript / SQLite / OS キーストアのデスクトップ版。将来の Web 版は追加候補であり、Tauri 採用を撤回しない。正本は docs/adr/0009-platform-independence.md と docs/product/PROPOSAL.md。
- ターン状態遷移、抽選、元気、予算、記憶、情報境界を含むドメインを Tauri・Tokio・SQLx・OS API から分離する。時計・乱数・副作用は入力/アダプター経由とし、React にルールを重複実装しない。
- React の画面はアプリケーションサービスを使い、Tauri API の直接呼出しを platform adapter に集約する。ZIP は実行環境非依存の版付き形式とし、API キー・アクセストークン・ストレージ資格情報を含めない。
- Web/WASM/IndexedDB/Fetch/OAuth PKCE/任意クラウド同期/BYOS は将来候補。今回も MVP でも実装しない。全依存の WASM 対応、同期プロトコル、プラグイン基盤を先取りせず、現在の差替えテストに必要な境界だけ設ける。
- ローカル保存とサンプルから開始できる導線を標準にし、Markdown 全手書き・クラウド設定を必須にしない。高度な設定は段階表示し、料金・送信先・安全制約は隠さない。

- 外部レビュー修正の正本は docs/quality/reviews/2026-11-28-basic-design-review.md。P0の隔離probeと製品の有料利用gateを区別し、実APIはどちらも別途明示許可が必要。設計修正のみの依頼ではprobeを実行しない。後続の2026-11-28依頼でPhase 0の隔離probe/テストは許可、製品ひな形/本実装・有料API包括利用は未許可。
- 同一execution IDの自動再送を禁止し、承認付き新ID/新予約の復旧と区別する。通信/結果/usageと口座別精算を分離し、Unknown保持や元記憶保全を迂回しない。

- 2026-11-28の後続依頼 [ALPHA_TASK](docs/development/ALPHA_TASK.md) によりPhase 1〜4の製品実装は許可された。上記の過去の未許可範囲をこの依頼内では置換する。実LLM/有料API利用許可は別であり未取得。G1〜G6の未達経路を解放しない。

- 2026-11-29の[設計改訂依頼](docs/development/POST_ALPHA_DESIGN_TASK.md)は仕様・設計・計画・モックのみ。追加製品実装/UI全面改修/実LLM呼出しを開始しない。今回の確定方針は通常内面/開始後MEMORY非公開、開発者専用ビルド分離、ファンタジー調観察UIと小円形封筒。具体提案を採用済みにしない。
- 改善要望の正本はdocs/product/IMPROVEMENT_BACKLOG.md。IMPの発生元/採否/実装/検証を区別し、関連R/AC/ADR/PRとフェーズを更新する。Phase 1〜4完了はPOST_ALPHA_IMPACTの証拠と最新mainで再確認する。
- 改善の登録・採用・実装着手許可を区別する。実装/検証PRでは関連IMPの採否と対応状況を独立更新し、一覧/詳細の現在値・根拠・残作業・変更履歴を一致させる。試験採用の完了を正式採用と扱わない。状態定義・完了条件・履歴保全は[台帳の運用ルール](docs/product/IMPROVEMENT_BACKLOG.md)に従う。
