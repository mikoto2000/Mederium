# 基本設計: エラー・復旧

状態: 提案。関連 R02/R05/R06/R08〜R10/R13。

エラー DTO は `code, safeMessage, requestId, executionId?, retryAction, billingCertainty, stateRevision` のみ。provider の raw body/認証 header/URL query/入力本文/プロンプトを含めない。ログも同じ allowlist による。UI の汎用「再試行」は推論再送に結び付けない。

| 分類 | 例 | 会計 | 状態・操作 |
|---|---|---|---|
| Validation / Conflict | 入力不正、旧 revision | 送信なし | フォーム修正/再取得 |
| NotReady / BudgetDenied | キーなし、能力未確認、上限不足 | 予約なし | 開始拒否/対象予算待ち |
| TransportUnsent | 送信前に証明可能な失敗 | 全予約解放 | 接続設定確認、対象保留 |
| ProviderRejected | 認証/429/5xx | 無課金根拠ありのみ解放、それ以外Unknown | 対象保留、認証/上限確認 |
| OutputInvalid | JSON不正、空、切断 | usage精算、欠落はUnknown | 本人判断失敗/発話失敗、補修呼出しなし |
| UnknownUsage | timeout/送信後cancel/crash | hold維持 | 照会/手動精算、再送なし |
| MemoryBlocked | 要約失敗/文脈不足 | usage別管理 | active head維持、対象停止 |
| StorageFatal | disk full、DB破損、commit失敗 | 既存予約維持 | 世界Error、新規送信禁止 |
| SecurityRejected | URL/ZIP/IPC違反 | 送信なし | 操作拒否、既存データ維持 |
| Sleep / Interrupted | OS休止、異常終了 | Sent→Unknown | Paused復元、埋合せなし |

判断の部分失敗はその者を候補から除き、正常者で抽選する。全判断失敗は TurnFailed、正常な不参加/希望なしは SilenceRecorded。発話失敗はその turn を failed にし再抽選しない。接続エラーは自動無限再試行せず対象の保留を解除するまで新規送信しない。未知実績があっても残予算で進めるかは、保留理由と予約制約を確認した明示再開に限る。

## 停止・再入

pause/stop は新規送信を直ちに禁止。送信済みだけ応答または timeout を待ち、検証済み結果の公開と保存までを安全境界とする。pause は Paused、stop は Stopped。未開始キューは保持。cancel は送信前のみ release、送信後は Unknown。停止要求後の次段階 LLM は開始しないため、その turn は interrupted で確定できる。送信中の発話が正常完了すれば停止前に公開可能であることを UI に示す。

二重 stop/pause は冪等。Pausing 中の resume は Busy、stop は停止へ優先。保存完了前に終了成功を返さない。OS強制終了では復旧規則を適用し、ネットワーク応答との完全な原子性を約束しない。

## 復旧の順序

復旧規則はdomain/applicationの論理契約、OS/store errorの分類はnative adapterの責務とする。将来Webのtab終了・Worker破棄・容量/永続許可喪失は別の障害源で、nativeと同じsignalが得られると仮定しない。将来同期では取得したcheckpointを自動実行命令にせず、未確定推論を再送しない。ブラウザ障害コードや同期recovery機構はMVPへ追加しない。

排他→DB整合性→migration→未確定execution隔離→turn中断確定→snapshot再構成→Paused。DBを変更できない場合は推論停止の診断画面とバックアップ案内のみ。外部照会で得た usage は旧executionへ訂正 entry を追記し、操作 command ID で精算重複を防ぐ。手動精算は実績根拠・数量・操作者の明示確認を記録し、「請求なし」と「不明」を混同しない。
