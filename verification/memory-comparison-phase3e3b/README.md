# Phase 3e-3b 記憶整理方式の比較準備

## 2026-12-19 の文書統合

利用者判断により、Phase 3e-3b の研究文書を main に取り込む。実験コード・再現用素材は [研究ツリーの固定コミット](https://github.com/mikoto2000/Mederium/tree/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b) に保存し、再現手順はそのコミットで使用する。この文書統合で Phase 3e-3b の終了判定、E11-C1 の正式な主観評定、E11-C2、E9、H1 の正式採用は保留を維持する。H1 の製品への暫定導入は [PR #149](https://github.com/mikoto2000/Mederium/pull/149) を参照。

[計画](PLAN.md) · [素材](MATERIALS.md) · [Baseline](BASELINE.md) · [Candidate](CANDIDATE.md) · [採点](SCORING.md) · [承認案](APPROVAL.md) · [報告](REPORT.md)

実LLMへの送信を伴わないオフライン準備。公開対象は合成素材、固定条件、採点コード、再現手順のみ。実SOULや実会話、成果物の生本文、接続資格情報は Git 管理外に置く。

## 再現

1. Candidate のこの検証ブランチと、別 worktree の detached Baseline を使う。各基点を [material-manifest.json](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/material-manifest.json) で確認する。
2. Candidate で `python -B -m unittest discover -s verification/memory-comparison-phase3e3b` と `python -B verification/memory-comparison-phase3e3b/score.py` を実行する。
3. Git 管理外に新規絶対パスを作り、空の `.phase3e3b-isolated` を置く。各 checkout で、差分のない `crates/mederium-desktop/src/resource_binding.rs` に一時的に `#[cfg(test)]`、`#[path = "<Candidate のこのフォルダーの絶対パス>/native_fixture.rs"]`、`mod phase3e3b_offline;` の3行を追加する。Windows でも Rust のパス区切りには `/` を使う。
4. `MEDERIUM_3E3B_MATERIAL` を Candidate のこのフォルダーの絶対パスに、`MEDERIUM_3E3B_ARTIFACTS` を手順3のパスに、`MEDERIUM_3E3B_SIDE` を `baseline` または `candidate` に設定する。checkout ごとに独立した `CARGO_TARGET_DIR` を設定する。
5. 各 checkout で `cargo test --offline --locked -p mederium-desktop --lib phase3e3b_both_checkouts -- --nocapture` と `cargo test --offline --locked -p mederium-desktop --lib summaries_respect_all_reported_and_unreported_reasoning_cases` を実行する。試験は専用の新規DBを開く。成果物パスを再利用すると試験を中止する。
6. 一時追加した3行を取り除き、製品ソースの差分がないことを確認する。

## 2026-12-12 実行結果

[承認済み実SOUL評価と合成パイロットの結果](PILOT_RESULTS.md)。本比較への進行は別途承認。

[180ターン延長の結果と未送信ジョブの扱い](EXTENSION_180_RESULTS.md)。

[旧180の明示復旧と180ターン比較の確定結果](RECOVERY_180_RESULTS.md)。

[300ターン連続比較](COMPARISON_300_RESULTS.md) · [長期容量逼迫試験のオフライン準備](PRESSURE_PREP.md)

- [容量逼迫試験・第1段階の168ターン比較結果](PRESSURE_STAGE1_RESULTS.md)
- [容量逼迫試験・第2段階の260ターン停止と比較状況](PRESSURE_STAGE2_RESULTS.md)
- [容量逼迫試験・第2段階のCandidate単独288ターン結果](PRESSURE_STAGE2_CANDIDATE_RESULTS.md)
- [記憶整理プロンプトの限定改善比較](SUMMARY_PROMPT_AB_RESULTS.md)
- [記憶整理プロンプトv3候補の第1ラウンドと停止判定](SUMMARY_PROMPT_V3_RESULTS.md)
- [記憶整理プロンプトの採否確定](SUMMARY_PROMPT_DECISION.md)
- [容量逼迫試験・第3段階の372ターン結果](PRESSURE_STAGE3_RESULTS.md)
- [容量逼迫試験・第3段階の短期継続と374ターン停止](PRESSURE_STAGE3_CONTINUATION_RESULTS.md)
- [374ターンでの記憶整理の出力上限に関する設計調査](OUTPUT_LIMIT_DESIGN.md)
- [R1 出力指定8,000の独立再計画結果](R1_OUTPUT_8000_RESULTS.md)
- [出力指定8,000での通常整理と有限追加生成の結果](CAPACITY_RETRY_8000_RESULTS.md)
- [非LLM型記憶整理のローカル比較と導入案](EXTRACTIVE_RESULTS.md)
- [関連経験のグルーピング・ローカルEmbedding比較（E5・E6）](RELATED_EMBEDDING_RESULTS.md)
- [E7-A・E7-B キャッシュ保持戦略の比較](CACHE_RETENTION_RESULTS.md)
- [E3のモデル比較と開始条件](MODEL_COMPARISON_RESULTS.md)
- [探索的比較の総括](EXPLORATORY_COMPARISON_SYNTHESIS.md)
