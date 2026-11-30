# AOD設計レビュー

2026-12-01。対象は設計/文書/候補schema/静的モックと構造検査のみ。[依頼](../development/AMBIENT_OBSERVATION_TASK.md)の製品一括実装を禁止する範囲を守る。独立第三者レビューは未実施で、本書は自己レビューと整合検査の記録。

## 成果物対応

| 依頼の成果物 | 正本/確認 |
|---|---|
| 現在の判断/抽選/沈黙投影、既知/不明原因 | [設計§2/3](../design/AMBIENT_OBSERVATION_DESIGN.md)のコード根拠と2つの異なるbaseline |
| 観測の現状/不足 | 設計§4、[DEV](../design/DEVELOPER_TOOLS.md)、[trace](../design/DIAGNOSTIC_TRACE_FORMAT.md)。writer未実装を区別 |
| 元気の役割/0境界 | 設計§5、[未決AOD-Q01](../product/OPEN_ISSUES.md)。既存の予約gateを黙って外さない |
| 公開行動/出力契約 | 設計§6、候補JSON Schema。旧3key、新4key、prompt版を混同しない |
| 確定/記憶/復元/整合 | 設計§7/8。発話との整合A/Bと意味的外面性の残リスクを明記 |
| 情景 | 設計§9、Scene/Theme別kind、次実turn、LLM追加0、持続/世界作用未決 |
| UI | [HTML](../ui/wireframes/ambient-observation.html)、[PNG](../ui/wireframes/screenshots-ambient/O01-public-activities.png)。通常/沈黙/再起動・dialogを静的に表示 |
| 比較・予算/性能 | [評価計画](AMBIENT_OBSERVATION_EVALUATION.md)。複数反復/実時間/費用Unknown、17.65%は条件付き判断数の計算 |
| 依存/順序/PR分割/テスト | [実装計画](../development/AMBIENT_OBSERVATION_PLAN.md)、AOD-C01〜18。採用/着手待ち |
| バックログ/関連仕様 | [台帳](../product/IMPROVEMENT_BACKLOG.md)。030の具体策を保留し問題調査を継続、029/031/032を未決定/設計中 |
| 人間の判断事項 | AOD-Q01〜08。既存Q55等を再利用/改番せず新しい名前空間 |

## 設計上の確認と残リスク

- 利用者は観察者で、最小発話率/強制発話/行動変更義務/GM/専用行動LLM/世界内時計/自動天候/感情数値/ログイン課題を導入しない。
- currentActivityは外面の候補で、技術的AgentView.activityや非公開STATE/reasonから作らない。構造検証で内面非漏出や自然さを保証できないことを明記し、人間評価を採用gateにする。
- 同じ確定snapshot、他者未確定案を参照しない、最大一発話、精算後の重み、失敗時非再抽選/同ID非再送、Unknown/原記憶/coverage/期間/金銭保護を維持する。
- 新行動とevent/経験/turnのatomic commit、旧terminal receipt互換、意味重複/退席/最後に確認した様子/ZIPは未実装の候補。条件が未決のまま製品へ有効化しない。
- 沈黙の保存/本人経験/全LLM入力を変更しない。入力除外の保留と、UI表示簡略化の候補を分ける。
- 旧v1データ2/30とスクリーンショット5/16、最新v2の新baseline計画を区別。43凍結紐付けと42正常判断の違いを送信/課金の証拠へ推測しない。
- PR25/26のIMP-031のfallback誤記は今回訂正。既採用decision-v2を自動撤回したり、別の候補文言を追加入力しない。

## 検証方針

mock/schemaファイル未存在のRedを確認後、`python -m unittest discover -s scripts -p test_ambient_design_contract.py -v` 4件Green。Keepに任意textを持込めない閉じたschema形状、3画面状態/公開行動、私的field/外部実行なし、Theme/Scene dialogを確認する。JSON Schema全文の実validator/製品parseや公開行動の実装成功を検証したものではない。

HTMLは静的で、モジュール/通信/保存/推論/乱数を持たない。既存Chromeの隔離headlessで資料PNGを生成し、原本O01 PNGとの色/円形/封筒と後続指示の差を確認した。製品アプリ/ユーザーのブラウザーを操作するComputer Useや実機GUIテストは行っていない。

文書/台帳検査・差分レビュー・対象SHA/PR/統合/main回帰/清掃は[実行記録](../verification/ambient-observation-design/RUN_RESULTS.md)へ記録する。新しい依存/製品コード/実APIは追加しない。未決事項は設計の成果物であり、採用済み製品の未解決P0として隠さない。
