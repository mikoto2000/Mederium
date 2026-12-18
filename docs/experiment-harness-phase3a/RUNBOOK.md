# Phase 3b・3c 運用手順（次回用）

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

追加実装を使用する際は[確定条件用の具体手順](BASELINE_RUNBOOK.md)とあわせて実施する。下記の手動監視は基線の操作記録。

この手順は承認後の Windows x64 専用実験アカウント用。現在の proposal は利用できない。3b の準備許可と、3c の外部送信・開始許可を記録する。計画 PR のレビューはこれらの代用にならない。

## 3b — ファイル・承認・事前検査

1. [阻害事項](BLOCKERS.md)と[P3-D01〜17](DECISIONS_REQUIRED.md)を解決。固定 checkout の HEAD、worker の SHA-256・feature・ビルド環境を記録する。C 対応の別ビルドを使う場合は差分を審査して P3-D01 を更新する。
2. 承認済みの定義のみから `setup.definitions={world,place,agents}` を作る。新規 UUID・revision 0、worldId一致、agentのmodelProfileId/iconDataUrl=null、空DBを使用。元版と3人それぞれの由来を私有の manifest に保持。3a の注記フィールドは実行用 setup にコピーしない。
3. `plan.json` に version 1、mode=https、setup の definitions / definitionsDigest / approvalRef / httpsSettings と baselineEvidence=1、専用 worldTokenLimit と順序付き2モデル、操作 phases 250・500・600 を指定。各 model は connectionId/profileId/model/route/authMode/contextLimit/maxOutputTokens/inputMethod/routePolicy。routePolicy に実IP:port一覧、必要に応じ interface・公開 CA。モデル名・hash・経路は証拠から取得。各区間固有の grant ID、前半2区間共通の lease A と後半の lease B、版、UTC ms範囲、experimentLimit/trialLimit/ceiling、maxWireBytes、maxOutputTokens、purposes、data、pricing、resource、routeRevision、credentialRevision を凍結。250と500は同じプロフィール、600だけに change（全員の agentIds、connectionId、profileId、approvalRef=区間3のhttpsGrant.id）。capture.approvalRef は本文採取許可を指定。既存CLIが受理する evaluation は public/memory/turns、retention は local-private。保管日数や詳細採点・製品版は digest 付き外部 manifest に結び付ける。
4. private ルートに plan.json、定義出典・採取許可、pricing-{A,B}.json と出所原文、A・Bそれぞれの lease.json、allocation-terms.json と発行証拠、運転manifest、各操作ID/承認digestの台帳を準備。lease の trial は init が発行した実 UUID を記入する。凍結済み plan の lease ID と一致を確認。価格 terms は issuer/adapter/experiment/route/model/maxOutputTokens/pricing と inputLimitEnforced/totalOutputLimitEnforced/allChargesIncluded。原資料はUTF-8最大256 KiB、terms は32 KiB。割当 terms は issuer/route/lease/nonCooperativeExcluded。lease の allocationProofSha256 は原資料の原バイトから計算する。[参照fixture（合成値）](../../scripts/tests/test_experiment_https.py)
5. terms の小文字 SHA-256 は UTF-8・Unicodeキー順・空白なし・配列順維持の正規JSON。原資料の hash とは別に運用者が内容を照合する。モデル・用途・許可入力・価格・単位・認証版・最大額・送信期間・採取保管範囲を承認記録に束縛。原文/キーを Git・端末ログに出力しない。

以下は private ディレクトリの承認済みファイル・UUIDを変数に設定して実行する例。各 CLI は終了コードと1行 JSON の両方を確認し、失敗時に後続へ進まない。$j は新規 journal の絶対パス、$w は実 worker。$n は区間番号1/2/3。

```powershell
git rev-parse HEAD
cargo build --locked -p mederium-desktop --release --features experiment-dev --bin mederium-experiment-dev
$w = (Resolve-Path target/release/mederium-experiment-dev.exe).Path
Get-FileHash -Algorithm SHA256 -LiteralPath $w
function eh { python -B -m scripts.experiment_harness @args }
eh validate $plan
eh init $plan $j
eh prepare $j --worker $w
eh https-configuration $j --worker $w --profile $profile
eh approve-route $j --worker $w --profile $profile
eh credential-set $j --worker $w --profile $profile --revision $currentRevision --operation-id $credentialOp
eh https-configuration $j --worker $w --profile $profile
```

