# 観察体験の改善 検証記録

## 対象と許可

2026-12-01のユーザー依頼：テーマの即時チャット表示、発話判断の積極化、手元PNG/JPEGによる住人アイコンの登録と3箇所表示。R24〜26/AC56〜58/IMP-038〜040。専用worktree .worktrees/theme-chat、branch codex/theme-chat。ローカルCI・自己レビュー・通常マージ・main回帰・清掃まで進める。実API/Computer Useは使わず、Playwright導入はIMP-037の将来フェーズのまま。

## Red → Green

- observer_timeline未実装のRed→受理済みテーマの保存投影。管理境界の前後で1件、同ID再適用でも1件、公開後は実イベントだけに置換。本人経験や旧timeline APIは従来時期を維持。
- UIの即時テーマ/専用style/上部Acceptedテーマ除外のRed→実装、UI66件Green。既存の次会話で公開という画面説明を即時通知と本人到達に分けて改訂。
- decision-v1に対するversion期待のRed→v2の小さな雑談を許す指示。意思false/予算/元気/抽選のルールは不変。実モデルの改善率は未検証。
- avatarの正規化stubが正常画像を拒否するRed→上限付きPNGデコード/画素再符号化。SVG/外部URL/不正/巨大画像拒否、metadata除去、保存CAS/削除/再起動を確認。UI68件、画像付き3表示箇所。
- headless test:layoutで実PNG/JPEG取込→128px PNG化、偽装SVG拒否、発話左アイコン/上部アイコン、3サイズの追尾/履歴閲覧/操作バー可視を確認。実機Computer UseやPlaywrightとは区別する。

## 安全性自己レビューと限界

画像はPNG/JPEGをブラウザーで小さなPNGへ変換し、nativeでも実デコード・最大128px・容量制限を検査。画素だけ再符号化し、元ファイルパス/EXIFを保存しない。画像/観察者のテーマ通知をLLM入力にしない。任意コード・外部URL・新しい実API経路なし。既存の元記憶・Unknown・予算・送信承認を迂回しない。画像codec/base64は既存lock版を直接依存としMIT通知義務を確認。実機ファイルダイアログ・実LLMの発話率・全OSは未検証。最終差分レビュー/全CI/PR/統合/回帰/清掃の証拠は後続記録へ追記する。
