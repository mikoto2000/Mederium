# Python CLI

住人固有の記憶容量を採用した現行製品では、先に [製品定義の版・対応worker・診断](../experiment-harness-phase3a-regression/DEFINITION_CONTRACT.md) を確認する。旧記憶方式のBaselineは固定版のCLIとworkerを組み合わせる。

リポジトリ直下で Python 3.12 の標準ライブラリを使用する。先に [専用 worker](../experiment-harness-phase1/PHASE_1A.md) をビルドする。専用の利用者フォルダーに journal と出力先を用意し、Git、同期ストレージ、共有フォルダーへの保存を避ける。本文ファイルの保存先は worker の専用 ACL 下に固定される。

```powershell
python -B -m scripts.experiment_harness validate scripts/experiment_harness/examples/fake-600.json
python -B -m scripts.experiment_harness init scripts/experiment_harness/examples/fake-600.json private/run.sqlite
python -B -m scripts.experiment_harness start private/run.sqlite --worker target/debug/mederium-experiment-dev.exe
```

| コマンド | 役割 |
|---|---|
| prepare journal --worker path | 凍結済み HTTPS 定義のモデル・接続を隔離 G2 に登録 |
| https-configuration journal --worker path --profile UUID | 送信なしで設定・資格情報の版を照会 |
| approve-route journal --worker path --profile UUID | OS が観測した経路と承認対象アドレスを照合し、route revision を登録 |
| credential-set / credential-revoke journal --worker path --profile UUID --revision N --operation-id UUID | N は現在の資格情報版。登録・更新は非表示入力、失効は秘密入力不要。機械入力には改行なしの専用パイプと --secret-stdin を使用 |
| approval-preview journal --phase N --allocation file | 当該試行・フェーズ・接続・資源・予算の完全な利用条件と digest を表示 |
| authorize-https journal --worker path --phase N --allocation file --approved-digest hex | 利用者が確認した利用条件に限定して許可を登録 |
| preflight journal --worker path --phase N | 送信なしで承認、料金、認証・経路の版、資源と残額を照合 |
| register-pricing journal --worker path --terms terms.json --source source.txt --approved-digest hex | UTF-8 原資料と独立に確認した terms の digest を照合し、試行の停止中に外部台帳へ登録。再登録は同一内容だけ成功 |
| validate definition | 型、承認済み定義の digest、モデル参照、絶対目標、必要容量を確認 |
| init definition journal | 新しい journal に凍結済みの定義と試行 ID を記録 |
| start journal --worker path [--through-phase N] | 初期化し、凍結済みの実験を実行 |
| budget-status journal --worker path | 外部予算台帳から現在の試行の held、spent、確定・保守的費用、超過数を取得 |
| status journal | owner が最後に確認した状態、進捗、未解決操作と要求中の制御を照会 |
| pause journal | owner に安全な一時停止を要求 |
| stop journal | owner に終了を要求 |
| resume journal --worker path [--through-phase N] | 明示的に再開し、worker と耐久 receipt を照合 |
| fork journal destination --phase N --worker path [--definition path] | N 番目の完了 checkpoint を新試行へ復元。予算付きの残フェーズには新しい試行の承認 ID を指定した定義が必要 |
| artifacts journal | 収集済みのページ、観測、イベント、checkpoint を再検証 |
| events journal --phase N --output path | 照合済みのイベントを新規 UTF-8 JSON Lines に出力。試行と発生時刻の欠測を保持 |
| report journal [--output path] | 集計と完全性を JSON で出力し、指定時は新規ファイルにも保存 |

stdout は UTF-8 JSON 1 行。構文エラーは終了コード 2、契約違反は理由コードと 3、ローカル I/O 不成立は 4、実行後の Blocked／Interrupted は 5。正常な停止、照会、検証は 0。プロセスが OS に終了させられた場合は OS の終了コードに従う。

