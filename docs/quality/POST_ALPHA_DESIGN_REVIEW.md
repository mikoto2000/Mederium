# 2026-11-29 設計改訂レビュー・実行記録

対象: main `253739c`からの専用branch `codex/post-phase4-design`。P3参照`329e365`/PR #7は別作業として保全。依頼原文はPOST_ALPHA_DESIGN_TASK。製品Rust/React/SQL/lockfileは変更せず、実LLM/local LLM/有料API呼出し0。

## 判断

確定: 通常内面/開始後MEMORY非公開、本人自己開示可、専用DEVビルド/debug/ターン出力、改善台帳、ファンタジー調と小円形封筒。ADR0013 Acceptedはその方針だけ。

提案: LLM動的一式継承、予算作成時copy、profileを観測metadataの器として再利用、resolver、JSONL/DEV feature/別保存先、seed/STATE、倍率、tokens/管理入口。ADR0014 Proposed。未決はQ42〜49、Phase前提Q41、CI Q50、公開商標Q51。

IMP-001〜026を登録、分類/優先度/採否/フェーズ/要求/AC/背景/問題/案/理由/状況/ADR/Issue・PRを記録。採用済み方針と製品実装・検証を混同しない。

## 横断レビュー

| 論点 | 対応 / 残リスク |
|---|---|
| Phase完了の誤認 | main=P2、P3 draft/P4未開始。設計先行と実装前提をPOST_ALPHA_IMPACT/計画/READMEに明記 |
| 通常O03/O04/記憶閲覧 | 情報境界/画面一覧/遷移/UI/AC/計画/IPC設計を更新。旧記録は履歴、通常復旧はM07/D10の本文なしmetadata |
| 階層上書き | WORLD/PLACE継承なしを維持、app/個別一式の候補のみ。予算は別template |
| 接続能力と安全予約 | usage/cost観測とM/T事前上界・精算を別条件。Paid上限不明/Unknownは回数計数できても送信不可 |
| 会計/復旧 | 専用test口座+4金銭scope、Unknown/旧hold/同ID再送禁止/新ID承認を維持 |
| migration/ZIP | 既存個別設定保持、旧grant復活なし、default不足/接続ID不一致でPaused、lock/revision/版移行は候補 |
| 診断非干渉 | compile除外/読み取り専用/追加乱数LLM0、gap/容量/未確定とcommit分離。製品build試験は未実装 |
| 素材/依存/機密 | OS font/CSS/文字モチーフのみ、新依存/第三者コード流用なし。外部画像/font通信なし。APIキー入力欄をモックに設けない |
| 競合調査/商標 | ユーザー提供の静的調査知見として扱い、再プレイ/性能/商標原本の確認を主張しない |

## TDDと検証

Red: 新しい文書契約でdeveloper.html未作成を検知。操作テストは旧HTMLに通常navがなくtimeoutで期待通り失敗。ブラウザ実行環境の初回missing executableは環境準備失敗でありRedに数えない。Greenとrefactoring、回帰/画面実測は下記へ結果追記する。

将来AC39〜44/C39〜46は製品未実装。文書/モックの成功をそれらの製品合格として報告しない。通常/DEVの実bundle/IPC/3OS、実API品質、100/1000turn、真のOS200%/screen reader/high contrastは未検証。

## 実行結果（2026-11-29）

| 検証 | 結果 / 範囲 |
|---|---|
| cargo test --workspace --locked --offline | 64 PASS / 3 ignored。既存P2製品回帰、実API/実キーなし |
| npm test | 7 PASS。既存service/platform/SSR、追加機能の実装合格ではない |
| npm run build / npm run format:check | PASS、既存製品UIの型/build/整形 |
| python scripts/check_docs.py | PASS、旧R/ACとR14〜20/AC39〜44/C39〜46、Q01〜52、通常25/DEV2、旧PNG26、リンク/表/境界 |
| python scripts/check_product.py | PASS、3crate・service/platform・IPC/CSP境界 |
| python -m unittest discover -s verification/phase-0/logic -v | 18 PASS。隔離の決定論モデル、実probeなし |
| python -m unittest discover -s verification/phase-0/supplemental -v | 3 PASS。LAN安全モデル、実LLM送信なし |
| node scripts/test_wireframes.cjs --screenshots | PASS、Chromium headless。27PNG、全主要導線、sample/file/default/custom、画像参照に合わせたinline D01、Escape/focus復帰/Tab離脱、予算方式6例、DEV filter、390/640CSSpx、外部HTTP0 |
| 配色/視覚 | 本文/補助文字を4背景に対して4.5:1以上と検証。元補助色のlavender上4.19:1でRed→補助色調整→PASS。O01/D01/M00/M04/M06/M08/DEV/狭幅のPNGを目視確認 |
| git diff --check / 製品差分検査 | PASS、crates/ui/Cargo/JS manifests・lockfileの製品差分0 |

