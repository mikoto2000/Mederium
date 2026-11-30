# 視覚デザイン候補: Enchanted Terrarium

R16のファンシー・ファンタジー方向は確定。以下の色/書体/細部は提案でありモックで評価する。「小さな魔法の箱庭を覗き込む」、cozy/storybook/草花/ガラス/古書の余白、会話を邪魔しない控えめな星と細線。重厚RPG/報酬演出/常設chat入力/管理dashboard風の通常観察を避ける。世界設定はSF/現代/日常も可。

| token | 候補値 | 用途 |
|---|---|---|
| paper / surface | #F8F2E7 / #FFFCF6 | 背景と会話 |
| milk / border | #E5D7C3 / #D9C6A3 | 補助背景と装飾境界 |
| lavender / sage | #C9BEDD / #A6B6A1 | 控えめなaccent背景 |
| gold | #B99A5E | 装飾専用、本文文字に使わない |
| ink / muted | #51443E / #5E4B37 | 本文/補助文字、淡色上の可読性を優先 |
| focus | #5D4775 | 3px outline、淡色と区別 |
| spacing / radius | 8px基準 / 16pxカード、999px円形 | 狭幅で折返し |

見出しはYu Mincho/Hiragino Mincho/serif、会話本文はYu Gothic/Meiryo/system-ui/sans-serif。font-size16px、line-height1.9を候補、英語長文はoverflow-wrap:anywhere。外部font通信/新規同梱fontなし、素材license追加なし。自作CSS/文字モチーフとイニシャルを使い画像未設定でも成立。任意画像/dark詳細はQ49。

共通部品: 名前+イニシャル、WORLD/PLACEカード、登録住人カード、primary/quiet button、44px円形封筒、入力/fieldset、native dialog、理由付きstatus、details高度設定。tokensをstyle.css一箇所で管理し画面固有色を増やさない。製品導入時は既存React部品へ段階適用、テーマengine/大規模UI依存なし。

色だけで状態を示さず名前/文字/記号併用。本文contrast4.5:1以上、focus/操作境界3:1を目標に実測。hoverだけの操作なし、keyboard/visible focus/label/dialog focus/ESC/復帰、200%/狭幅/長い日英名を検証。prefers-reduced-motion/forced-colorsへ配慮。自動scrollは過去閲覧で止める。装飾線の低contrastを機能境界に流用しない。

通常版は会話中心、技術費用/エラーはM07/D10で明確に表示。DEVは密度高い表/JSON/filter、通常の世界観へ合わせる必要なし。製品の通常buildにはDEV部品を含めない。

モック実測で補助文字#66523Dとlavenderの比が4.19:1だったため、補助文字候補を#5E4B37へ調整した。装飾色goldは本文に使わない。

## 依頼者提供の画面イメージへの対応

参照画像は[参照索引](references/README.md)。場・管理・新住人v3・アプリ設定v2・接続/結果をデザイン根拠とする。画像はレイアウト/雰囲気の参考で、画像内の設定値/接続先/採否を確定要件や実接続許可にしない。

観察は丸角の一つの箱、上部にブランドと小さい履歴/管理アイコン、場カードとパステルの住人イニシャル、アイコン+名前付きの広い会話、下部の丸い再生と封筒。左ナビを常設しない。モックの画面索引/検証操作はアプリ枠の外へ置く。

管理はWORLD/PLACEを縦積みの横長カード、下に住人3人と追加カード。画像なしの代替装飾を標準とし、提供画像の城/室内bitmapを製品の必須assetへ取り込まない。編集は鉛筆+accessible name。新住人はv3のタブ/一枚カード/中立人物マーク/創作欄/default要約/個別radio/大きな登録ボタン。技術詳細は折りたたむ。

アプリ設定はv2のdefault LLMと作成予算を分けたカード、推論parameterを高度設定へ。個別住人LLMは一式の二択、入力は読みやすいpill形を候補。接続API種類はradio、結果は推論・usage・costの項目と方式別理由を左右に並べる。費用/安全条件を削って簡略化しない。

話題の種は封筒から必要な時だけ会話直下に展開する非モーダルD01を推奨案とする。背景暗転/常設入力なし、開時はtextareaへfocus、Escape/取消/確定で封筒へ復帰、Tabで再生操作にも移動可。元のモーダル案から参考画像に合わせた変更であり、製品の最終採用はモックレビューで判断する。


## 2026-11-30: 改訂画面の情報量

既存の淡いファンタジー調・中央ダイアログを継承。料金方針は独立したカード/ダイアログ、金額欄は保護を選んだ時だけ。観察に技術メーターを追加しない。方式説明、具体的な不足理由、読みやすい確認欄を優先し、正常時の復旧ダッシュボードを増やさない。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。
