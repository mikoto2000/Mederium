# M04-edit — 住人の編集・活動開始後

- 区分: 通常
- 位置付け: 確定方針を反映する参考モック
- PNG: [screenshots/M04-edit.png](../screenshots/M04-edit.png)
- HTML: [screens/M04-edit.html](../screens/M04-edit.html)

## 目的
既存住人の人格・技術設定編集。

## レイアウトと表示内容
名前、概要、SOUL、現在有効LLMと予算。開始後MEMORY本文なし。

## 操作と遷移
保存/取消、個別設定、補充。

## 状態・検証
対象revision・pending・未保存変更・方式変更停止条件。

## 情報境界・実装上の制約
既存記憶と会計履歴維持。デバッグ以外で記憶を閲覧しない。

## 関連画面
M03 / M04-custom / D04
