# #403 検証記録

## 固定基点と今回の確認

2027-01-02、[Issue #403](https://github.com/mikoto2000/Mederium/issues/403) の本文4条件とコメント0件を確認した。設計の証拠基点は公開 main [`658d35246a0af69ed045d92592d14fa920d154aa`](https://github.com/mikoto2000/Mederium/commit/658d35246a0af69ed045d92592d14fa920d154aa)。着手時の `git ls-remote origin refs/heads/main` とローカル `origin/main` はこの基点と一致した。第1親 `fb182ea` との差分は [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の改善バックログ1件。

初回候補の作成前に公開 main が [`7c88620871fee5e4ccda024cc345bfdf425c9f27`](https://github.com/mikoto2000/Mederium/commit/7c88620871fee5e4ccda024cc345bfdf425c9f27) に進んだため、このコミットを PR #410 初回候補の親にした。[PR #408](https://github.com/mikoto2000/Mederium/pull/408) の差分は #378 の検証文書と台帳、合成試験とフィクスチャの4ファイル。製品、画面仕様、R16・AC39/AC46、IMP-013 の差分はない。追加された #378 AC3 の合成回帰は、世界未登録のモデル確認入口から、世界作成後に準備へ戻ってモデル設定を継続する導線を扱う。 [#378 の追補](../issue-378/RUN_RESULTS.md)

PR #410 作成後、[PR #409（#382）](https://github.com/mikoto2000/Mederium/pull/409) が公開 main [`db100a8475e35b01f03d2a0744775c56ca6bdc00`](https://github.com/mikoto2000/Mederium/commit/db100a8475e35b01f03d2a0744775c56ca6bdc00) に統合された。[PR #411](https://github.com/mikoto2000/Mederium/pull/411) も含む公開 main [`c89d8a05199c431327405017ba114959f0ad2bf6`](https://github.com/mikoto2000/Mederium/commit/c89d8a05199c431327405017ba114959f0ad2bf6) を文書候補の専用 worktree に取り込んだ。ここで確認したのは統合の事実と文書候補の差分。画面・CSS の調査基点と下記の測定時点は従来のまま。PR #409 統合以降の観察画面の調査・描画再測定は未実施。

#391 の公開統合 `9b04edd` から固定基点までにも #375・#371・#376 などの統合がある。CSS・画面入口・架空フィクスチャを照合し、#391 の既存実測値に測定時の版を付けた。固定基点の画面については React・CSS・既存試験コードの静的照合を実施した。新規の描画実測は実施していない。 [#391 / PR #399](https://github.com/mikoto2000/Mederium/pull/399) · [#375](../issue-375/RUN_RESULTS.md) · [#371 / PR #401](https://github.com/mikoto2000/Mederium/pull/401) · [#376](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)

## 固定CSSのコントラスト

固定版の [style.css](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/src/style.css) から不透明の sRGB 色対を抽出し、Pythonで再計算した。8ビット成分を255で割った値を `s` とし、`s <= 0.04045` なら `s / 12.92`、それ以外は `((s + 0.055) / 1.055) ** 2.4`。線形化した R・G・B に 0.2126・0.7152・0.0722 を掛けて足した値が相対輝度。明るい側を `L1`、暗い側を `L2` とし、`(L1 + 0.05) / (L2 + 0.05)` で比較した。本文・操作文字4.5:1、識別に必要な境界・フォーカス3:1は [意匠ガイド](../../ui/VISUAL_DESIGN_GUIDELINES.md) の目標。

| 対象と適用範囲 | 前景／隣接背景 | 比 | 静的判定 |
| --- | --- | ---: | --- |
| `:root` の本文／標準紙色 | `#51443e` / `#f5eddf` | 8.04:1 | 代表色対で4.5以上 |
| `.timeline small`、`.timeline .event` が会話欄の紙色に載る場合 | `#627168` / `#fffcf6` | 5.02:1 | 代表色対で4.5以上。色付きカードは別に確認 |
| `:focus-visible` の3px外側線／標準紙色 | `#8f6740` / `#f5eddf` | 4.32:1 | 代表隣接色で3以上。遮蔽・他の面・強制配色は未確認 |
| 選択中ナビ・共通主ボタンの通常時 | `#fffcf6` / `#66523d` | 7.22:1 | 4.5以上 |
| 選択中ナビ・共通主ボタンのホバー | `#fffcf6` / `#ede1cb` | **1.26:1** | **4.5未達**。後述の規則が適用される操作 |
| 通常ボタンの金色枠／ボタン内側・標準紙色の外側 | `#b99a5e` / `#fffcf6`・`#f5eddf` | 2.61:1・2.30:1 | 境界を操作の識別に使う場合の確認対象 |
| 一般入力の枠／内側の白 | `#cbd1c8` / `#ffffff` | 1.56:1 | 形の識別を枠に頼る箇所の確認対象。外側とエラー時の実効色も採る |
| 封筒のアイコン／通常時の面 | `#665478` / `#ede4f2` | 5.47:1 | 代表色対で3以上 |

ホバーの背景を指定する `button:hover:not(:disabled)` の詳細度は `0,2,1`。背景と文字を指定する `button[aria-current="page"]` は `0,1,1`、`.primary` は `0,1,0`。個別の上書きがない有効なボタンでは、ホバー中は背景のみ `#ede1cb` に変わり、明るい文字 `#fffcf6` が残る。該当例は共通ナビの選択中ボタン、観察の主操作、箱庭の「この場を観察する」。ナビの選択線は文字比に影響しない。ここでの値は固定CSSからの計算。ブラウザーの計算済みスタイル、OSの上書き、重なりや透明度を含む描画評価は残る。 [共通ナビ](../../../ui/src/ResourceApp.tsx) · [観察](../../../ui/src/ResourceObserver.tsx) · [箱庭](../../../ui/src/GardenDetails.tsx)

## 既存のChrome・Edge・Windows実画面

| 証拠と条件 | 確認できた範囲 |
| --- | --- |
| #391 の Chrome 159.0.8154.113、基点 `fee96ff` と候補 `ebec48a` | 架空の観察UI、幅500pxで有効な高さを直接固定。**500×499px** は会話欄 **174.0625px（34.88%）** で35%基準 **174.65px** を **0.5875px** 下回る。**500×555px** は会話欄 **230.0625px（41.45%）** で35%基準 **194.25px** を満たす。両版同値。Chrome 標準20場面を実効高さ499pxで採った際は両版19/20。 [固定条件と版](../issue-391/RUN_RESULTS.md#pr-395-統合後の再比較) |
| #391 の Edge 159.0.4402.78、同じ基点・候補 | Playwright は基点276/289、候補289/289。旧13件は観察仲間7件・旧予算期間2件・旧利用量グラフ4件。この比較と Chrome の会話欄高さは別の試験。Chrome の幅500pxの未達は基点・候補共通。後続の `f84abe52` と `221820f` の固定対照も同じ2寸法・同じ会話欄高さ。 [#391 の初回比較](../issue-391/RUN_RESULTS.md#pr-395-統合後の再比較) · [#398 後の対照](../issue-391/RUN_RESULTS.md#独立再レビューの指摘と-pr-398-統合後の関連回帰) |
| #379 の Edge と #374 の Chrome、#371 の Edge | #379 は観察・利用量の共通ナビを320〜460pxの4px刻みと500／1182px、文字100%／200%で比較。#374 は送信先3入口を320／500／1182pxと320px・200%で確認。#371 は長い同名の削除確認、文字200%の2方式、取消・確定後の戻り先を確認。各記録の対象版と個別経路に適用する。 [ナビ](../issue-379/RUN_RESULTS.md) · [送信先](../issue-374/RUN_RESULTS.md) · [住人](../issue-371/RUN_RESULTS.md) |
| [PR #7](https://github.com/mikoto2000/Mederium/pull/7) の Wry、[PR #85](https://github.com/mikoto2000/Mederium/pull/85) の Windows WebView2 | PR #7 時点の1180×800設定で封筒、中央モーダル、暗幕、Tab／逆Tab、Esc と起点復帰。PR #85 の当時の WebView2 158.0.4370.61 ではサンプル登録、箱庭ツリー・場選択、観察・住人・利用量・共通設定を確認。 [PR #7 の実画面記録](../phase-3/LATEST_UI_CHECK.md) |
| [PR #19](https://github.com/mikoto2000/Mederium/pull/19) と [PR #20](https://github.com/mikoto2000/Mederium/pull/20) | PR #19 の Chrome 1166×737／784×505／500×555で会話欄の追従・内部スクロール・過去位置・操作の非重複。PR #20 の架空GUI4状態×3サイズは当時の観察・予算の確認。 [会話欄](../chat-scroll/RUN_RESULTS.md) · [旧予算](../budget-separation/RUN_RESULTS.md) |

通常の Tauri 窓の設定は1180×800、最小860×620。上表の500・320等はブラウザーの実効 CSS px。今後の比較ではブラウザーやWebView2の版、指定窓寸法と実効領域、文字拡大率、Windows側の表示倍率を記録する。 [Tauri 窓設定](../../../crates/mederium-desktop/tauri.conf.json)

## 今回の文書検証と残作業

| Issue #403 の条件 | 照合した成果 |
| --- | --- |
| 1. 主要画面と仕様 | [画面棚卸し](INVENTORY.md#1-通常版の主要画面) の画面別根拠で確認。R16・AC39/AC46 の該当箇所、最新の画面入口、見出し・余白・配色・カード・操作の差を記録。 |
| 2. アクセシビリティと既存表示の保全 | [達成範囲](INVENTORY.md#2-アクセシビリティの達成範囲と残作業) と本記録の色対・寸法で確認。明暗・強制配色、色以外の手がかり、狭幅・拡大、キー操作とフォーカス、警告・明示操作の根拠と未確認を記録。 |
| 3. 提案と既存課題の重複 | [最小トークンと候補](INVENTORY.md#3-最小トークンと修正候補) で優先度・受入方法と #389、#218、#280 等との分担を照合。 |
| 4. 台帳反映・別課題候補 | [IMP-013](../../product/IMPROVEMENT_BACKLOG.md#imp-013) の一覧・詳細・履歴を照合。実装済み範囲・実測版・未確認を追記し、既存採否・対応状況と PR #407 履歴を保持。別課題候補3件は [棚卸し](INVENTORY.md) に記録。 |

初回候補と公開 main 取り込み後の候補で、文書検査 `python -B scripts/check_docs.py` は486ファイル、台帳検査 `python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` は12件が通過。各候補の基点に対する差分は Markdown 3件に限定し、`git diff --check` で空白エラーがないことを確認した。

固定版の同寸法での再描画、現行製品の WebView2、OSの明暗・強制配色・表示倍率、スクリーンリーダー、別OSは未確認。明示操作と警告の表示根拠は既存仕様と試験から参照した。今回の安全性確認は文書差分の点検に限り、実製品起動、外部送信、実LLM、利用者DB・資格情報へのアクセスは0件。製品・スクリプト・CI・依存関係の差分は0件で、追加ライセンスなし。R16・AC39/AC46 は照合対象で、要件・受入基準・ADRの本文変更は0件。
