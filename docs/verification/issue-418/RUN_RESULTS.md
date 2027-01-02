# #418 共通操作のコントラストとフォーカス

2027-01-02、公開 main [`4d8069f82ef19de4bbbca33379b3229004bb6292`](https://github.com/mikoto2000/Mederium/commit/4d8069f82ef19de4bbbca33379b3229004bb6292) を着手時と候補確定前に `git ls-remote` で確認した。関連は R16、AC39 のコントラスト・キーボード・小円形封筒、AC46 の入力エラーと案内、ADR0013、[IMP-013](../../product/IMPROVEMENT_BACKLOG.md#imp-013)。要件・受入基準・ADR の本文変更は0件。 [#418](https://github.com/mikoto2000/Mederium/issues/418)

## 受入条件の判定

| 条件 | 判定と根拠 |
| --- | --- |
| 共通ボタン・入力欄・フォーカス・選択の整理 | 候補で実装。紙色・茶系の背景、操作境界、主系ボタンのホバー色、紫の外側輪郭を共通 CSS に設定。濃色のボタンとナビは明色の縁を併用する。既存の選択属性に下線を対応させ、箱庭と設定目次では太字も使う。チェック欄は Edge 標準のチェック印を使う。 |
| 文字4.5:1、識別境界・輪郭3:1 | 代表フィクスチャで合格。通常、ホバー、フォーカス、フォーカス＋ホバーを測定し、ナビ・ツリー・タブは選択中の組合せを含む。用いた色対と例外は下記に記録。 |
| キーボード、色以外の選択・警告、既存の意味 | 代表フィクスチャで合格。選択の下線と外側の輪郭を同時に識別できる。入力エラー、利用不可の理由、送信先・料金の警告、評価中断の文言を比較した。架空マークアップのアクセシビリティツリーは5場面とも前後一致。製品側の差分は [共通 CSS](../../../ui/src/style.css) のみ。 |
| 前後画像・測定値・未確認条件・台帳 | 記録済み。前後の PNG 44枚、合否と丸め前の測定原本、IMP-013 の一覧・詳細・履歴を更新した。採否は「採用」、対応状況は「一部実装済み」、フェーズは5（当初予定）。 |
| 画面全体・OS別配色・高密度表示 | 後続範囲。全画面の回帰は [#422](https://github.com/mikoto2000/Mederium/issues/422)、高密度観察表示は [#389](https://github.com/mikoto2000/Mederium/issues/389) が扱う。 [#387](https://github.com/mikoto2000/Mederium/issues/387) と #389 の個別レイアウトに差分は0件。 |

## 比較方法と画像

Windows のヘッドレス Edge **159.0.4402.78**、Playwright **1.66.1**、device scale factor **1**、sRGB。前後で同じ [架空フィクスチャ](fixtures.mjs) を使い、比較元の CSS は Git から固定 SHA で取得した。フォーカスは `Tab` で移し、固定ナビと親スクロール枠を含む輪郭の収まりを確認。文字200%は CSS のルート文字サイズを200%に設定した条件。各ビューの実効ビューポートは1182×832または320×832 CSS px。

| 表示 | 1182×832 | 320×832 | 1182×832・文字200% |
| --- | --- | --- | --- |
| 観察の主ボタン（ホバー）、小円形封筒、評価進捗リスト（フォーカス） | [前](evidence/observation-desktop-before.png)・[後](evidence/observation-desktop-after.png) | [前](evidence/observation-narrow-before.png)・[後](evidence/observation-narrow-after.png) | [前](evidence/observation-text-200-before.png)・[後](evidence/observation-text-200-after.png) |
| 箱庭ツリー、利用不可ナビと理由 | [前](evidence/garden-desktop-before.png)・[後](evidence/garden-desktop-after.png) | [前](evidence/garden-narrow-before.png)・[後](evidence/garden-narrow-after.png) | [前](evidence/garden-text-200-before.png)・[後](evidence/garden-text-200-after.png) |
| 設定目次、入力エラー、送信先・料金の警告 | [前](evidence/settings-desktop-before.png)・[後](evidence/settings-desktop-after.png) | [前](evidence/settings-narrow-before.png)・[後](evidence/settings-narrow-after.png) | [前](evidence/settings-text-200-before.png)・[後](evidence/settings-text-200-after.png) |
| 観察仲間の対象ツリー、チャット／観察日誌 | [前](evidence/companion-desktop-before.png)・[後](evidence/companion-desktop-after.png) | [前](evidence/companion-narrow-before.png)・[後](evidence/companion-narrow-after.png) | [前](evidence/companion-text-200-before.png)・[後](evidence/companion-text-200-after.png) |
| 取り込みのチェック欄 | [前](evidence/import-desktop-before.png)・[後](evidence/import-desktop-after.png) | [前](evidence/import-narrow-before.png)・[後](evidence/import-narrow-after.png) | [前](evidence/import-text-200-before.png)・[後](evidence/import-text-200-after.png) |

- 静的ダイアログを Edge の `showModal()` で表示。テキストエリアの初期フォーカス、`Tab`、`Shift+Tab`、`Esc`、封筒への復帰を確認した。 [前](evidence/observation-dialog-before.png)・[後](evidence/observation-dialog-after.png)
- Edge の強制配色エミュレーションで選択中ナビの下線と輪郭、設定のエラー・警告文とエラー欄の輪郭を確認した。 [観察の前](evidence/observation-forced-colors-before.png)・[後](evidence/observation-forced-colors-after.png) · [設定の前](evidence/settings-forced-colors-before.png)・[後](evidence/settings-forced-colors-after.png)
- グレースケールで観察仲間の対象・チャットの下線と、設定のエラー・警告文を目視した。 [観察仲間の前](evidence/companion-grayscale-before.png)・[後](evidence/companion-grayscale-after.png) · [設定の前](evidence/settings-grayscale-before.png)・[後](evidence/settings-grayscale-after.png)

## 色対と測定結果

Edge の計算済みスタイルから文字、実効背景、枠と隣接面、輪郭色を読み、WCAG の相対輝度で丸め前に判定した。濃色の主系ボタンは塗り面と外側を対にする。下表は代表値。 [文字の基準](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) · [識別境界の基準](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html)

| 測定点 | 前 | 後 | 候補の色対 |
| --- | ---: | ---: | --- |
| 主ボタン・選択中ナビのホバー文字／面 | 1.26:1 | **8.94:1** | `#FFFCF6` / `#59442F` |
| 通常ボタンの枠／内側と外側 | 2.61:1 | **4.55:1** | `#8A704F` / `#FFFCF6` |
| 白い入力欄の枠／内側と外側 | 1.56:1 | **4.66:1** | `#8A704F` / `#FFFFFF` |
| 選択中の箱庭ツリーの枠／内側 | 1.78:1 | **3.25:1** | `#8A704F` / `#DED7C9` |
| 選択中の設定目次のフォーカス輪郭／周囲 | 4.19:1 | **6.67:1** | `#5D4775` / `#EEEAE2` |
| 利用不可ナビのフォーカス輪郭／周囲 | 半透明、CSS 色対は4.66:1 | **7.42:1** | `#5D4775` / `#FAF6ED` |
| 入力エラー＋フォーカスのエラー枠／面、輪郭／面 | 6.00:1、5.02:1 | **6.00:1、8.00:1** | `#A54535`、`#5D4775` / `#FFFFFF` |
| 入力エラー・送信先警告の本文／面 | 7.86:1 | **7.86:1** | `#51443E` / `#F9E8E1` |

通常配色の候補の最小値は文字・封筒アイコン5.23:1、識別枠3.25:1、選択印6.53:1、フォーカス輪郭6.67:1。濃色面の外側の明色の縁と塗り面は7.22:1以上、紫の輪郭と明色の縁は7.82:1。利用不可ナビの文字は5.35:1、理由の本文は9.13:1。評価中断の本文は8.04:1。

チェック欄は PNG の不透明な画素を採取した。選択済みの白いチェック印／塗り面は4.21:1（`#FFFFFF` / `#0075FF`）から7.40:1（`#FFFFFF` / `#66523D`）。塗り面／紙色は3.62:1から6.36:1。未選択の枠（`#767676`）は白い内側に対して4.54:1、紙色に対して3.91:1で前後同値。 [チェック済みの前](evidence/checkbox-checked-before.png)・[後](evidence/checkbox-checked-after.png) · [未チェックの前](evidence/checkbox-unchecked-before.png)・[後](evidence/checkbox-unchecked-after.png)

装飾線および文字・開閉記号で識別する未選択ツリー項目の透明枠は識別境界の測定対象外。ネイティブの `disabled` ボタンは非操作状態として閾値の対象外。フォーカス可能な `aria-disabled` ナビと理由の本文は測定した。

## 再現と検証範囲

| 検証 | 結果 |
| --- | --- |
| `node docs/verification/issue-418/compare.mjs red` | 固定 main で先に不合格を再現。最終測定器で129/205合格、76不合格、終了1。 [Red 原本](evidence/red.json) |
| `node docs/verification/issue-418/compare.mjs compare` | 対照151/227、候補261/261合格、終了0。候補192色対。項目数の差は候補で描かれた下線・明色の縁、非透過の利用不可ナビ文字、前後のアクセシビリティツリー照合を追加計測した分。 [測定原本](evidence/compare.json) |
| `npm test` | 既存のオフライン UI 単体86件合格。 |
| `npm run build` と `npm run build:memory-dev` | 成功。通常版の既知のチャンクサイズ警告は継続。 |
| `npm run format:check`、比較スクリプトの Prettier、`git diff --check` | 成功。 |
| `python -B scripts/check_docs.py`、台帳契約テスト | 成功。 |

安全性レビューは製品差分とフィクスチャを照合。製品の警告文、操作名、ARIA 属性、状態判定、権限・送信・実行の契約は既存コードどおり。静的比較はオフラインの一時 Edge コンテキストで、ページは CSP で外部リソースとスクリプトを遮断し、製品の JavaScript・IPC や利用者データを読み込まない。実アプリを起動しての実行、送信、承認、停止、再開は0件。実 LLM、利用者 DB、資格情報へのアクセスは0件。依存追加と追加ライセンスは0件。既存ロックファイルと一致するローカルの Node 依存を再利用した。

現行製品 WebView2、OSの明暗・強制配色・表示倍率、ブラウザーのページズーム、スクリーンリーダー実機、他OS、全画面のアクセシビリティは未確認。狭幅と文字200%は独立した条件で、320pxと文字200%の組合せは未確認。入力欄より下の内容は、狭い画面や大きい文字ではスクロールして閲覧する。候補はローカルで、PR・リモート CI・マージ・main 回帰は未実施。
