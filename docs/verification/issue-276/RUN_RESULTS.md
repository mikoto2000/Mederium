# 観察ログのしおり

2026-12-28。#275・#278・#289・#279 に続き、#280 を含む main `0217ba4` を取り込んだ候補 `9e0395e` と、後続のテスト fixture 修正 `a062c59` を検証した。既存の R11・R14・R16・R41・R46、AC39・AC69・AC109・AC120・AC137 との対応は IMP-102、しおり固有の受け入れ条件は #276 AC1〜4 で追跡する。 [#276](https://github.com/mikoto2000/Mederium/issues/276) · [観察画面](../../ui/UI_SPECIFICATION.md#o01-場の観察) · [IMP-102](../../product/IMPROVEMENT_BACKLOG.md#imp-102)

## 操作と保存

- O01 のログ行で「ターンの公開記録」を開き、記録ごとにしおりを追加・解除する。沈黙の範囲行からは実ターンを選ぶ。確定した通常ターンの発話・話題の種・参加・退出・正常沈黙・公開行動・公開情景を対象にする。公開行動の本文は履歴検索と同じ発生時の話者名を含む公開文を使う。旧記録の公開文がない場合は公開行動欄の本文を使う。
- 「しおり」には現在の世界・場の一覧を出す。1ページは50件、順序はイベント連番の降順。SQLite は元イベントと発生時の場の参照を記録し、本文の取得と削除の連動には元イベントを使う。
- 一覧の「本文をコピー」は選んだ本文だけを WebView の Clipboard API に渡す。コピーが拒否されたら、同じ本文を選択済みの読み取り専用欄に出す。追加のライブラリ依存はない。
- 「元のターンへ」は #275 と同じ `observation_context` へ `{worldId, placeId, sequenceKey}` を渡す。連番は十進文字列。前後の記録と対象のフォーカスは O01 の共通閲覧窓が管理する。場切替やダイアログの閉鎖後に届いた応答は破棄する。 [未決事項](../../product/OPEN_ISSUES.md#issue-276-しおりの保存と移動)

## SQLite 移行 0073

#279 が統合された `bf9f078` を取り込み、`SCHEMAS` の末尾に `resources_0073.sql` を登録した。#278 の公開情景 `0071` と #279 の既定モデル `0072` を含め、公開済み SQL は main と同じ。登録前は Native のしおりテストが `Storage` で失敗し、登録後に新規 DB と `0072` 相当の隔離 DB の両方で成功した。`0072` 相当の fixture は `0073` の空テーブルと移行履歴行だけを戻して作成した。Native 起動で移行が再適用され、既定モデルの ID・更新版、公開・非公開イベント全行が保持された。

## 受け入れ条件ごとの結果

| 条件 | 確認したこと | 残る確認 |
| --- | --- | --- |
| AC1 登録・解除・一覧・移動・再起動 | Native の新規・旧 DB で移行、重複登録、ページ継続、再オープンを確認。合成画面で2,000件以上前の公開情景を検索から登録し、しおり一覧から元の情景へ移動してフォーカスと最新への復帰を確認。 | Windows 通常版の再起動。 |
| AC2 帰属と削除 | 隔離 Native で別の場のイベントを拒否し、しおりの登録・解除前後で全イベント行を比較。既存の世界削除入口と元イベントの削除後に、対象だけが削除されることを確認。Playwright で場切替後に旧一覧の遅延応答を破棄。 | 住人移住後のしおりからの移動を通常版で確認。 |
| AC3 コピーの情報境界 | 型・アダプターと合成画面で、明示コピーまで書込みが発生せず、選んだ公開情景の本文だけが渡ることを確認。拒否時は同じ本文全体を選択。SQL と Tauri モック IPC で非公開フィールドの除外、別ウィンドウ・リモート origin・不正な引数の拒否を確認。 | Windows WebView2 の実クリップボードと他 OS。 |
| AC4 関連回帰 | UI テスト75件と Playwright 全103件が成功。共通ナビゲーション、しおりで開いた元記録のコンパクト表示往復、情景、観察仲間、既定モデルとワールドセットを含む。Vite ビルド、製品・文書・書式、公開情景 `0071` の SQLite テストも成功。 | Native 全体回帰、実データ相当の長期性能。 |

