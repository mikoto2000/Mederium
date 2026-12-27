# 観察ログのしおり

2026-12-28、起点 `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`。#276 の実装候補。O01 の閲覧を拡張し、R11・R14〜16・R46、AC69・AC109、IMP-065 と関連する。新規要件番号と台帳番号は並行案件と調整して統合時に決める。保存・一覧・コピーの実装を先行し、独立レビューと統合は未実施。 [#276](https://github.com/mikoto2000/Mederium/issues/276) · [観察画面](../../ui/UI_SPECIFICATION.md#o01-場の観察) · [IMP-065](../../product/IMPROVEMENT_BACKLOG.md#imp-065)

## 操作と保存

- O01 のログ行で「ターンの公開記録」を開き、記録ごとにしおりを追加・解除する。沈黙の範囲行からは実ターンを選ぶ。確定した通常ターンの発話・話題の種・参加・退出・正常沈黙・公開行動を対象にする。公開行動の本文は確定イベントの `currentActivity`。受付通知と現在の住人カードには登録入口を置かない。
- 「しおり」には現在の世界・場の一覧を出す。1ページは50件、順序はイベント連番の降順。SQLite は元イベントと発生時の場の参照を記録し、本文は取得時に公開イベントから投影する。元イベントまたは世界の削除に連動する。仮移行番号は `0071`。最新版を統合する際に #258・#278・#279 の移行と照合する。
- 一覧の「本文をコピー」は選んだ本文だけを WebView の Clipboard API に渡す。コピーが拒否されたら、同じ本文を選択済みの読み取り専用欄に出す。追加のライブラリ依存はない。
- #275 の統合後は `{worldId, placeId, sequenceKey}` を共通移動に渡す。しおりの一覧とターンの詳細は十進文字列の連番を返す。場の切替後は新しい O01 を描画し、旧ダイアログを閉じる。 [未決事項](../../product/OPEN_ISSUES.md#issue-276-しおりの保存と移動)

## 受け入れ条件ごとの結果

| 条件 | 確認したこと | 残る確認 |
| --- | --- | --- |
| AC1 登録・解除・一覧・移動・再起動 | TypeScript テストで IPC の引数と十進文字列を確認。SQLite 3.49.1 の隔離 DB で移行 0070 → 0071、旧イベントの保全、重複登録、ページ継続、再オープン後の発話・行動を確認。 | Native の統合テストと通常版の再起動。#275 の接続後、150件より古い記録への移動、対象フォーカスと最新への復帰。 |
| AC2 帰属と削除 | 二世界・各二場の合成 DB で別の場のイベントを拒否し、同じ表示ターン番号から場別に記録を取得。元イベントの削除と既存の世界削除 SQL を確認し、別世界のしおりが残った。 | Native の世界削除入口。場切替時に遅延応答が届く UI ケース、住人移住後の元記録の確認。 |
| AC3 コピーの情報境界 | アダプターテストで明示コピーまで書込みが発生せず、選択された公開本文1件が渡ることを確認。SQL で追加の payload フィールド、非公開イベント、未確定ターン、異常沈黙を除外。 | 実 IPC の許可範囲、Windows WebView2 の実クリップボードと失敗時の手動コピー、他 OS。 |
| AC4 関連回帰 | TypeScript の標準テスト70件、Vite ビルド、Rust と UI の書式確認。対象のしおり20,001件に対して索引から51件を読取り、先読みの1件を除く50件を返す。ローカル SQLite の一覧 SQL は15回の中央値 2.260 ms。 | 通常入口の狭幅・場切替・過去ページ・観察仲間・ワールドセット取込、履歴・記憶・会計の前後比較、Native を含む性能。 |

`check_product.py` と `check_docs.py` は成功。診断版構成検査は既存の通常版との差分で1件失敗し、起点 SHA と同じ差分（通常版だけにある27件）を確認した。今回の3権限は両構成に追加されている。Playwright のシナリオと fixture の JavaScript 構文は確認済み。

## 情報境界の確認

既存の確定公開ビュー `companion_public_events` を読み取り、専用 DTO で本文・種別・発話者・場内ターン番号・十進連番・登録状態を投影する。Native は選択中の世界と場を確認する。書込みは SQLite の即時トランザクション内で元イベントの帰属・公開範囲を照合したうえで、しおりの状態を更新する。IPC は通常観察 UI を持つローカル `main` ウィンドウに許可し、予算、実行、記憶、観察仲間の既読には触れない。コピー用の IPC、外部送信、推論呼出しは追加していない。独立セキュリティレビューおよび実 WebView での検証は残る。 [情報境界](../../adr/0013-observer-and-developer-builds.md)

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
