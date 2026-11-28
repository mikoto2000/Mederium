# Windows実スリープ試験の手順と結果

対象はG2の実通知確認。通常のmock/注入試験を代替にしない。PCを自動スリープさせず、人間がWindowsをスリープ・復帰させる。認証画面の操作は人間が行う。実LLM/OS資格情報/ネットワークは使わない。

## 現在の実画面確認

開発版でサンプル2人格の参加、各100回付与、テーマを次turnまで保留、turn1/2で最大一発話、残数98/96、通常終了・再起動Pausedと同じ履歴/予算の復元を確認。これは実スリープではない。厳密な送信中pauseのタイミングは注入試験を根拠とし、実画面のクリックで通信開始順序まで証明しない。

## 実施結果

2026-11-28、commit `1ffd62840c9ddf7d18d4b8fa8ef921f1c4bc13f9`、Windows 10.0.26300 / OS・processともX64 / S3で4case各1 PASS。依頼者の手動操作と復帰確認、実window READY、nativeのSuspend/Resume双方を照合した。idle 83.47秒、preparing 48.41秒、inference 46.32秒、commit 84.47秒。詳細とgateの残件は[実行記録](RUN_RESULTS.md)。この実績は他OS/CPU/配布版全体の保証とは区別する。

## 手動試験の準備

`driver::hardware::manual_windows_power_stage`はWindows専用・明示ignored試験。通常CIで実行しない。`MEDERIUM_SLEEP_STAGE`を指定しない場合はwindowを作る前に拒否する。各caseは独立した架空サンプルと一意の一時SQLiteファイル/OS datastore lockを使う。ユーザーのアプリデータへ接続しない。WAL/FULL/FK/migrationは通常と同じで、DB境界を確実に保持するためconnectionは1、試験だけpool取得期限660秒。OS通知待ちは600秒で打ち切る。

| stage | 待機地点 | 復帰後の確認 |
|---|---|---|
| idle | 正常沈黙の完了後、180秒の次turn待機 | Paused/intent=false、新turn・新送信なし |
| preparing | SQLite connectionを他のtransactionが保持し、準備読取が待機中 | Paused、新turn・LLM呼出しなし |
| inference | 共通gatewayの永続送信意図後、mock応答待ち | Interrupted、未知の1枠を保持、再送なし |
| commit | 発話候補完成後、公開write境界の取得待ち | 未公開発話を破棄、Interrupted、公開済み参加は保全 |

commit caseは実SQLiteの公開methodと実power adapterの組合せを検証する。数ミリ秒のディスクcommit内部を人手で狙う試験ではない。transaction取得後に認可したcommitは原子的に完了してよく、通知後の次dispatchは禁止する。純粋/SQLite障害注入試験でall-or-nothingとguardの接続を別に検査する。

## 実行

依頼者が手動操作できる時に1caseずつ実行する。READY表示より前にスリープしない。試験用の小さなwindowだけを閉じると中止となり、成功扱いにしない。

```powershell
$env:MEDERIUM_SLEEP_STAGE = 'idle' # 次にpreparing / inference / commitを個別実行
cargo test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked driver::hardware::manual_windows_power_stage -- --ignored --exact --nocapture
```

1. `READY hardware <stage>`と試験windowのREADYを確認。
2. 人間がWindowsをスリープさせ、復帰・必要なロック解除を行う。
3. 実native callback由来のSuspendとResumeの両方を確認してから結果を判定する。人工のWM_POWERBROADCASTを送信しない。
4. caseごとのPASS/FAILED、対象commit、Windows/S3、未検証事項をRUN_RESULTSへ記録する。

4caseが未実施/失敗の間はG2を達成扱いにせず、製品の連続実行flagを解放しない。実OS通知の成功だけでもG1/G3/実LLMの許可を兼ねない。

実機確認後のnative連続mock経路も検証した。power登録後のcapability有効化だけでは開始せず、明示Resumeで複数turnへ自動進行し、Pauseで止まる。試験で短くした間隔は180秒へ戻し、通常終了・再起動Paused/turn5/同履歴・同残数と間隔180秒を実画面で確認した。
