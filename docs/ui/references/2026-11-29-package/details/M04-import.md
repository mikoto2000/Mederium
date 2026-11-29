# M04-import — 住人追加・ファイル読込

- 区分: 通常
- 位置付け: 確定方針を反映する参考モック
- PNG: [screenshots/M04-import.png](../screenshots/M04-import.png)
- HTML: [screens/M04-import.html](../screens/M04-import.html)

## 目的
SOUL.mdの取込導線。

## レイアウトと表示内容
ドロップ領域、ファイル選択、制約、プレビュー。

## 操作と遷移
選択後プレビュー→M04。

## 状態・検証
サイズ、UTF-8、空白SOULを検証。読込エラー時draft維持。

## 情報境界・実装上の制約
初期MEMORY取込は採用後検討。既存記憶を上書きしない。

## 関連画面
M04 / M00
