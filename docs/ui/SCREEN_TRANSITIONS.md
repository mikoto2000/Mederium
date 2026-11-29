# 画面遷移 v0.6

通常版の内部観察リンクを除外。新規M00は提案、O03/O04は旧IDのDEV専用対応を維持する。Alphaの現状と設計の区別はPOST_ALPHA_IMPACT。

```mermaid
flowchart TD
    Launch --> I01 --> I02 --> O01
    O01 <--> O02
    O01 <--> M00
    O01 --> D01
    O01 --> D03
    O01 --> D10
    M00 --> M01 & M02 & M03 & M04 & M05 & M07 & M08 & M09
    M02 --> D02
    M03 --> M04 & D05
    M05 --> M06 & D06
    M07 --> D04 & D10
    M09 --> D07 & D08 & D09
    I02 --> M06 & M08 & M01 & M02 & M04
    O01 --> D11
```

ダイアログは元画面へfocus復帰。編集は未保存内容を保持し保存/破棄/戻る。管理を開いても稼働制御は既存規則、設定保存/画面遷移/取込で推論を始めない。テーマ受付と公開は別。

DEV専用entry→O03(Turns)↔O04(Agents/Memory)、LLM/World tabs。通常entryからDEVへのroute/link/handlerなし。設計資料のdeveloper.htmlは別途手動で開くデモで、通常製品の実行時切替ではない。
