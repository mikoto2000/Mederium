# 設計モックと版別索引

最新の仕様・外観参照は[2026-11-29提供パッケージ](../references/LATEST_REFERENCE.md)。以下のv0.6は先行する操作検証用モックとして保持する。D01の非モーダル動作は最新指定の中央モーダルと異なり、最新版対応済みとは扱わない。最新47状態は同梱index/PNG/画面別仕様を参照する。

現行v0.6（2026-11-29）: `index.html`をローカルブラウザで開く。アプリ枠外の折りたたみ「設計資料の画面一覧」から通常25画面状態、別途`developer.html`を直接開くとDEV2画面状態。通常モックにはDEVへのリンクなし。これは設計資料の別HTMLで、製品の実行時debug解除ではない。

全内容は架空データ。通信/課金/製品DB/OSキー/永続saveを使わない。LLM/活動予算default、seed、STATE、倍率、管理入口、細部tokensは提案。モデル/usage/cost/予算数値は製品既定値や実測結果ではない。名前/サンプル/ファイル内容はページ再読込で消える。

## 操作できるもの

- O01→M00→WORLD/PLACE/住人編集→観察に戻る。世界名の模擬保存、住人の登録/参加の区別。
- M04新規/サンプル/ファイル切替、UTF-8 SOUL.txtの読込・プレビュー（本文上限なし）、default/custom一式の切替。活動済み住人編集では初期記憶欄なし。
- M08 default設定→影響preview→模擬保存。LLMは将来変更も反映する案、予算は作成時copy案と明記。
- M06 metadata例と推論結果例を別操作。無課金、有料、固定料金usageなし、cost報告のみで予約不可、課金Unknown、送信後timeoutの架空例/方式可否/理由。
- 封筒→会話直下の非モーダルdialog→取消/Escape/届ける→受付表示。設計確認detailsの「次の実ターン（例示）」で公開表示。実際のscheduler/LLMを動かさない。
- DEV tabs/agent切替。readonly架空データ、追加推論/内部編集なし。

検索/履歴paging/本物の保存/予算判定/状態遷移/初期設定完了管理/速度計算/ZIPは表示例のみ。モックのhardcoded scenarioを製品resolverとして転用しない。予算/データ/復旧D群も安全契約を説明する例示で実処理はしない。

## 画面対応と画像

| v0.6 | 旧ID/対応 | スクリーンショット |
|---|---|---|
| 観察・履歴 | O01/O02 | screenshots-v06/O01.png、O02.png |
| 封筒・話題dialog | D01、O01内で展開する非モーダルdialog | screenshots-v06/D01.png |
| 管理入口 | 新規M00案 | screenshots-v06/M00.png |
| 世界/場所 | M01/M02 | screenshots-v06/M01.png、M02.png |
| 登録一覧/新住人/編集 | M03/M04 | screenshots-v06/M03.png、M04.png、M04-edit.png |
| 接続一覧/結果/方式 | M05/M06 | screenshots-v06/M05.png、M06.pngとM06-paid/missing/bound/unknown/timeout.png |
| 予算/defaults/data | M07/M08/M09 | screenshots-v06/M07.png、M08.png、M09.png |
| 初期設定 | I01/I02 | screenshots-v06/I01.png、I02.png |
| DEV | O03/O04を別HTMLへ移管 | screenshots-v06/DEV.png |
| 狭幅390px | O01 | screenshots-v06/O01-narrow.png |

`legacy-v05/`は更新前HTML/CSS/JS、`screenshots/`の旧26PNGはv0.3時点を保全。旧内面閲覧/旧copy/旧導線を現行仕様の正本にしない。画像は今回のブラウザ検証成功後だけ生成したものを実績として扱う。

## 再検証

`python scripts/check_docs.py`でID/リンク/表/版境界を検査。`node scripts/test_wireframes.cjs --screenshots`でPlaywrightのChromiumを使い、導線/ファイル/default切替/テーマ受付と公開/focus/狭幅/外部通信0を確認。Playwrightは検証環境の既存packageを使用し製品依存へ追加しない。必要時`MEDERIUM_PLAYWRIGHT_ROOT`でpackage絶対パス、`MEDERIUM_CHROMIUM`で既存browser executableを指定する。

200%相当は1280pxを640CSSpxに縮めたlayout試験。OS実ブラウザzoom/スクリーンリーダー/forced-colorsの実機検証とは区別する。最終製品のアクセシビリティ/通常ビルド非混入は将来受け入れ条件。

新規作成のsample/file/custom状態はscreenshots-v06/M04-sample.png、M04-file.png、M04-custom.png。現行画像は公開テーマ例O01-theme-published.pngを含め合計27枚、旧版26枚と別ディレクトリに保存する。

後続の依頼者イメージ11枚は[参照索引](../references/README.md)。新住人v3/アプリ設定v2を優先した。通常観察に常設sidebarを置かず、検証用索引/操作はアプリ枠の外にある。D01は非モーダルでTab離脱可。モデル名やURLを実接続許可とみなさない。


## R22/IMP-028による更新

2026-11-30: 活動Money選択を除き、Requests/Tokensに改訂。M06は上限なしの明示確認と方式結果、M07は任意金額上限/不明料金件数、I02は費用方針→承認付き試験→方式推奨へ更新。旧screenshots-v06と提供PNGは履歴として保持し、今回製品/架空fixtureの画像は別版へ保存する。defaults/tutorial全体は引き続き計画であり製品実装済みではない。


## 2026-12-01 AODの静的表示案

[公開行動のモック](ambient-observation.html)、[資料PNG](screenshots-ambient/O01-public-activities.png)。通常・沈黙・停止/再起動後とTheme/Scene dialogの内容例。すべて架空の確定サンプルで、操作/推論/保存はなく製品未実装。通常内面は表示しない。参照原本の色/円形/封筒を維持し、後続のヘッダ削除・元気・住人画像を優先する。既存25+2状態の過去検証件数へ混ぜない。[設計](../../design/AMBIENT_OBSERVATION_DESIGN.md)。


## IMP-032採用版（2026-12-01）

[現在行動の静的モック](current-activity.html)と[実SimulationPanelの画像・検証](../../verification/current-activity/RUN_RESULTS.md)。旧AOD候補/提供原本は履歴として保全。行動表示だけを採用し、Scene dialog/コンパクト/参加政策は実装しない。
