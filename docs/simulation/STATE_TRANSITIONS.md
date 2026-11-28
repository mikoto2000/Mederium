# 状態遷移（基本設計案）

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Running: 明示開始
    Running --> Pausing: 一時停止要求
    Pausing --> Paused: 安全境界
    Paused --> Running: 再開
    Running --> BudgetWaiting: 全員活動不能
    BudgetWaiting --> Running: 補充・再開条件成立
    Running --> Error: 重大エラー
    Error --> Paused: 復旧
    Running --> Stopping: 停止要求
    Stopping --> Stopped: 保存完了
    Paused --> Stopped: 停止
    BudgetWaiting --> Stopped: 停止
```

ターン: Preparing → Compacting → Selecting → Evaluating → Arbitrating → Generating → Committing → Completed。候補なしは Silent → Committing。生成失敗は Failed → Committing（継続可の場合）。重大エラーは Error。沈黙は稼働状態ではない。

AGENT: 未参加 / 待機 / 要約中 / 判断中 / 傾聴 / 発話中 / 予算待ち / エラー。推論: Reserved → Sent → Settled または Unknown。送信前キャンセルは Release 可。送信後は利用量確認なしに解放しない。

## 詳細遷移表（レビュー用提案）

関連 R02/R03/R05/R06/R10。永続化は [DATA_MODEL](../design/DATA_MODEL.md)、異常処理は [ERROR_HANDLING](../design/ERROR_HANDLING.md)。初期図の Error は復旧まで推論禁止。全状態で snapshot 読取と停止要求を受け付ける。未記載遷移は InvalidState とし状態を変えない。

| 現状態 | 入力/条件 | 次状態 | 原子的記録・制約 |
|---|---|---|---|
| Stopped | start、参加者/接続/文脈/予算正常 | Running | 明示開始を記録。ゼロ人は開始拒否 |
| Stopped | 不足設定/予算 | Stopped | 検証結果のみ。テーマなし/一人は許容案 |
| Running | pause | Pausing | 新規送信禁止、送信済みだけ終了待ち |
| Running / Pausing | stop / 終了承認 | Stopping | stopを優先、新規送信禁止 |
| Pausing | 安全commit完了 | Paused | checkpoint保存 |
| Stopping | 安全commit完了 | Stopped | 保存成功後のみ終了可 |
| Paused | resume、前提正常 | Running | 次ターン1回、遅延補完なし |
| Paused | stop | Stopped | checkpoint保存 |
| Running | 全員予算/要約費不足 | BudgetWaiting | 次turn/LLMを作らず待機理由保存 |
| BudgetWaiting | 補充境界/手動補充で条件成立 | Running | ユーザー開始済みの稼働に限り再開、補完なし |
| BudgetWaiting | pause / stop | Paused / Stopped | 補充による自動再開を解除 |
| Running | 全員が非予算理由で活動不能 | Paused | 手動確認を要求、反復失敗を防止 |
| Running | 境界で参加者0 | Stopped | 退出event後停止 |
| Running / Pausing / Stopping / BudgetWaiting | OS sleep | Paused | 新規送信禁止、Sentは不明管理 |
| 任意 | DB/整合性/安全性の重大障害 | Error | 可能な範囲でcheckpoint、送信禁止 |
| Error | 整合性確認と手動復旧 | Paused | 自動再送しない |
| 起動 | 前回状態復元 | Paused（初回はStopped） | 未完turnをInterrupted、SentをUnknown |

同じ start/pause/stop command ID は冪等。同内容でも別startをRunning中に送れば AlreadyRunning。Pausing/Stopping中resumeはBusy。管理画面への遷移は稼働に影響しない。設定/テーマ/所属変更はキューへ受理し、停止中は即時安全境界、稼働中は次turnのPreparingで適用する。

## ターン遷移

| 状態 | 正常出口 | 例外・停止 |
|---|---|---|
| Preparing | 境界適用commit→Compacting | 不正pendingは拒否、重大保存失敗→Error |
| Compacting | 必要な本人要約→Selecting | 失敗者を保留。他者は続行、全員不能なら世界待機 |
| Selecting | ID順に参加抽選→Evaluating | 全員不参加はSilent |
| Evaluating | 同一snapshot、全結果確定→Arbitrating | 不正判断者除外。全判断失敗ならFailed |
| Arbitrating | 正重みから一人→Generating | 候補0はSilent、当選者予約不能はFailed、再抽選なし |
| Generating | 完成・検証→Committing | 空/不正/失敗はFailed、未完成非公開 |
| Silent / Failed | outcome付きでCommitting | 正常沈黙だけSilenceRecorded |
| Committing | 経験・結果・turn終端を一括commit→Completed | disk/DB失敗→Error |
| 非終端 | 停止要求 | 新規LLM禁止。送信中完了を反映、未開始段階はInterruptedでcommit |

Completed の outcome は spoken/silent/failed/interrupted。turn ID/番号を再利用しない。境界で公開済みテーマ/入退出と予約精算は、後段の失敗でも巻き戻さない。途中crashは確定済み範囲だけ復元し、未完turnを再実行しない。

## AGENT と推論

AGENT 状態は当該turnと在席/記憶/予算から導出する。未参加→参加で待機、待機→要約中/判断中/傾聴、当選→発話中、turn終端→待機。予算/記憶不足→予算待ち、非予算障害→エラー保留。退出は次境界で未参加へ。予算枯渇でも在席中は経験を取得。管理表示のエラー保留と人格的状態を混同しない。

| 推論状態 | 遷移 | 条件 |
|---|---|---|
| 未作成 | Reserved | 全予算を一括予約 |
| Reserved | Released | 送信意図記録前の取消/未送信証明 |
| Reserved | Sent | durable送信意図記録、直後にHTTP |
| Sent | Settled | usageと金額確定、失敗出力も精算 |
| Sent | Unknown | timeout/取消/クラッシュ/usage不足 |
| Unknown | Settled | provider照会/根拠付き手動精算 |
| Settled / Released | 終端 | 二重精算拒否、訂正は追記entry |

UnknownをReservedへ戻さない。actor以外の課金テストも同じgateway/DB予約を利用する。補充境界・二重応答・重複コマンドは TEST_PLAN の障害注入対象。

## 実行環境との境界

状態/遷移可否/再入規則はdomain、sleep/終了/時計/送信結果を観測する処理はnative driverに分離する（NFR01）。Tokio/Tauriのsignal型を遷移の公開型へ含めない。将来のtab終了/Worker破棄をnative sleepと同じ通知保証としない。Web版の追加状態・同期による自動再開は未採用であり、MVPの明示開始/Paused復元/Unknown再送禁止を維持する。
