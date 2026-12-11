# Phase 3 への引き継ぎ

## 実験前に確定する条件

| 分類 | 作業 |
|---|---|
| A. 技術的に検証済み | 定義凍結、経路観測、資格情報の版管理、有限枠承認、HTTPS 最終予約、資源の取得・更新・失効・解放、G2 利用量の訂正・未送信証拠の照合、観測、本文採取、checkpoint と停止復元。各条件の数値と試験範囲は検証記録を参照。 |
| B. 実環境での設定・承認 | モデルと接続先、OS に登録する秘密、許可するアドレス、料金資料と上界、最大費用・トークン数・回数、UTC 期限、送信可能な用途とデータ、資源発行元・競合キー・監視・欠測方針、本文の保存・閲覧・保持期間。707e の管理者が実際の利用権を発行し、排他を選ぶ場合は非協調クライアントの除外も確認する。 |
| C. 技術的な残項目 | 今回の Phase 3 開始条件に該当する追加実装はない。[実行結果](VERIFICATION.md) を参照。 |

## 準備から最終停止まで

Windows x64 で実験用 worker をビルドし、利用者専用のローカル作業ディレクトリを用意する。下記の `eh` は PowerShell で定義する。変数には運用者が確認したファイル、ID、digest を設定する。

```powershell
cargo build --locked -p mederium-desktop --release --features experiment-dev --bin mederium-experiment-dev
function eh { python -B -m scripts.experiment_harness @args }
$worker = (Resolve-Path target/release/mederium-experiment-dev.exe).Path
eh validate $definition
eh init $definition $journal
eh prepare $journal --worker $worker
eh https-configuration $journal --worker $worker --profile $profile
eh approve-route $journal --worker $worker --profile $profile
eh credential-set $journal --worker $worker --profile $profile --revision $currentCredentialRevision --operation-id $credentialOperation
```

1. 定義に両フェーズの絶対目標、25正常ターンごとの観測、checkpoint、本文採取、最大枠と送信可能データを指定する。初期化の trialId を割当機関に渡す。プロフィールの接続・資格情報の版を凍結済み条件と照合する。キーは credential-set の非表示プロンプトで入力する。
2. 価格と割当の原資料、正規化した terms と独立に確認した digest を準備する。register-pricing と register-allocation に渡す。下の $lease は承認する lease オブジェクトの JSON ファイル、$leaseId は同じ lease の UUID。排他キーの重なる B は A の解放後に取得する。

```powershell
eh register-pricing $journal --worker $worker --terms $pricingTerms --source $pricingSource --approved-digest $priceDigest
eh register-allocation $journal --worker $worker --terms $allocationTerms --source $allocationSource --approved-digest $allocationDigest
eh approval-preview $journal --phase 1 --allocation $lease
eh authorize-https $journal --worker $worker --phase 1 --allocation $lease --approved-digest $grantDigest
eh preflight $journal --worker $worker --phase 1
eh start $journal --worker $worker --through-phase 1
```

3. preflight はモデルへの送信を伴わない。固定の接続確認を別途行う場合は、ConnectionTest の用途・データと予算を承認し、`connection-test --phase 1 --operation-id UUID` を実行する。実行中は別端末の status で確認し、必要に応じ pause または stop を要求する。Paused と readyStopped、runIntent=false、観測・checkpoint の存在を確認する。
4. 発行元の完了資料を取得し、allocation-update で A を release する。B の割当・料金・経路・資格情報を確認し、上記手順で phase 2 を承認する。preflight 後の明示 resume が停止中の previewChange と applyChange を経て次の絶対目標まで進む。最終停止後は B も解放し、不要となった専用キーは credential-revoke で失効させる。
5. `artifacts JOURNAL` で各ページと checkpoint を再検証する。`events JOURNAL --phase N --output FILE` と `report JOURNAL --output FILE` で新規の報告ファイルを作る。materialsComplete、予定観測数、公開本文・記憶 job の入力と要約、外部台帳の保留・消費と G2 を確認する。

A の停止後の操作例。$releaseTerms に expectedRevision、action=release、externalDrained=true、発行元と一次資料の digest を含める。B も同じ手順で独立に準備し、A と異なる grant と lease を指定する。

```powershell
eh status $journal
eh artifacts $journal
eh budget-status $journal --worker $worker
eh allocation-status $journal --worker $worker --lease $leaseId
eh allocation-update $journal --worker $worker --terms $releaseTerms --source $drainSource --approved-digest $releaseDigest --operation-id $releaseOperation
```

B の登録・承認後に実行し、Completed と資料を確認したら B の drain 証拠で解放する。

```powershell
eh preflight $journal --worker $worker --phase 2
eh resume $journal --worker $worker
eh events $journal --phase 1 --output $phase1Events
eh events $journal --phase 2 --output $phase2Events
eh report $journal --output $report
```

## 異常終了・復元

- 資源喪失時は allocation-status を読み、外部処理の終了を発行元と照合する。usage-list で通信、結果、usage revision、予約額と保留額を調べる。確定した明細は usage-reconcile に原資料、条件、digest、operation ID を渡す。明細が得られない実行は保留する。使用量確定後も通信や結果が Unknown ならその事実を保持する。
- `usage-history` の旧新精算を照合する。操作途中で中断した場合は同じ operation ID と同じ資料で再開する。owner 喪失または失効の後は発行元の drain 確認と保留解決後に reconcile-release を実施する。
- 一時停止・安全な中断からは明示 resume を使う。Blocked は終端。過去の完全 checkpoint がある場合は `fork JOURNAL DEST --phase N --definition NEW_PLAN --worker EXE` で別試行を作り、復元先の https-configuration で資格情報が Empty であることを確認する。後続フェーズの専用キーを revision 0 から新規登録し、新しい承認と試行固有の利用権を取得してから resume する。外部の実験総額・保留は復元対象から独立する。

明細は承認した入力・出力数、現在の G2 revision、訂正理由、一次資料 digest を含む。保留額と実行 ID を確認してから照合する。

```powershell
eh usage-list $journal --worker $worker
eh usage-reconcile $journal --worker $worker --terms $usageTerms --source $providerStatement --approved-digest $usageDigest --operation-id $usageOperation
eh usage-history $journal --worker $worker --execution $executionId
eh budget-status $journal --worker $worker
```

## 将来の Go 移植

Python の実験進行・owner lock・パイプ・締切・承認・成果物検証を再実装する場合、JSON Lines v1、証拠の原バイト、正規化 digest、整数費用、UTC ミリ秒、外部 SQLite v8 のトランザクションと冪等性を維持する。G2 と PinnedTransport の最終制御は worker が担当し、評価・統計・報告は確認済み成果物を入力にできる。移植判断は2製品目への適用を検討する Phase 6 以降。

[操作仕様](CLI_REFERENCE.md) · [復旧契約](JOURNAL_AND_RECOVERY.md) · [検証記録](VERIFICATION.md)