prepare は送信なし。approve-route は明示許可したOS経路観測。専用 bearer のときだけ非表示入力で credential-set、認証なしなら credentialRevision=null。版が違えば停止。上記プロフィール準備は両経路で必要。承認前に通常アカウントから鍵を流用しない。

```powershell
eh register-pricing $j --worker $w --terms $priceTerms --source $priceSource --approved-digest $priceDigest
eh register-allocation $j --worker $w --terms $allocationTerms --source $allocationSource --approved-digest $allocationDigest
# 独立した監視プロセスを起動する。Aのthrough-phaseは2、Bは3。
# 別端末: eh monitor-allocation $j --worker $w --lease $leaseId --inbox $issuerResponses --outbox $issuerRequests --through-phase $lastPhase
eh allocation-status $j --worker $w --lease $leaseId
# Activeと初回署名済みcurrent観測の時刻・有効期限・revisionを確認して続ける。
eh approval-preview $j --phase $n --allocation $lease
eh authorize-https $j --worker $w --phase $n --allocation $lease --approved-digest $reviewedGrantDigest
eh preflight $j --worker $w --phase $n
```

料金登録・割当はA・Bごとに行う。register-allocation の直後に独立監視を開始し、allocation-status で署名済み初回観測の有効性を確認してから区間別許可を登録する。前半開始時はAの区間1・2を扱い、Bの運転用操作は500停止・A解放後に行う。priceDigest 等は独立照合済みの値。preview の返値を無審査で渡さない。オフライン preflight の ready、料金/利用権/資源監視と残額、出力先ACL・空き、予定表・当番を確認。別に固定入力の送信許可・専用枠・データ fixedConnectionTest・対応 purpose がある場合に限り `eh connection-test $j --worker $w --phase $n --operation-id $testOp`。事後 usage と残り枠を再確認。利用者が開始可否を決める。

## 3c — 独立運転・切替・終了

専用 Windows セッションの常駐端末または承認済みのジョブ管理下で Python owner と継承 pipe の worker を動かし、スリープ/ログオフ/ホスト更新予定を事前確認。private 作業ディレクトリ、worker、journal と終了コードを永続記録する。チャットに所有権・監視更新を依存させない。クラッシュ時の管理サービスによる自動再起動・自動 resume は無効。発行元の監視更新が別途必要。profile は Debug で既定ON、Release で既定OFF。開始プロセスの `MEDERIUM_PROFILE=0` で無効化し、`1` で有効化できる。

```powershell
eh start $j --worker $w --through-phase 1
```

上のコマンドは250まで待つ。別端末から次の読み取りと利用権操作が可能。`eh status $j` は最後に保存した worker 状態。正確な budget-status/usage-list は owner ロックを取るため区間停止後に行う。更新の時刻・目的・expectedRevision・sourceSha256 を含む event.json と issuer 証拠を毎回用意する。

```powershell
eh status $j
eh allocation-status $j --worker $w --lease $leaseId
eh allocation-update $j --worker $w --terms $eventTerms --source $eventSource --approved-digest $eventDigest --operation-id $eventOp
```

- 更新は action=observe（現在/欠損と観測期限）、renew（新 validUntilMs）。有効中・現 revision でのみ。有効期限前に間に合わなければ pause を要求。停止後の発送済み処理・holdは別途確認。
- **250** で Paused/PhaseBoundary、readyStopped、runIntent=false、観測10件・event を確認。停止中に `eh artifacts $j`、`eh budget-status $j --worker $w`。Aの監視と利用権を継続し、同じモデル・同じ設定・同一試行で区間2の承認とpreflightを照合し、`eh resume $j --worker $w --through-phase 2`。250でも本文の差分を採取する。完全checkpointは500・600で取得する。
- **500** で Paused/PhaseBoundary、累積観測20、500の完全 checkpoint、公開と全確定jobのページ/省略/完全性・残容量を確認、原本保護。区間2を drain・release。区間3のローカル経路・証明書・課金・競合・有効時間を再照合、Bの割当登録・独立監視開始・署名済み初回観測・登録料金照合・preview・authorize・preflightの順に実施。当番と利用者が切替続行を確認する。
- `eh resume $j --worker $w --through-phase 3` が停止中の observeCurrent→previewChange→applyChange→observeCurrent の照合後に追加100へ進む。CLIに独立した apply コマンドはない。500 checkpoint から fork せず同一trialを使用する。
- **600** で Completed・正常600、予定24、比較2、両checkpoint、watermark、公開/整理/job 状態、実行時刻・人間介入を検査。下記で全生成/計数の精算・G2・明細の出典を照合。区間3の drain を確認し明示 release、不要な専用資格情報を `eh credential-revoke $j --worker $w --profile $profile --revision $currentRevision --operation-id $revokeOp` で失効。原本・manifest・hash・保持期限を記録して終了。

