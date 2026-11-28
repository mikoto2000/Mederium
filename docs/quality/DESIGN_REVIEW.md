# 基本設計レビュー・作業記録

日付: 2026-11-28。成果物状態: **レビュー用設計案**。AGENTS.md、README.md、docs/README.md、DESIGN_TASKとdocs配下の全Markdown、HTML/CSS/JSワイヤーフレーム、examplesを確認した。画面モックは構成・遷移の根拠とし、例示数値を仕様へ昇格していない。スクリーンショットの再レンダリング/見た目の実機QAは今回行っていない。

## 変更範囲と設計判断

- R01〜R13、AC01〜AC13を対象に設計/検証/フェーズを対応付けた。要求ID・受け入れ条件の本文変更なし。
- 6Crate案を比較し、3Crate + I/O module分離を推奨。actor、差替えports、型付きIPC、Rust正本を定義。
- SQLite論理schema、予約/精算/公開/要約の原子性、Unknown/補充境界、停止/復旧、本人入力投影を定義。
- ZIPの完全復元と定義配布を区別し、app会計非巻戻しと別installation grant=0を提案。
- 全26画面/ダイアログの状態・入力・遷移・error・keyboard条件を記述。
- Phase 0〜6の依存・安全ゲート・TDD・worktree/PR/CI/merge後確認・清掃条件を記述。
- Q01〜Q19の推奨理由/検証条件を追記し、Q20（export/初期化の整合）、Q21（local HTTPの範囲）、Q22（記憶上限到達境界）を追加。全て未承認/検証待ちと明記。

## 文書検証

検証対象はこのworktreeのdocs。Python標準ライブラリでMarkdown相対リンクの存在、コードフェンスの対応、要件R01〜13/AC01〜13の行対応、Q01〜22、wireframeの26 IDとUI仕様の対応、DESIGN_TASKの成果物存在を検査する。`git diff --check` と変更ファイル範囲も確認する。最終結果は下の実行記録へ記す。

セキュリティ文書レビュー: S01〜S09について対策・検証・残余リスクを定義。秘密を一般DTO/ログ/DB/ZIP/プロンプトへ渡さないこと、送信後の不明課金を解放/再送しないこと、取込でgrantを復活させないことを横断照合。脆弱性試験・依存監査を実施したという意味ではない。

## 未検証・未完了

Tauriひな形、アプリ本実装、実行可能schema/migration、アプリunit/integration/E2E、実API、OS store、sleep、署名/公証、依存の採用版/推移license、性能、実際の脅威対策は未実施。通常テストの決定性やAC充足を設計だけから成功と報告しない。公開前の名称/識別子確認も残る。

Git基点 `b50412a`、branch `codex/basic-design`、専用worktree `F:/project/mederium/.worktrees/basic-design`。remote未設定のため、PR作成・レビュー承認・CI・merge・merge後回帰・worktree削除は未完了。成果物保全のためworktreeを保持する。mainの追跡ファイルは変更しない。次工程は基本設計レビューであり、アプリ実装への許可待ち。

## 最終実行記録

- Markdown 43件の相対リンク先存在とコードフェンス対応: PASS。
- R01/AC01〜R13/AC13の13行、Q01〜Q22、wireframe全26 IDのUI詳細行: PASS。
- DESIGN_TASKで指定された15成果物の存在: PASS。
- 変更18件が全てdocs配下のMarkdownのみであること: PASS。
- `git diff --check`: PASS（出力なし）。
- アプリテスト/実API/実機/CI: 未実施。追加したテスト計画を実行結果として数えていない。
