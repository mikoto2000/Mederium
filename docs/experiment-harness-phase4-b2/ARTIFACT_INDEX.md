# Phase 4-B2 案Bの成果保全台帳

2026-12-22 JST。公開参照は作業開始時に GitHub の ref・PR情報と照合済み。公開 main は `cac7fd3e2bb0b4c692e12e3677066f0812f7944a`。

| 成果物と目的 | PR・固定参照・取得 | 検証済み範囲／再開時の注意 |
| --- | --- | --- |
| B2-1 調査、境界設計、試作計画 | [PR #174](https://github.com/mikoto2000/Mederium/pull/174) · `codex/experiment-harness-phase4-b2` · [55b47aed6eeb268f7db58a3c0155c80dd3bdb969](https://github.com/mikoto2000/Mederium/tree/55b47aed6eeb268f7db58a3c0155c80dd3bdb969/docs/experiment-harness-phase4-b2)。GitHub取得可。 | B2-1 と中止判断。正規評価済み参加の characterization は `1f78b839`。B2正式条件は未達。 |
| P1〜P3 試作コード、NOTES、受入資料 | [PR #205](https://github.com/mikoto2000/Mederium/pull/205) · `codex/experiment-harness-phase4-b2-prototype-min` · [f1c38de36d270a5e67ad7951e965380a891a91e9](https://github.com/mikoto2000/Mederium/tree/f1c38de36d270a5e67ad7951e965380a891a91e9/docs/experiment-harness-phase4-b2)。GitHub取得可。 | #174 を基点とする試作。P1〜P3 の合成・隔離条件。試作の通常対照は手製の Scene。Native 直接対照は #214 を使う。 |
| Native 直接比較、再現手順 | [PR #214](https://github.com/mikoto2000/Mederium/pull/214) · `codex/experiment-harness-phase4-b2-native-comparison` · [99e8b2d5c8547ba542eda017ff5aa72fda52a879](https://github.com/mikoto2000/Mederium/blob/99e8b2d5c8547ba542eda017ff5aa72fda52a879/docs/experiment-harness-phase4-b2/NATIVE_COMPARISON.md)。GitHub取得可。 | V-05 は PARTIAL。V-01〜04・V-06〜10 は限定条件で PASS。Red `4f9e34a`、Green `713d1f3`、Refactor `e08361b`。保証4・5や実運用を保証しない。 |
| Native 直接比較の親と製品基点 | [比較親 82d42076375ddd1024a318bb55a90ed3f94d9f51](https://github.com/mikoto2000/Mederium/commit/82d42076375ddd1024a318bb55a90ed3f94d9f51) · [main cac7fd3e2bb0b4c692e12e3677066f0812f7944a](https://github.com/mikoto2000/Mederium/commit/cac7fd3e2bb0b4c692e12e3677066f0812f7944a)。GitHub取得可。 | 親の tree は `7d01982ff223cd17bcccedb0a9b2cb92a612a405`。第1親が #205、第2親が上記 main。比較変更だけを追う際は比較親から #214 HEAD までを参照。 |

#174 は GitHub の timeline に 2026-12-20 08:03:48 JST のクローズイベントがあり、マージ記録や理由の記載は確認できない。HEAD・対応ブランチを取得できる。#205 と #214 はオープンのドラフト、未マージ。既存の ref とコミットから再取得できるため、追加の保全タグや保全ブランチは不要。正式凍結記録用の文書ブランチは公開 main を基点とする。

## アクセス制限付きローカル保全

保管ルートは `%LOCALAPPDATA%/Mederium-review-archive/phase4-b2-option-b-freeze/`。一時 worktree、ビルド出力、製品のデータディレクトリとは独立した場所。Windows ACL を保管ユーザー、SYSTEM、Administrators に限定し、元ファイルを変更せず37ファイルをコピーした。ファイルごとにサイズと SHA-256 の一致を確認した。固定版の独立報告原本と生ログは、環境固有情報を含む可能性があるためローカル保全。GitHub には所在と要約・digest を置く。

| ローカル保全先（ルートからの相対パス） | 対応と取得範囲 |
| --- | --- |
| `prototype-review/PHASE4B2_PROTOTYPE_INDEPENDENT_REVIEW.md` と `prototype-review/review-evidence/` | #205 の独立レビュー原本とログ、IR-06。元は最小試作の独立レビュー worktree。P1〜P3、関連回帰、次の比較の前提。ローカル取得のみ。 |
| `native-review/PHASE4B2_NATIVE_COMPARISON_INDEPENDENT_REVIEW.md` と `native-review/review-evidence/` | #214 の独立レビュー原本、比較3件・関連回帰ログ、独立 IR-06、Native 600、補足 Python 未到達のログ、終了コード。元は Native 比較の独立レビュー worktree。ローカル取得のみ。 |
| `native-comparison/` | #214 の実装時 Red／Green／最終、関連回帰、Native 600、元の IR-06 と整形の証跡。独立再実行とは別。元は比較実装 worktree。ローカル取得のみ。 |
| `manifest.json` | 全37ファイルの保存相対パス、サイズ、SHA-256。manifest の SHA-256 は `86370a5db7bbb932cdec389e8063360bbadb628b6fc5c6a77082a473a48bdd46`。 |

原本の SHA-256 は、最小試作独立レビューが `aa4fe2d6aaba9078d7a9af8a81a6f4ba1ab564bc4a8a632f80ef0933255875b8`、Native 直接比較独立レビューが `bc21febaa6f0d7bb160a1326fdf46694377c96367cc9d423ed6acfed7ff4400c`。再開時は固定 SHA のソースを取得し、保全 manifest と原本を照合する。

現存した上記報告原本と指定証跡に未保全はない。独立試験の一時 DB、実行バイナリ、外部の固定研究アーカイブは保全対象外。既存手順とログから再実行する。ローカル退避は単一端末内。端末障害に備えた二次バックアップ、他の閲覧者への提供、暗号化の状態は確認・変更していない。必要となった時点で保存責任者と許可範囲を確認する。[凍結時の保証と再開条件](FREEZE_DECISION.md)
