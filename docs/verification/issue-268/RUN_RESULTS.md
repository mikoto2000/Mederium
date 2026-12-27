# #268 自動評価の定義本文と保存境界の実装・ローカル検証

2026-12-27 JST、Windows x64。関連 [#268](https://github.com/mikoto2000/Mederium/issues/268)・[#243](https://github.com/mikoto2000/Mederium/issues/243)・[R42](../../product/REQUIREMENTS.md#r42-設定本文の保存とモデル容量imp-059)・[AC123](../../quality/ACCEPTANCE_CRITERIA.md#ac123-長い定義と容量超過r42--imp-059)・[IMP-059](../../product/IMPROVEMENT_BACKLOG.md#imp-059)。

- 基点は GitHub の main と照合した `e09ec5ba885cee7c14ed48082eb03c5aedcbd1b7`。専用ブランチ `codex/issue-268-definition-limits`、専用 worktree `C:/Users/mikoto/.codex/worktrees/issue-268-definition-limits/mederium`。
- [設計原本の写し](../../experiment-evaluation/DEFINITION_SIZE_DESIGN.md)は設計 commit `36870629a1864a17b9f7ec5fff564e2db43136e2` の worktree 上の原本とバイト一致。SHA-256 は `d10a399abac69850eab9343a3048315f60a6cc18d5a16a30a7cb5d138527226e`。
- 実装先端は `5a5cd2e7947e3caccb014baf40de429da58f05d6`。独立 reader は `7cbb3ab9264d0d2b924744bd685706f1c423a6c1`、Native と検証 fixture は `c49e66299f5c358616b5f16a5db9becba2e23121`。レビュー対象の実差分は `git diff e09ec5ba885cee7c14ed48082eb03c5aedcbd1b7...HEAD`。

独立レビューの必須指摘と後続の修正結果は[再確認記録](REREVIEW_FIXES.md)を参照。

## 受入条件別の証拠

| #268 | ローカルで確認したこと |
| --- | --- |
| 上限・単位・根拠 | 単一・比較の本文 1,048,576 UTF-8 バイト、計画 8,388,608 バイト。比較は A/B の WORLD・PLACE と SOUL 3人分を集計し、JSON エスケープ後のサイズで判定。R42 の保存では 1,048,577 バイトの SOUL が SQLite へ入り、製品 API から原文で再読込できた。通常のモデル容量回帰では `ModelContextExceeded` で両方の初期評価の実行作成を拒否した。 |
| 37,142 バイトの原文 | 通常の Tauri Mock Runtime のコマンド登録を通し、単一と比較 A/B のプレビュー・承認・開始・完了を Native Fake で実行。状態に保存した本文と Fake が受け取った SOUL、隔離 DB の SOUL、公開計画の本文が一致。Chrome の通常 UI と Fake IPC で転記と貼付の双方から同じバイト列がプレビューと開始に届いた。単一と比較の再開後の独立 CLI でも原文一致。混合文字の合成 SOUL の SHA-256 は `c3d00aee9d420b4042f54845127859fb89088a76473ced712ebbec263e6f1ed5`。 |
| 境界・不正・再開 | Rust と Python で共通 fixture の上限−1・上限・上限＋1 を検査。最大7本文と4スロットを使い、エスケープで 8 MiB ちょうどになる計画と1バイト超過を検査。Mock IPC で 8 MiB のプレビュー応答を受け、開始処理が再検証して未承認を拒否。物理サイズは末尾 LF 込み。比較子の既存枠、旧単一 v1/v2、旧比較親 v1 と子 v3 の検証を通した。基点コードで作った v1・v4 の合成比較も更新後の CLI が読め、元の親ファイルの SHA-256 が一致した。孤立サロゲート、不正 UTF-8、1バイト改変を拒否。128 KiB 超の単一・比較の開始記録と結果を発行し、A 中断→A 完了→B 中断→B 完了を検証。初回公開物と確定済みイベントのバイト列を保持し、体験 CLI も 128 KiB 超の比較親を読めた。既存の子公開・親参照の補完は新規送信ゼロ。 |
| 独立レビュー・通常 CI・main 統合 | ローカル実装と検証を提出。独立レビュー、GitHub 通常 CI、マージ、main での回帰確認、worktree の削除を保留。#243 の実比較は別工程。 |

設計時と別に Red を確認した。変更前の独立比較 CLI は 37,142／180,002／1,048,575／1,048,576 バイトを終了コード3で拒否し、Rust の通常プレビューも 37,142 バイトを `InvalidInput` で拒否した。修正後は同じ合成ケースを受理した。UTF-8、補助文字、結合文字、CRLF・CR、末尾空白を使い、元の UTF-8 バイト列を比較した。試行の DB には専用の新規 SQLite を使った。

## 上限規模の読取測定

最大 8 MiB の計画を持つ合成比較に64世代、別の合成比較に2世代の結果と意図を作成。親フォルダーの物理サイズはそれぞれ 545,357,014 バイトと 25,169,340 バイトだった。Python 3.12.10 の独立 reader は2世代を 0.184 秒、64世代を 3.928 秒で読んだ。同一プロセスで逐次実行したピークワーキングセットはそれぞれ 73,949,184 バイトと 80,412,672 バイト。Native の履歴一覧は両比較を 32.547 秒で確認し、25 ms 間隔のプロセス監視で観測したピークワーキングセットは 72,593,408 バイト。Rust の debug テストビルド、ローカルストレージでの1回の観測。起動中の全アプリのメモリや他の実行環境の待ち時間は別途確認が必要。

再現には未作成の合成専用ディレクトリを指定する。

```powershell
$env:PYTHONPATH = (Get-Location).Path
$env:RUST_MIN_STACK = '33554432'
$env:MEDERIUM_ISSUE_268_SYNTHETIC_ROOT = Join-Path (Get-Location) '.workflow-state/issue268-profile'
python -B verification/issue-268/profile_artifacts.py create $env:MEDERIUM_ISSUE_268_SYNTHETIC_ROOT
python -B verification/issue-268/profile_artifacts.py scan $env:MEDERIUM_ISSUE_268_SYNTHETIC_ROOT
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib comparison_large_history_profile -- --ignored --nocapture
```

## ローカル検証と安全性確認

- Rust 1.99.1 の通常ワークスペース回帰は `cargo +1.99.1 test --workspace --offline --locked -- --test-threads=1` で成功。並列実行で既存の4秒期限テストが一度タイミング条件に達した。単独実行と直列の回帰では成功した。
- 通常版 Tauri Mock Runtime のコマンド登録8件に成功。単一・比較の本番コマンド登録、合成 DB、Fake、明示承認、8 MiB の応答と開始時再検証を確認した。
- Python 独立 reader・体験 CLI 36件、Native 管理下 worker 15件、管理下評価の Python／Native 入力・観察契約8件に成功した。
- UI 単体69件、Chrome の Fresh・履歴・再開5件、UI 整形・本番ビルド、Windows Tauri ビルド、製品境界・ドキュメントと改善台帳のローカル検査に成功した。
- 自己レビューの観点はサイズ超過を試行作成前に拒否、ファイルを固定して有界読取、公開前に末尾 LF を含むサイズを検査、原本と公開済み世代を維持、サイズエラーは種別と数値のみ、従来の経路承認・予算・Unknown・口座別精算・停止と子のハンドオフを既存回帰で確認。依存追加・ライセンス変更・DB 移行は発生していない。
- 未確認は実 WebView2 での最大 IPC 往復、Windows 以外、実際の利用データや外部モデルでの評価。固定した Tauri 2.12.7 の IPC ではコマンドに制御が渡る時点で JSON デコード済み。アプリの上限検査はその後に行う。実データ・実 LLM・外部送信・#243 の実試行は今回の検証対象外。

[利用方法と互換性](../../experiment-evaluation/LOCAL_EVALUATION.md)
