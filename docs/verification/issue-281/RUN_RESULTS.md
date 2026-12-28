# #281 クリップボードから住人アイコンを設定

2026-12-28。基点は 6b6c945、実装は 06a10e7。対象は [#281](https://github.com/mikoto2000/Mederium/issues/281)、[IMP-058](../../product/IMPROVEMENT_BACKLOG.md#imp-058)、関連 R26／AC58。住人定義と定義専用ワールドセットは R46／AC137〜140、R48／AC146〜148 の関連回帰として扱う。

## 利用手順

1. Windows で PNG または JPEG の画像をクリップボードへコピーする。
2. 「住人」で「新しい住人を登録」または既存住人の「設定を見る」を開く。
3. 「ここを選んで Ctrl+V で画像を貼り付け」をクリックするか、Tab でフォーカスする。Ctrl+V を押し、プレビューを確認する。
4. 「住人を登録確定」または「住人の設定を保存」で反映する。画面を閉じると未確定のアイコン変更を破棄する。

画像は 5 MiB・縦横各 4,096 px 以内。ファイル選択と共通の検証・中央切り抜きで 128×128 PNG に変換する。読み込めないときは欄内に案内し、その時点のプレビューを保持する。

## 受け入れ条件ごとの結果

| #281 の条件 | 結果 |
| --- | --- |
| 1. Windows 通常版で貼り付け・プレビュー・保存 | ヘッドレス Chrome の合成 PNG／JPEG で、新規登録・既存編集のプレビューと、確定時に同じ PNG が既存コマンドに各1件届くことを確認。Native 合成試験でファイル SQLite の再オープン後に画像が一致した。実 Windows クリップボードと通常 WebView2 を通す製品起動・再起動は未検証。 |
| 2. 画像なし・不正画像・取消で既存画像を保全 | 合成イベントで、空・テキストのみ、PNG 偽装、寸法・容量超過、壊れた PNG のデコード失敗を確認。プレビュー後の取消、変換中の削除・ファイル選択・フォーム送信の抑止、連続貼り付け、閉じて再表示した後の変換結果の破棄を確認。氏名と SOUL のイベントは通常どおり通過。 |
| 3. 既存機能の回帰 | UI 単体と既存ブラウザー試験で、ファイル選択、解除、管理カード・ラウンジ・発話の画像表示、世界・場の切り替え、登録、住人定義と定義専用ワールドセットの画面導線を確認。Native 合成試験では登録から両方の定義 ZIP への往復を通し、新 ID の住人との対応と 128×128 px の画素を確認した。実際にクリップボードへコピーした画像を使う Windows 実機での一連の操作は未検証。 |
| 4. 手順と環境 | 操作手順を記録。ブラウザー試験は Windows 上の Chrome 159.0.8154.113 と合成素材、Fake Native service を使用。500×650 px の合成貼り付けも同じ Chrome で2回成功。実機の Windows／WebView2 版、コピー元、再起動後の結果は次回記録する。 |

### 実行記録

- Red。実装前の合成テストで、登録ダイアログに貼り付け欄がなく失敗することを確認した。
- Green。自動割当のループバックポートを使ったヘッドレス Chrome Playwright で、貼り付け・登録済み住人・住人定義・定義専用ワールドセットと関連画面の選択試験8件が成功。別実行で貼り付けの再試験と推論設定・復旧画面5件も成功。
- TypeScript と UI 単体69件、フロントエンドビルド、書式、製品境界を確認した。
- npm run test:resources-ui は先頭16件が成功した後、推論設定の 1182 px ケースで仮想時間内に結果が返らず中断した。無変更の基点 6b6c945 でも同じ箇所で再現した。推論設定と復旧の両幅は実時間の Playwright で各2件成功した。

### 追加 Native 合成回帰（2026-12-28）

- Native テスト対象は 5b32b0cd2803707c843732e3c1beea4db14e4df0、tree b507b6cd43558911e4249e8a6bc7a8deac451439。関連44件のうち42件成功・失敗0件。既定の除外2件は、それぞれ通過した隔離プロセス試験が起動する専用子プロセス。
- 追加した registered_portrait_survives_both_definition_zip_round_trips は、評価なしの通常 Native 登録から始める。同じ合成画像を住人定義と定義専用ワールドセットで書き出し、別ストアに読み戻す。住人 ID と宛先の世界、SOUL、PNG を照合し、既知の画素値まで確認した。既存の画像検証・メタデータ除去・既存住人の保存と SQLite 再オープンも成功。
- Windows x64、Cargo 1.99.1。ビルド3並列、テスト2並列。初回のオフラインコンパイルは3分43秒、最終の関連テスト実行は5.97秒。実行したコマンドは以下。

```powershell
cargo test -p mederium-desktop --lib --locked --offline -- --test-threads 2 avatar::tests:: world_set:: resident_portability:: generation2::resident_transfer_tests::
```

- 専用ビルド先・後片付け対象は `F:\project\mederium-builds\issue-281-native-target`。その下の evidence に related-native-verification.log、narrow-playwright.log、tested-source.json を保存した。狭幅 Chrome の対象は 20aec52cc743c8b34a3e5ccf55ffaec7160cecc8。製品境界、フロントエンドビルド、書式を再確認した。試験は合成素材と隔離ストアで実行し、Windows のシステムクリップボードと稼働中のユーザー画面は操作していない。

## セキュリティ自己レビュー

貼り付け欄の paste イベントから PNG/JPEG の File を取得する。テキストや HTML、URL を画像入力に使わない。読み込みの開始は利用者のファイル選択または貼り付け操作に限定し、変換結果には元ファイルの名前やメタデータを引き継がない。保存時は既存の iconDataUrl と Native の再検証・再符号化を使う。IPC、CSP、Tauri 権限、SQLite 移行、依存パッケージとライセンスに差分はない。合成素材と Fake service を使い、実データ・資格情報・実 LLM は使用していない。独立レビューは未実施。

## 次回の Windows 実機検証

専用 worktree から通常のデバッグ版を起動する。開発サーバーを使わない構成とし、[worktree 別の保存先](../DEVELOPMENT_STORAGE.md)を使用する。

```powershell
npm run build
cargo run -p mederium-desktop --features app-shell,custom-protocol --locked
```

Paint と Snipping Tool でそれぞれ合成画像をコピーする。新規登録と既存編集で Tab／クリックから貼り付け、プレビュー・確定・再起動後の保持を確認する。評価を選ばず、推論を開始しない。文字だけの貼り付け、未確定のまま閉じる操作、既存ファイル選択と解除も確認する。貼り付けて保存した画像を住人定義と定義専用ワールドセットでそれぞれ往復し、画素と住人の対応を比較する。使用した Windows/WebView2 の版、コピー元、通常デバッグビルド、再起動・往復の結果を残す。

Rust ワークスペース全体は cargo test --workspace --locked、画面の全 E2E は npm run test:resources-e2e。通常の Tauri シェルビルド、全ワークスペース回帰、固定ポートの全 E2E は未実施。実機操作には別途 15〜25 分を見込む。Release・macOS・Linux は未検証。独立レビュー後に PR、CI、マージ、main 回帰と後片付けを行う。
