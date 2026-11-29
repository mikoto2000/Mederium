# 画面構成と遷移

```mermaid
flowchart TD
  I01 --> I02 --> Defaults[I02-defaults] --> World[I02-world] --> Place[I02-place] --> Agents[I02-agents] --> Ready[I02-ready] --> O01
  O01 --> O02
  O01 --> D01 --> Queued[O01-queued] --> Public[O01-public]
  O01 --> D03
  O01 --> M00
  O01 --> M08
  M00 --> M01
  M00 --> M02 --> D02
  M00 --> M03 --> M04
  M03 --> Edit[M04-edit]
  M03 --> D05
  M04 --> Sample[M04-sample]
  M04 --> Import[M04-import]
  M04 --> Custom[M04-custom]
  M00 --> M05 --> M06 --> Test[M06-test] --> Result[M06-result]
  M05 --> D06
  M00 --> M07 --> D04
  M07 --> D10
  M00 --> M09 --> D07
  M09 --> D08
  M09 --> D09
  O01 --> D11
  subgraph DEV[開発者専用ビルドのみ]
    DA[DEV-agents 旧O04] --> DM[DEV-memory]
    DT[DEV-turns 旧O03] --> DL[DEV-llm]
    DL --> DB[DEV-budget]
    DW[DEV-world] --> DG[DEV-logs]
  end
```

通常版からDEVへの矢印を作らない。索引は設計資料なので両方にアクセスできるが、製品UIの導線ではない。

## 旧画面ID
- O01/O02、M01–M09、I01/I02、D01–D11を引き継ぐ。
- 旧O03（ターン詳細）はDEV-turns、旧O04（個別観察）はDEV-agents/DEV-memoryに機能移管する案。通常版に必要な会計・復旧はM07/D10に残す。
- M00は統合管理の仮ID。既存画面の再構成でもよい。
- `-paused`、`-queued`、`-public`、`-sample`、`-import`、`-custom`、`-edit`、`-test`、`-result`、I02の各段階は状態/サブ画面の例であり、すべて独立ルートにする必要はない。
- 画面IDを再採番する場合は過去の仕様・要求トレーサビリティとの対応を残す。

## モックの注意
リンクは代表遷移を表す。保存、削除、接続テスト等のボタンは実処理を行わず、説明用の画面に移動するだけ。実装時は対象ID、draft、revision、起点への戻り、権限、活性条件、確認、エラー処理を正しく扱う。
