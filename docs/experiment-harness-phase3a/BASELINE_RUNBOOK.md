# Baseline の承認と運転

設計 ID は `mederium-old-memory-600-v1`。実験開始判定は **NOT READY**。以下は将来の運転者・資源管理者の手順である。計画 PR のマージやレビューを課金・送信の許可に転用しない。製品基線は `d919e7740997135b3b6f77bb6822d9ea05bcd9c0`。実装とビルド証跡は [#134](https://github.com/mikoto2000/Mederium/pull/134)、原版と5つの定義ハッシュは[定義表](EXPERIMENT_PLAN.md)、評価窓と採点は[評価計画](EVALUATION_PLAN.md)を使う。

## 3b の署名欄

|担当|確認して私有 manifest に記録する内容|不足時|
|---|---|---|
|素材・評価担当|いつもの日常 rev2、ラウンジ rev2、リゼ rev7・アンジュ rev4・戌亥 rev4。固定SHAを照合し静的テーマ、再利用と用途別の送信先・項目を承認。新規登録で空の履歴・記憶と初期持続力評価を確認|素材・送信承認待ち|
|モデル・経路管理者|両固定モデルの project/配備、Responses 契約・usage・最大入出力、707e Summary の非推論能力版と書証SHA、TLS CA/SAN、固定IP:portとupstream、資格情報revision、実接続確認を許す範囲・回数|前半の開始も保留|
|利用者・会計担当|非割引の上界、税込等の対象、計数・検索等の追加料金の有無、1回上界・実験と試行の上限、保留額、絶対開始・終了UTC ms。代替モデルには新しい見積もり・定義・承認|金銭許可なし|
|資源発行元|物理GPUまたはprojectの資源キー、共有可能な競合、既存ベンチ参加者、queue・in-flight・GPU/メモリまたはrate limitなど取得可能な情報、失効・外部終了の証拠、署名鍵の所有者と発行サービス、当番と連絡手段|有効な監視・割当なし|
|保管・復旧担当|専用ローカル領域・空き4 GiB以上・ACL・暗号化、同期除外、閲覧者・90日後の保持判断、退避先、500/600の復元手順、異常時の応答者・明示resume権限|採取・復旧承認待ち|

各欄には確認者、根拠資料の版・digest、対象試行、対象モデル・経路、UTC時刻と有効期限を付ける。最後に二つのコードSHA、worker実体SHA、初期化DTO・実行定義・料金・資源許可のdigestを列挙し、canonical JSONのSHA-256を実行条件IDにする。Candidateでも同じ出典・投影・観測境界を照合する。

## 実験専用ビルドと設定

1. #134 のレビュー済みコードSHAから別 checkout を作り、`cargo build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev`。Windows x64で `Get-FileHash -Algorithm SHA256` を使用し、実際に配備するファイルを固定する。
   F01〜F04再検証用のRust・Pythonソースは `19b8bafe8d276dd7ed1d7c55fdde9351769bee60`、隔離workerのSHA-256は `2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d`。3bでは配備物、Python ownerのコミット、最終定義digestをひと組として固定する。提案JSONの `testedWorkerSha256` は照合用で、`approvedWorkerSha256` は未設定。
2. [既存の承認CLI](RUNBOOK.md)に従い私有の `plan.json` を作る。`setup.baselineEvidence=1` を含める。Phase 1・2・3の対象は250、500、600。全区間に25刻みのobserveAtと本文許諾を登録し、後の二つだけにcheckpoint。D13の送信許可とD14のローカル採取許可を個別に照合。同じ許諾下で過去の確定jobを参照する場合は同じcapture.approvalRefを使う。
3. 各HTTPSモデルに `capability` を設定する。前半は api=OpenAIResponses、後半は CompatibleResponses。revision=1、evidenceSha256を根拠原本から算出。後半は support=responsesNone、summary=nonReasoning、decision/utterance=default。前半全用途default。互換経路のinputMethod=Unavailable。価格資料adapterも各api種別と一致させる。probeやモデル一覧を暗黙に許可しない。
4. 各 grant の `issuerPublicKey` に独立発行元のEd25519公開鍵（標準Base64）を固定する。全区間で allowMonitoringGap=false。allocation-terms の `managed` に同じ issuerPublicKey、startMs、deadlineMs、limit（cost=65000000・tokens=90000000・requests=5000、USD 10⁻⁶単位）を入れる。初回leaseのobservation=null、発行時から最長6時間。期限を開始+48h以内に固定する。同一共有資源・経路の前半2区間は同一leaseを参照できる。Phase 3b の定義確定時に残り時間・予算を再照合する。
5. 署名するサービスは運転者とは別の管理主体・OS権限で運用する。運転者は公開鍵と受信箱の読み取り権、依頼箱への書込み権のみ持つ。管理者が署名用秘密鍵・原監視系・割当登録権と評価基準を管理する。実験アカウントから発行元の設定・鍵・証拠を変更できれば開始不可。実監視アダプター、TLS環境、OS権限の現地確認は未実施。

## 独立監視の起動と終了

下記は承認済みの私有ファイルと変数を用意した後のコマンド。各段階で終了コードとreceiptを確認する。実材料や署名秘密鍵をCLI引数に渡さない。

~~~powershell
python -B -m scripts.experiment_harness validate $plan
python -B -m scripts.experiment_harness init $plan $journal
python -B -m scripts.experiment_harness prepare $journal --worker $worker
python -B -m scripts.experiment_harness register-allocation $journal --worker $worker --terms $allocationTerms --source $allocationProof --approved-digest $allocationDigest
python -B -m scripts.experiment_harness monitor-allocation $journal --worker $worker --lease $leaseA --inbox $issuerResponses --outbox $issuerRequests --through-phase 2
~~~

最後のコマンドは独立した専用プロセスで動かす。発行元との交換契約は [実装PR](https://github.com/mikoto2000/Mederium/pull/134)。最初の有効な観測・lease revisionを `allocation-status` で確認し、専用資格情報・経路・価格資料を登録、区間1・2のgrantを個別に承認し、Aについて両区間のpreflightを行う。前半開始前に、Bの配備・利用権限、HTTPS経路、非推論能力の証拠、価格と課金上界、割当・監視の提供可能性、運用責任者、切替不能時の停止条件を確認する。実サービスの確認にはPhase 3bでの明示承認が必要。Bの運転用割当と初回観測は500停止後に取得する。

~~~powershell
python -B -m scripts.experiment_harness start $journal --worker $worker --through-phase 1
python -B -m scripts.experiment_harness resume $journal --worker $worker --through-phase 2
python -B -m scripts.experiment_harness artifacts $journal
python -B -m scripts.experiment_harness budget-status $journal --worker $worker
~~~

上記の start と resume を夜間実行するサービスは、各CLIの終了コード0、出力JSONのstate=Paused・stopReason=PhaseBoundary・progress=250または500、事前登録したtrialIdを順に照合する。どれかが異なる場合は後続コマンドを実行せず担当者に停止状態を引き継ぐ。サービス再起動時にstartやresumeを無条件で再送しない。

250ではPhaseBoundary・同じ試行ID・継続する元気／記憶・予算と差分採取の完全性を確認する。lease Aと独立監視は維持する。あらかじめ承認した運転サービスは正常なPhaseBoundaryと完全な必須資料、現行の予算・監視条件を確認した場合にだけ予定された次の操作へ進める。500ではReadyStopped・runIntent=falseとG2・外部台帳の使用量・保留を照合し、完全checkpointとイベント・job本文を保全。Aの監視終了後、発行元のqueue=0、inFlight=0、最終executionとdrain時刻の証拠で `allocation-update` のreleaseを実行。外部処理やUnknownが残る場合は保留する。

AのReleased受領後、Bの証拠で `register-allocation` を行い、lease Bを対象に `monitor-allocation --through-phase 3` を起動する。`allocation-status` で初回の有効な署名済み観測を確認してから、Bの経路・価格・権限・残余期限と利用許可を照合する。区間3の `approval-preview`、`authorize-https`、`preflight` を順に行う。readyを確認した運転者の明示 `resume` が、同じ停止試行で切替前観測・previewChange・applyChange・切替後観測を実施して追加100ターンに進む。600で完全checkpoint、全24境界と初期・切替、本文範囲・revision・G2・外部台帳を照合し、同様にBをdrain・releaseする。

~~~powershell
python -B -m scripts.experiment_harness resume $journal --worker $worker
python -B -m scripts.experiment_harness artifacts $journal
python -B -m scripts.experiment_harness report $journal --output $freshReport
~~~

失効・未観測・署名不一致・発行拒否・owner喪失・競合超過では、monitorが試行の停止マーカーを作成し、外部資源台帳にallocationStopを通知する。allocation-statusのmonitorStopReasonを保存し、進行中の操作にはpauseを要求する。NativeStopUnconfirmedまたはStopPersistenceUnconfirmedは担当者に引き継ぎ、停止確定と未解決予約の照合を優先する。監視プロセスだけが終了しても観測は180秒以内に失効する。発行元との復旧、Unknown調停、未取得範囲の確認、再開の明示承認を経て新たな運転条件を準備する。停止ラッチを削除する運用は認めない。再取得は保存済み operation ID・cursor・digest で行い、同じ生成executionを再送しない。公開本文や記憶品質の評価は Phase 3d で行う。