検証用に既存bundled Playwright1.62.1（package manifest Apache-2.0）と既存Chromiumを使用。package/lockへ新規依存を追加せず配布しない。素材はCSS/文字/自作線画、依頼者提供の11参考PNGは設計根拠として原状保全、製品asset同梱にしない。

追加Red/Green: 390pxでナビのgrid最小幅がoverflow→minmax(0,1fr)/参考画像に合わせたsidebar除去→PASS。native modal時の末尾Tab→明示focus制御→PASS、後続画像により非モーダル案へ変更後はTabで再生操作に移動できる期待を先に置き再検証。v3 radio切替の非表示不具合→全radioへchange listener→PASS。未設定画像でも表示成立。

## 後続指示・レビュー

「内部は豊かに。技術設定は簡単に。観察画面は推しの会話だけ。」をPRODUCT_PRINCIPLESの冒頭に反映。参照画像の版は新住人v3/アプリ設定v2優先、意味上の採否/実API許可は画像から推測しない。D01は展開型の非モーダル案、会話内面非公開と課金/Unknown条件は維持。参加初期値はQ52。

本レビューは自己レビュー。別の人によるPRレビュー/通常とDEVの製品実build非混入/OS実機/実API品質は未検証。GitHubではDocumentation/Product Foundationがともにdisabled_manually、main保護ルール取得はプラン制限HTTP403。別PR #7のローカルCI許可を本PRへ転用せず、強制merge/Actions有効化/支払設定変更なし。現SHAのCI/レビュー確認不足のためマージ・マージ後回帰・worktree削除は未完了とする。

PR [#8](https://github.com/mikoto2000/Mederium/pull/8)を作成。head4cfee00のGitHub照会でworkflow runs/status/reviewsは各0、open/未マージ、mergeable=true。未達を成功とせず、merge/merge後/清掃は保留。詳細な13項目の[納品報告](POST_ALPHA_DELIVERY.md)を参照。

## 後続依頼によるCI代替とマージ判断（2026-11-29）

上記のCI不足による保留は初回報告時点の履歴。後続依頼で、GitHub Actionsを停止したまま、ローカル検証とレビューを代替として問題がなければPR #8の通常マージ・マージ後確認・専用worktree削除まで行うことが明示承認された。Actions/保護ルール/支払設定を変更せず、管理者強制マージを使用しない。

最新main 253739cとPR head dc5ff93を照合し、競合なし、未解決review thread/変更要求なし、製品Rust/React/SQL/manifest/lockfile差分なしを再確認。自己レビューでは採用方針/Proposedの区別、通常/DEV情報境界、接続testの有限予約・Unknown・新ID復旧、旧予算/記憶を保つ移行、モックの無通信/安全なtext表示、要件/AC/試験の対応を確認し、マージを妨げる指摘なし。独立した第三者レビューを受けたとの主張はしない。

最終コミットのローカル回帰で文書/製品境界/整形/build、Rust/UI、隔離決定論、Chromiumモック操作を再確認してから、head SHAを条件に通常マージする。マージ後はmainで再検証し、専用worktreeと作業ブランチだけを削除する。マージコミット/確認/清掃の最終結果はPRの状態と作業記録・完了報告で示す。実API/実LLM/実キー利用は0を維持する。

後続依頼のマージ前検証結果: Rust64 PASS/3 ignored、UI7 PASS、frontend build/format、文書99件/製品境界、隔離決定論18+3、Chromium操作/contrast/狭幅/外部通信0、mock source整形、git diff --checkがすべて成功。製品コード/lock差分0、自己レビューのblocking指摘0。GitHub Actionsは停止のままでCI成功とは報告しない。