Playwright 1.66.1 は自動割当のループバックポート、1 worker、専用プロファイルのヘッドレス Chrome で実行した。データベースとクリップボードは隔離 fixture を使った。実行ログは専用 worktree の `.workflow-state/issue-276-final-playwright.log`。先行した SQLite 3.49.1 の計測では、対象のしおり20,001件から索引で51件を読み、一覧 SQL の中央値は0.872 ms（15回）。

診断版の構成比較は通常版との権限差分で1件失敗した。しおりの3権限を除いた各構成が main `0217ba4` の各構成と一致することを確認した。しおりの3権限は両構成のローカル `main` に限る。

## 独立レビュー

対象 SHA は `a062c59ea9d7786d10dc267c046fea3c8c4a38ff`。#276 AC1〜4 は合成検証の範囲で GO、必須コード修正は0件。独立実行で Native 37件、Tauri モック IPC 5件、Compact 配置計算5件、UI単体75件、別ポートのヘッドレス Playwright 全103件が成功した。しおり20,001件を含む合成 SQLite の先頭ページ取得中央値は1.52 ms。上記の実装時の計測とは別の結果。

実システムクリップボード、実 WebView2、Windows 通常版での再起動、Rust ワークスペース全体は未確認。 [統合候補 PR #297](https://github.com/mikoto2000/Mederium/pull/297)

2026-12-28 12:52 JST、利用者が上記の関連ローカル検証を今回の統合判断に受け入れ、通常マージを承認した。独立レビューは台帳追加後の `20c858395d6c7ad417a3593c6feaa95ad61f24c3` でも、差分が3文書に限られ実装が同一であることを確認して技術 GO とした。GitHub のマージ条件を確認し、main 統合後に回帰を行う。実 WebView2・システムクリップボード・Windows 通常版の再起動・Rust ワークスペース全体の確認は引き続き後続。

## 情報境界の確認

しおりは #275 と同じ確定公開レコードの投影と選択中の場の照合を使い、DTO には公開本文・種別・発話者・場内ターン番号・十進連番・登録状態を入れる。書込みは SQLite の即時トランザクション内で元イベントの帰属・公開範囲を照合する。IPC は通常観察 UI を持つローカル `main` ウィンドウに許可する。コピーは選択操作から WebView 内で実行する。この公開範囲は AC3 の独立レビューで確認され、実 WebView の確認は後続。 [情報境界](../../adr/0013-observer-and-developer-builds.md)

## Native と IPC の再現

関連 Native 50件、通常版 Tauri モック IPC 5件、Compact の配置計算5件が成功。旧ワールドセットの移行再生で、試験用の巻き戻し SQL が `0073` のテーブルを残していたため一度失敗した。巻き戻しを修正後、ワールドセット関連13件と同じ fixture を使う旧定義・旧承認各1件が成功した。ワールドセットの子プロセス専用テスト1件は親テスト経由で実行した。定義 ZIP の出力後に元のしおり参照が同じであることと、取込先のしおりが空であることも確認した。

```powershell
cargo test --locked -p mederium-desktop --test resource_player --test generation2_storage --test generation2_turn --test resource_registration
cargo test --locked -p mederium-desktop --lib observation_scope_tests
cargo test --locked -p mederium-desktop --lib world_deletion_tests
cargo test --locked -p mederium-desktop --lib world_set
cargo test --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib application::tests::
cargo test --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib compact::geometry::tests
```

Native の追加ログは専用 worktree の `.workflow-state/issue-276-final-*.log`。実ウィンドウでの受け入れでは、専用 worktree の開発 DB に合成の公開履歴を用意する。 [開発保存先の分離](../DEVELOPMENT_STORAGE.md)
