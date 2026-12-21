# 素材の選定と来歴

| 候補 | 用途 |
| --- | --- |
| Phase 2 の case-016 と Phase 3 の synthetic-reading 系列 | 初回パイロット。約束の成立と完了、予定変更、背景との分離を評価できる |
| Phase 2 の実会話・累積要約、Phase 3 の連続整理 | 後続候補。実会話を含む場合は SOUL と別に送信範囲を承認する |
| 過去に非推論で完了した Phase 2、Phase 3c の holdout | 記憶整理コストの参考。パイロットの入力長や処理回数とは異なる |

固定した [経験系列](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/fixtures/reading-series.jsonl) は1ターン1件の160件。元の合成系列の主要な更新6件をターン3、15、40、58、92、113に配置し、延期後の新時刻を135に追加した。他の文章は合成の準備記録で、100ターンを超える同一系列を両方式に再生するために使用する。[背景](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/fixtures/background.json) は合成で、経験との区別を採点に使う。初期の長期記憶・未整理経験はどちらも空。[ハッシュと観察地点](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/material-manifest.json) を固定した。

## 実SOULの候補

過去の Phase 2 素材と現存する開発用DBの読み取り専用スナップショットを SHA-256 で比較した。読み取ったDBの版で3人すべて過去のコピーと一致した。通常使用中の環境がこのスナップショットと同一かは、送信承認時に対象を特定して照合する。本文、フルハッシュ、DBの場所は公開PRに含めず、版とハッシュの記録は Git 管理外に置く。

| 住人 | 開発用DBで見つかったリビジョン | 同じ本文の Phase 2 コピー |
| --- | ---: | --- |
| リゼ・ヘルエスタ | 7 | case-011 |
| アンジュ・カトリーナ | 4 | case-010 |
| 戌亥とこ | 4 | case-007 |

この3人の評価案は [承認A](APPROVAL.md) に記載した。最初の合成パイロットの開始条件に実SOULの評価は含まれない。