定義 version 1 は、UUID の experimentId、adapter、unit、mode、setup、昇順の phases、policy、resources、evaluation、retention を必須とする。setup は定義 DTO と digest、承認参照、登録済み Fake プロフィールを含む。phases[].target は絶対正常ターン数。options は observeAt、checkpoint、capture、timeoutSeconds。change は対象住人、接続、プロフィール、承認参照を指定する。Fake の既定は unrestricted。各フェーズの finite grant に lease を束縛すると、合成の exclusive・monitored-shared・unrestricted を使える。予算試験では全フェーズの options.fakeGrant に承認 ID・版、UTC ミリ秒の期限、実験・試行上限、1回の上界、用途とデータ種別を明示する。実験定義例には実利用の許可や予算を入れない。Phase 3 用の未承認例は validate が ExternalUseDisabled で拒否する。Fake の options.fakeGrant.pricing に合成の料金契約を指定できる。費用の集計は confirmedCost、conservativeCost、held と overrunCount で区別する。HTTPS の接続設定と資格情報 revision は setup.httpsSettings と options.httpsGrant で凍結する。[料金契約](BUDGET_AND_SETTLEMENT.md) と [HTTPS 操作](REAL_TRANSPORT.md) を参照。数値上限・順序はバリデーターと Rust worker の両方で検査する。

register-allocation journal --worker path --terms allocation-terms.json --source source.txt --approved-digest hex で割当証拠を登録する。allocation terms は issuer、route、lease、nonCooperativeExcluded を含む。lease の allocationProofSha256 は source の UTF-8 原バイトに対応する。connection-test journal --worker path --phase N --operation-id UUID は固定データの送信を伴い、preflight と別に実行する。接続確認用の purpose と fixedConnectionTest が必要。

## 資源利用権の操作

`register-allocation` で発行元、割当キー、試行、接続先、一次資料と承認 digest を登録する。exclusive では非協調クライアントも除外した証拠が必要。
`allocation-status JOURNAL --worker EXE --lease UUID` は現在の利用権、revision、owner epoch を返す。
`allocation-update JOURNAL --worker EXE --terms EVENT.json --source SOURCE --approved-digest SHA256 --operation-id UUID` は進行中も使用できる。EVENT は experiment、trial、lease、issuer、expectedRevision、action、sourceSha256 を持つ。renew には validUntilMs、observe には observation、release と reconcile-release には externalDrained=true と発行元の drain 証拠が必要。revoke と owner-lost は直後の新規予約を拒否する。再送には同じ operation ID と内容を使う。

## 未確定利用の確認と精算

`usage-list JOURNAL --worker EXE` は未確定の execution を最大16件返す。next を --after に渡す。--all は精算済みも含む。reserved、held、spent、costKind、settledRevision と G2 の communication、result、usage、g2Revision、unsentProof を比較する。古い履歴は `usage-history JOURNAL --worker EXE --execution UUID` の next を --after に渡す。

`usage-reconcile JOURNAL --worker EXE --terms TERMS.json --source SOURCE --approved-digest SHA256 --operation-id UUID` は停止中に使う。terms は experiment、trial、execution、expectedG2Revision、action、reason、sourceSha256 を含む。provider-statement では事業者の計数 input・output を非負十進整数の文字列で指定する。g2-settlement は既存 G2 証拠の再照合、g2-unsent は G2 の耐久的な未送信証明に基づく解放。運用者が一次資料と照合した terms の正規化 digest を渡す。通信・結果の事実と外部精算はそれぞれ照会できる。通信を再実行する操作は含まない。

--through-phase は現在位置より後の1始まりのフェーズ番号。中間フェーズの成果物保存後は Paused / PhaseBoundary、最終フェーズは Completed。owner が離れた後に資源の解放と次の承認を実行できる。

完了済みの report は、凍結した観測予定・成果物の種類を参照一覧と照合し、保存先の各ファイルを再検証する。予定の欠落・ファイル消失では materialsComplete=false と materialsError を返す。途中の報告は確定したところまで出力する。
