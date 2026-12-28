# 観察ログのしおり

2026-12-28、起点 `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52` に `cd1328d729eb2d8143b00485e0e09540ec1e7284` を取り込んだ #276 の実装候補。O01 の閲覧を拡張し、R11・R14〜16・R46、AC69・AC109、IMP-065 と関連する。新規要件・台帳番号、独立レビュー、main への統合は後続。 [#276](https://github.com/mikoto2000/Mederium/issues/276) · [観察画面](../../ui/UI_SPECIFICATION.md#o01-場の観察) · [IMP-065](../../product/IMPROVEMENT_BACKLOG.md#imp-065)

## 操作と保存

- O01 のログ行で「ターンの公開記録」を開き、記録ごとにしおりを追加・解除する。沈黙の範囲行からは実ターンを選ぶ。確定した通常ターンの発話・話題の種・参加・退出・正常沈黙・公開行動・公開情景を対象にする。公開行動の本文は履歴検索と同じ発生時の話者名を含む公開文を使う。旧記録の公開文がない場合は公開行動欄の本文を使う。
- 「しおり」には現在の世界・場の一覧を出す。1ページは50件、順序はイベント連番の降順。SQLite は元イベントと発生時の場の参照を記録し、本文の取得と削除の連動には元イベントを使う。
- 一覧の「本文をコピー」は選んだ本文だけを WebView の Clipboard API に渡す。コピーが拒否されたら、同じ本文を選択済みの読み取り専用欄に出す。追加のライブラリ依存はない。
- 「元のターンへ」は #275 と同じ `observation_context` へ `{worldId, placeId, sequenceKey}` を渡す。連番は十進文字列。前後の記録と対象のフォーカスは O01 の共通閲覧窓が管理する。場切替やダイアログの閉鎖後に届いた応答は破棄する。 [未決事項](../../product/OPEN_ISSUES.md#issue-276-しおりの保存と移動)

## 移行の登録待ち

main の `0071` は #278 の公開情景用で、公開済みファイルを維持した。#279 が準備中の `0072` を確保するため、しおりの候補 SQL を `resources_0073.sql` に置いた。移行は `SCHEMAS` の配列位置で番号が決まるため、今回の候補では登録を保留している。この状態の Native 起動経路ではしおりのテーブルは作られない。#279 統合後に最新 main の連番を確認し、候補 SQL を次の番号で登録する。登録後は直前版の隔離 DB と空の DB の両方で起動・再オープン・データ保全を再確認する。

## 受け入れ条件ごとの結果

| 条件 | 確認したこと | 残る確認 |
| --- | --- | --- |
| AC1 登録・解除・一覧・移動・再起動 | 隔離 SQLite で既存 0071 に候補 SQL を適用し、旧イベントの全レコード保全、重複登録、ページ継続、再オープンを確認。合成画面で2,000件以上前の公開情景を検索から登録し、しおり一覧から元の情景へ移動してフォーカスと最新への復帰を確認。 | #279 統合後の連続移行、Native の統合テストと通常版の再起動。 |
| AC2 帰属と削除 | 二世界・各二場の合成 DB で別の場のイベントを拒否し、同じ表示ターン番号から場別に記録を取得。元イベントの削除と既存の世界削除 SQL を確認し、別世界のしおりが残った。 | Native の世界削除入口。場切替時に遅延応答が届く UI ケース、住人移住後の元記録の確認。 |
| AC3 コピーの情報境界 | 型・アダプターと合成画面で、明示コピーまで書込みが発生せず、選んだ公開情景の本文だけが渡ることを確認。拒否時は同じ本文全体を選択。SQL で追加の payload フィールド、非公開イベント、未確定ターン、異常沈黙を除外。 | 実 IPC の許可範囲、Windows WebView2 の実クリップボード、他 OS。 |
| AC4 関連回帰 | UI テスト69件、Vite ビルド、Rust と UI の書式検査。専用プロファイル・自動割当ポートのヘッドレス Chrome でしおり・検索を各2幅、場切替と通常観察を各1ケース確認。対象のしおり20,001件に対し索引で51件を読み、一覧の SQL 中央値は0.872 ms（15回）。公開情景 `0071` の既存 SQLite テストも成功。 | 固定ポートの Playwright、観察仲間とワールドセット取込の製品回帰、履歴・記憶・会計の前後比較、Native を含む性能。 |

`check_product.py` と `check_docs.py` は成功。診断版構成検査は main にもある通常版との差分で1件失敗。今回の3権限は両構成に追加されている。

## 情報境界の確認

しおりは #275 と同じ確定公開レコードの投影と選択中の場の照合を使い、DTO には公開本文・種別・発話者・場内ターン番号・十進連番・登録状態を入れる。書込みは SQLite の即時トランザクション内で元イベントの帰属・公開範囲を照合する。IPC は通常観察 UI を持つローカル `main` ウィンドウに許可する。コピーは選択操作から WebView 内で実行する。独立セキュリティレビューと実 IPC および実 WebView の検証は後続。 [情報境界](../../adr/0013-observer-and-developer-builds.md)

## 次の検証

```powershell
cargo test --locked -p mederium-desktop --test resource_player
cargo test --locked -p mederium-desktop --lib observation_scope_tests
cargo test --locked -p mederium-desktop --lib world_deletion_tests
cargo test --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib actual_registry
npm run test:resources-e2e -- observation-bookmarks observation-paging observation-companion --workers=1
cargo test --workspace --locked
```

Playwright のケースは狭幅の O01 で発話の登録・一覧・コピー拒否時の選択・解除、沈黙のターン選択、切替後の旧一覧の破棄を扱う。実ウィンドウでの受け入れは、専用 worktree の開発 DB に合成の公開履歴を用意して実施する。 [開発保存先の分離](../DEVELOPMENT_STORAGE.md)
