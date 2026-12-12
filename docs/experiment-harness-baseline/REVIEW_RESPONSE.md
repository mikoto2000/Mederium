# 最終受入レビュー F01〜F04 の対応

独立レビュー原本はローカルの `codex/experiment-phase3a-acceptance`、コミット `b325fcdfa7b422bb919aa3dff9bda8523c08b588` の `docs/experiment-harness-phase3a-review/`。対象は計画 #133 の `3257482` と実装 #134 の `443f40f`。元の試行・資料を読取り専用で再検査した。変更後の[停止・出典契約](CONTRACTS.md)と[ビルド手順](VERIFICATION.md)を併読する。

|指摘|Red|変更と検証|
|---|---|---|
|F01|発行元の障害後に呼ばれたNative操作はallocationStatusのみ。journalにはpauseが残った| `b37a537`。停止専用の台帳操作と予備の試行マーカーを追加。二つの独立台帳接続をoneshotで同期し、停止先行では予約0、予約先行では保留1・後続拒否・未決drain拒否を確認。再オープン、停止の再送、他試行、後着の署名済み観測、journal書込み拒否、台帳書込み失敗を検査した|
|F02|先頭・中央・末尾のExperienceをそれぞれ除外し、再計算したページを旧照合器に与えると成功| `19b8baf`。独立した凍結snapshotと確定アーカイブを根拠にmanifestを作成。ID・順序・重複・出典参照・両要約・本文・欠落・分割断片の改変を拒否。試験では正しいSHAを付け直したページを投入。元ファイルには書き込まない|
|F03|運転手順は前半開始時に各phaseのpreflightを指示。初回監視前のBは承認できない| [計画PR #133](https://github.com/mikoto2000/Mederium/pull/133) の `9c80175`。前半前にBの実行可能性を確認。250でAと監視を維持。500で停止、会計照合・保全・drain・A解放、B登録・初回監視・承認・preflight、明示resume内の切替を順に実施する|
|F04|T=172,800,000 msに対し、末尾の監視untilが172,860,000 msに達し上限検査に失敗| `1e3a3b4`。同じfixtureを48時間の注入時計と署名発行元で使用。60秒刻み2,880観測、299分間隔の9更新。最後の2観測のuntilをTに制限。Nativeで超過証拠拒否、T直前の監視・予約、TとT+1の予約拒否、T後のdrainを検証|

## 旧試行の再検査

試行 `fe2d7d36-8a99-4955-8eeb-8113560679e2`、定義 `53d1a20247949ca935d981e1d1a07a6ddfcfffa121eb40148e1bfd242aeda868`。レビューworktreeの `target/baseline-600-71btwr2a/run.sqlite` と検証済みのCP500・600を参照。旧形式の不足するイベントを原本へ追記せず、CP600から75個のsnapshot・確定結果を復元照合した。独立レビューの `audit_saved.py` と修正版reportの双方が成功した。

27観測・2 checkpoint、公開606件。250/500/600で累積24/60/75件、経験4,518・前要約72・採用後要約75。80ページ2,539,194バイト。G2と外部台帳は2,378要求／95,120トークンと一致。保留・超過0、両lease Released。CP500のSHAは `285296e10f1afec6293d039ae1687a3e8ee5b019a9cb31b110538fd4f95543e4`、CP600は `b87ccbbd4bdb2afaf3057b094bc240f33fa24c43d629dc19d7de2c6b55913928`。

再検査は `python -B -m scripts.tests.experiment_acceptance_recount <合成試行ディレクトリ> <trial UUID>`。元の試行を読み取り、経験1件を除外してファイルSHA・件数・カーソルを合わせた一時コピーでreportの拒否を確認する。本文を出力しない。

## 回帰と確認範囲

|試験|今回の結果|
|---|---|
|通常Rustワークスペース|Windows x64、`cargo test --offline --locked --workspace`、475成功、失敗0、既定ignore 22。C5を含めテストスレッドの `RUST_MIN_STACK=8388608`|
|実験DEV|`cargo test --offline --locked -p mederium-desktop --features experiment-dev --lib experiment`、32成功、失敗0。同じ8 MiBスタック。大容量404ページ、512予約枠、正常と異常の会計、Unknown・owner・復元を検査|
|Python・TLS|固定worker指定の `unittest discover -s scripts/tests -p 'test_experiment*.py'` は47件中45成功、明示実行の長時間2件をskip。それぞれ別プロセスで実行。用途別reasoning違反時の精算、ループバック、監視プロセスからNativeへの実際の停止通知、owner喪失・容量不足・モデル切替失敗を含む|
|1名の旧500＋100回帰|試行 `c2870a96-7dbb-4615-919e-81ec58d5d000`、649.912秒、正常600、24観測、2 checkpoint、確定25 job。969要求／38,760トークン、保留・超過0。CP500の復元子 `3f35b046-902c-4d9d-a0ac-03c78806c9a6`|
|製品境界・静的検査|通常のapp-shellをビルド。allocationStop、managed_monitor_stops、memorySourceManifestを含むマーカーを実験PEで確認し、通常PEから除外されることをバイト検索で確認。fmt・Python AST・製品境界・文書・差分検査に合格。Clippyは成功し、既存のneedless_borrow・too_many_arguments・type_complexityの3警告が残る|

固定点 `19b8bafe8d276dd7ed1d7c55fdde9351769bee60` のCargo.lock原バイトSHA-256は `fe54827d94db35a4505ca165150f2e17acebc44a4ed2750a7ef079a2b9b28606`。実装PR上のexperiment RustディレクトリのGit treeは `946597faa05ec46a385976010408d1a8eae4b4c5`、Python実行パッケージは `974780aa4df814d01aea6ffe7b09904d086d6885`。以降の変更はテスト、バイナリ境界の検査スクリプト、文書。3名試行は固定点にあった署名fixtureで起動した。後続のfixtureは初回lease発行がTまで1時間未満の場合にも上限を適用する。通常運転の発行時刻ではどちらも同じ期限を返す。

外部サービス用の未承認定義・modeだけ変更した定義を修正版CLIが拒否した。P3-D01〜D17を維持。D09はF04、D11・D12・D16はF01・F03、D14・D17はF02を再検査した。旧記憶の100経験、古い20%、相対目標50%、summary-v2は製品基線を継承。今回の差分は通常製品のルールや#132に適用していない。

Phase 3bで確認するのは、実素材の版・許諾と用途別送信範囲、両モデルの配備・権限・usage・課金上界、707eのHTTPS・証明書と記憶整理用非推論設定、独立発行元・署名鍵・共有資源・queue/in-flight、保存先の空き4 GiB・ACL・閲覧者・保持、担当者と期限である。65 USD・90Mトークン・5,000要求・48時間は設計上限。実利用許可は別途必要。今回の実LLM／有料API／実計数／実モデル一覧／実サービス接続は各0件。本番データ・設定・推論サーバーの変更は0件。

## 修正後の3名・600正常ターン

試行 `23e7a766-ca9b-4202-b1f6-06ef7491d794`、定義digest `660442205846ea946edba6445cd3f61bdc5e3d62f4aa69ac7b5c8fee73adff51`。固定worker・ownerで1,568.757秒。元の3名fixtureと同じ250→500→600を同一trialで完了した。実行前後のPEのSHAは一致。実サービス用の提案は未承認のまま。

|項目|独立照合結果|
|---|---|
|運転・観測|正常600（発話500、沈黙100）。初期1・定期24・モデル切替前後2の27観測。CP500で20境界×3名、CP600で24境界×3名の経験・長期記憶・可視性・使用量を照合。後半のSummaryのみnonReasoning|
|完全性|公開606・80ページ2,542,842バイト、確定jobは24→60→75。全75件で元snapshotを検査し、独立した75件のmanifestと、4,518経験・72前要約・75採用後要約を照合。既得jobは同じreceiptを再使用。正常reportは完全。自己整合する欠落ページの一時コピーでは `FrozenMemorySourceMismatch`・materialsComplete=false|
|復元・確定結果|CP500 16,932,864バイト・SHA `46c66661222d49f3e5dee9b633a6f3393149107055467b86a2a51fe3b38c23d4`。CP600 19,476,480バイト・SHA `20ee2fff3d567d23ec6834803149d93aba5c40084c6d48118eaa657c2f36c195`。共通のcompatibleBuildは `17ed1961bbd7e1694404f9a93055ddcee94a39c6e88c751686feeb6ba40bfbcd`|
|親・子の所有権|親ownerが運転中の復元試行は `IncompatibleSnapshot` で拒否された。親の正常終了・解放後に新規の子 `c3c1b6a4-830d-4303-b6e3-ff0f441d0c6d` をCP500から停止状態へ復元。60個のmanifestが残り、第1revisionの過去jobを再採取して本文・元集合を照合した|
|会計・終了|G2と外部台帳のexecution ID・利用量は全2,378件／95,120トークンで一致。仮想費用2,378単位、全保留・上限超過0、両lease Released|
|旧基線との差|両試行でターン・発話／沈黙・観測・job・経験・公開行・ページ・要求・利用量・解放の件数が一致。75件すべて20経験ターン・resource-summary-v2。新しい出典参照・イベントが増え、試行ID・時刻・DB／ページのSHAとバイト数は試行固有|

実装worktreeの `target/baseline-600-bs_8iidy/run.sqlite` が新試行のjournal。`target/acceptance-f01-f04-19b8baf/` に固定PE、baseline.log、legacy600.log、rust-workspace.log、rust-dev.log、python-head.log、clippy.log、legacy-recount.json、recount.jsonと復元子のjournalを保存した。Gitには合成試行の本文・DB・基盤の資格情報を含めていない。

## 受入判断

F01・F02・F03・F04、P3-D01〜D17との整合、旧Baselineの再現、Phase 3aの技術的受入は **PASS**。両PRはそれぞれ再レビューへ **GO**。推奨順序は計画 #133、実装 #134。Phase 3bはレビュー・担当者の準備承認を条件に **CONDITIONAL GO**、Phase 3cは **NOT READY**。この修正範囲で追加実装の保留はない。
