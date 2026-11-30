# 連続する正常沈黙の表示集約

2026-12-01 / IMP-047 / R11/R16 / AC69。

## TDDと実装

UIテストを先に追加し、連続沈黙3件が3行のままで一行にならないassert（3 !== 1）、公開イベントの前後も4行のままというassert（4 !== 2）の失敗を確認。`observationTimeline`で、隣接するSilenceRecordedかつターン番号が終了＋1の場合だけコピーした表示行を延長するよう実装。元配列/イベントを変更しない。SimulationPanelはその結果を描画し、先頭sequenceをkey、終了ターンを範囲として更新する。

UI回帰76件成功（新規4件）。連続/単発、途中に発話/公開テーマ/入退席/行動変更/未知の公開イベント、ターン欠落、通信エラーと予算待ち、同じ文言の発話、受領通知の独立表示/escape、同一履歴の再取得と入力の不変を確認。

実React/Chrome回帰には、継続時の同じDOM行、範囲更新、下端追従、過去閲覧位置、表示された行動変更の順序、再取得と再マウントの同じHTMLを追加。狭い800x600で同じ行の更新時の下端追従の失敗を先に確認し、描画前に下端を合わせるuseLayoutEffectへ変更。再検査で1182x832/800x600/390指定（Windows最小実効500px）と住人12名のstressを含む5ケースすべて成功。

証跡は作業領域 `.workflow-state/silence-display-red.log` と `silence-display-layout*.log`。本番履歴・実LLMを使わない。

## レビューと境界

UI表示のみ。Rust/SQLite/イベント生成/公開履歴正本/個別記憶/LLM入力/経験ターン/DEV trace/予算を変更しない。表示集約の状態を保存しない。正常沈黙をkindで区別し、本文一致で発話やエラーをまとめない。ターン欠落を正常沈黙の期間へ入れない。受領通知と公開テーマの既存の違いを保持し、nativeで非表示のActivityChangedを新たに履歴へ出さない。取得窓外の範囲は推測しない。

自己レビュー。依存追加/ライセンス変更/ネットワーク・LLM呼出し/秘密情報の取り扱いの追加なし。Reactの既存escapeを使用し、入力イベントをcopyして表示行だけ更新する。

## 全CIと統合

コードd8db2a59b0a23329448803f63117ffb7f28e33fcで全ローカルCI42項目成功。作業領域 `.workflow-state/silence-display-ci-verified/summary.json` は同SHA/passed=true/42件を記録。workspace、UI76件、実画面5ケース、予算/モデル/記憶画面、通常/DEV Debug/Releaseビルドとregistry、Clippy、localhost TLS/native、安全境界、文書/台帳、既存隔離回帰を含む。GitHub Actions停止中の承認済みローカルCI代替を使用し、独立レビューではなく自己レビューである。

## 未検証事項

人間によるWindows操作、利用者の実履歴、macOS/Linuxは未検証。実LLM試験を実施せず、追加許可を転用しない。

先行全CI 08e1227はRust/UI76件・書式まで通過後、observation-scroll-layoutの最後のstressケースが従来の仮想時間5秒以内に結果を返さず停止。機能assertの失敗とは区別し、成功扱いしない。追加の継続更新/再取得/再生成を含む有限の試験時間を10秒へ拡張し、browserのwall-clock上限45秒と例外時の失敗は維持して再検証する。自動再試行は追加しない。

## 統合の追跡

[PR #31](https://github.com/mikoto2000/Mederium/pull/31)。全CI後は検証記録/台帳のみ更新し、製品・テスト・script・lockがCI対象SHAと同一であることと、最終HEADの文書/台帳/whitespaceを確認する。最新base/head・競合・review/thread・チェックを確認してexpected head付き通常merge。mainへfast-forward後のUI76件・実画面5ケース・文書/台帳の回帰と専用worktree清掃はPRへ追記する。
