# Codexへの追加依頼：Mederium UIリファレンスの反映

前回のPhase 4後の仕様改訂依頼に対するUI具体化資料です。ZIPを展開し、README.md、DESIGN_GUIDE.md、SCREEN_FLOW.md、details/、screenshots/を確認してください。index.htmlで画面間リンクと各状態を確認できます。

## 目的
会話で合意・好意的評価を得たUI構成を既存設計書とモックへ正確に反映すること。PNGは見た目の基準、画面別Markdownは表示内容・操作・遷移・制約の基準、HTML/CSSは参考実装です。画像だけを参考に要件を推測しないでください。

## 作業
1. 最新main、AGENTS.md、既存UI仕様・実装・モック・改善台帳を確認。既存変更を破棄しない。
2. 確定要件と提案を区別し、画面ID対応と差分をまとめる。通常版の観察画面に内部状態やデバッグ導線がないこと、封筒型の小さな円形テーマ投入ボタン、管理の統合入口、デフォルト利用による住人追加簡素化を重点確認。
3. SCREEN_LIST、SCREEN_TRANSITIONS、UI_SPECIFICATION、UX_GUIDELINES、関連ADR、要求トレーサビリティ、IMPLEMENTATION_PLAN、IMPROVEMENT_BACKLOG等を更新する。既存の会計、安全境界、セキュリティ、1 WORLD/1 PLACE、明示開始、可搬性を保持。
4. docs/ui/wireframes のモックを更新し、旧版証拠は保持。ブラウザで表示してPNGを取得し、この資料との相違を説明する。画像の単純貼付ではなく実際のHTML/CSSで再現する。
5. まだ採用していない機能は提案として明示。具体的な色・UI構造の変更は理由を記録。サンプル値は製品の初期値にしない。
6. 今回は設計・モック反映。実製品の全面改修・有料/ローカルLLMの無断実行はしない。
7. 専用worktree、細粒度コミット、テスト可能な変更はt_wada TDD（短いRed→Green→Refactoring）、PR、CI・レビュー確認、条件を満たせばマージ、マージ後回帰、worktree削除。重大な未解決事項があれば強制マージしない。

## 完了報告
画面IDごとの変更、確定事項・提案・未決、PNGと新モックの場所、視覚比較、テスト、関連IMP ID、PR/CI/マージ/回帰/worktree削除状況を報告する。既存の台帳がない場合は新設するが、存在する場合は最新内容を確認し既存IDを維持する。