```powershell
eh status $j
eh artifacts $j
eh events $j --phase 1 --output $events250
eh events $j --phase 2 --output $events500
eh events $j --phase 3 --output $events600
eh budget-status $j --worker $w
eh usage-list $j --worker $w --all
eh report $j --output $report
```

出力先は新規ファイル。usage-list は next があれば --after で全頁。試行外の予算は復元対象外。技術的な完了と、すべての意味評価ができる状態をそれぞれ記録する。

## 異常時

|事象|即時処理・保全|再開判断|
|---|---|---|
|OpenAI の拒否/429/通信失敗、707e timeout/反復、記憶整理失敗|stop-first。turn/job/execution、通信・結果・usage・G2・外部holdを独立記録。元head/対象経験を保全し、サーバーの完了まで確認|同一推論の再送なし。成功済み step は保持。Blocked は終端。新規試行/新ID・新予約が必要な場合は別承認|
|usage片側欠落/Unknown、上限違反|外部最大予約を held、明細・原資料を取得。usage-list/history で revision を比較し、上界超過は新規送信を停止|停止時のみ usage-reconcile。provider-statement、g2-settlement、耐久的未送信証拠に限る g2-unsent。通信/結果の Unknown は精算後も保全|
|残予算不足/期限切れ|最終 dispatch 拒否。累積額・保留・期限と残ターンを出力|自動増額/延命なし。利用許可を付け替えて進めない。再計画の判断は利用者|
|資源失効/監視欠損/owner喪失|pause/新規予約拒否。allocation-status、revoke/owner-lost、対象処理の外部drain・未決予約を照合|issuer が条件を再確認。失効後は renew せず証拠付き reconcile-release、新しい有効な割当・試行の要否を判断|
|worker/Python異常終了、停電|二重 owner を避け、journal intent/accepted/receipt と worker の耐久操作・epoch、資源状態を照合。同一管理操作は同じID・同じ入力|安全な Paused/Interrupted 等で G2/台帳/許可が整合した場合だけ手動 resume。Running 残留は既存回復手順で照合。Blocked/Stopped/Completedへの resume は不可|
|必須観測欠落、ページ・本文・DB・ディスク上限|停止し存在する原本とエラー、omitted/sourceComplete を保存。欠測を補作せず技術評価に反映|削除・値切詰めによる継続なし。全件必須なら再設計、障害復旧に限り検証済み checkpoint から別試行を検討|

```powershell
eh pause $j
eh usage-list $j --worker $w
eh usage-history $j --worker $w --execution $execId
eh usage-reconcile $j --worker $w --terms $usageTerms --source $providerStatement --approved-digest $usageDigest --operation-id $usageOp
eh allocation-update $j --worker $w --terms $drainTerms --source $drainSource --approved-digest $drainDigest --operation-id $drainOp
```

pause は進行時のみ、会計操作は安全停止後。終了要求は `eh stop $j`。照合不能なら未完了として終了。500 checkpoint がある場合の復旧例は `eh fork $j $newJournal --phase 2 --worker $w --definition $newPlan`。元試行の履歴と保留を維持し、新trial・固有許可・資源・専用資格情報を新規登録。[復旧正本](../experiment-harness-phase2/JOURNAL_AND_RECOVERY.md)・[CLI](../experiment-harness-phase2/CLI_REFERENCE.md)
