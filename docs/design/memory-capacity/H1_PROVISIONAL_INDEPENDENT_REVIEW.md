# H1暫定導入の独立レビュー

2026-12-13 JST。**判定は NO GO**。H1の決定的な選択規則と空のDBでの起動は確認した。計数済み予約および不参加住人の明示復旧にマージ阻害事項があり、通常のHTTPS臨時整理の成功を確認できていない。

- 対象はPR #149の `bd6e72a428e01fe4aaefacdc7030ed06f7991a9f`、実装基点は `44e8ec0823cef8a3ebf08f08ba8a038859a0582c`。
- 実装時の自己レビューと別の読取専用コンテキストで、選択・出力・会計側と、確定・来歴・復旧側をそれぞれ調べた。反例を基点との差分、現行呼び出し経路、再実行した試験で照合した。
- クリーンスタートを前提とし、旧形式の互換・移行品質は対象外。レビューでは製品コード、利用者DB、推論サーバー、研究PR #138を変更していない。実LLM通信は0件。

## 指摘と反例

### P1　H1の計数済み厳格予約が版検証で拒否される

H1のワイヤ版は `memory-ratings-h1-v1`。現行の計数証跡の検証はSummary用途に `summary-capacity-v1` しか許可しない。正規に計数済みで、入力数・予約上限・生成SHAが一致するH1ドラフトを計数済み予約経路へ渡しても、`StaleBudgetSnapshot` で生成予約前に拒否される。経路と条件を読み合わせた反例で、実プロバイダーへの送信はしていない。通常のNativeバッチは事後計上を選ぶため、今回の版不一致の影響は計数済み予約へ限定される。 [H1ペイロード構築](../../../crates/mederium-desktop/src/resource_payload.rs) · [計数済み予約の呼び出し](../../../crates/mederium-desktop/src/memory/resource.rs) · [版と計数証跡の照合](../../../crates/mederium-desktop/src/resource_ledger/metadata_count.rs)

修正案は正規のH1版をSummaryの許可対象に追加し、版以外の送信先・用途・凍結SHA・入力数・出力上限の検証を維持する。偽Responsesで計数、予約、送信意図、実ワイヤ、精算まで一貫して検証し、未知版とSHA不一致の拒否も確認する。

### P1　不参加の住人の再評価が利用量発生後に確定不能となる

記憶整理の失敗後に対象住人を場から外すと、復旧画面は同じ住人の「再評価」を引き続き提示する。停止中の復旧レビューと承認には現在の参加が必須でなく、再評価は `token_pressure=true` を設定する。ここで正常な評点と既知利用量が返った場合、確定時にR3再検査が参加中の場面だけを構築し、本人が見つからず仮ヘッドを取り消す。記憶は保全されるが、確定できない操作に利用量が発生する。参加解除から承認・確定まで辿った呼び出し経路の反例。 [参加設定](../../../crates/mederium-desktop/src/generation2/management.rs) · [明示復旧](../../../crates/mederium-desktop/src/memory/resource_recovery.rs) · [仮ヘッドの再検査](../../../crates/mederium-desktop/src/generation2.rs) · [復旧画面](../../../ui/src/ResourceRecovery.tsx)

修正案は通常の再評価と臨時文脈圧迫の発動理由を区別し、後者だけに現在の判断ワイヤ再検査を掛ける。参加が必要な仕様とする場合は、送信承認の前に参加が必要と表示して拒否する。場から外した住人の失敗ジョブを作り、フェイクで送信・精算・ヘッド・フロンティアの期待状態を検証する。

### P2　HTTPSの臨時整理成功fixtureが旧応答形式のまま

既定除外の `local_resource_tls_pressure_compresses_only_owned_memory_before_any_paid_decision` は基点でPASS、対象で `GateClosed`。現在のNativeはH1の候補配列を送るが、偽サーバーは `ownMemorySource` と自由記述要約を前提としている。試験の期待ヘッドも旧本文のまま。L0ジョブを先に作る別のTLS試験が通っても、H1版でのHTTPS臨時整理成功は確認できない。 [臨時整理TLS試験](../../../crates/mederium-desktop/src/memory/resource_runner.rs) · [偽TLSサーバー](../../../crates/mederium-desktop/tests/support/counted_tls_server.py)

修正案は正規のH1配列から全IDの評点を返すfixtureにし、臨時整理が収まる場合は次の判断送信の前に確定し、収まらない場合は既存記憶・未整理範囲・版を保全して次の判断を送らないことを検証する。

### P2　送信・計数前の上限判定に抜けがある

- 出力上限1のような正の設定と多数候補を許し、入力が文脈内なら全件の評点要求を送る。完全JSONが収まらないことを既知のモデル能力から証明できる構成でも、最小応答の検査がない。モデルを問わない文字数推定で可否を決めず、検証済みの下限で判定できる場合は送信前に停止する。 [ペイロード検査](../../../crates/mederium-desktop/src/memory/payload.rs) · [H1計画](../../../crates/mederium-desktop/src/memory/runner.rs)
- 一括計画が原イベント範囲を4,096件までしか受け付けない一方、H1は候補がターン単位でも原イベント範囲をすべて渡す。入力・文脈に収まる4,097個以上の短いイベントが対象なら、入力の適合判定後に計画が `InvalidInput` となり、公式計数を先に行う構成ではそこで余計な通信が生じ得る。計数前に同じ上限を明示するか、出典証跡を保ったままH1の計画単位を揃える。 [スナップショット](../../../crates/mederium-desktop/src/memory/snapshot.rs) · [範囲検査](../../../crates/mederium-desktop/src/memory/steps.rs)

## 研究一致・安全境界・再実行

- 374ターンの固定保存応答を明示実行。178候補から研究と同じ正準本文、3,993単位、SHA-256 `4a692293d6ed87706bfd6ca7096a3c2d7b02e0eb4a737ce01de18a3e9d34f0ba` を得た。SYSTEMは916バイト、SHA-256 `bc80e19a54dba0d0ac8f400aa2d6c0e3fe147c1828be2819fe98f1495914b413`。重要度降順、ID文字列昇順、空白・同点・桁境界・区切りとUTF-8丸め、収容不能候補のスキップの固定テストも通過した。
- 未知・欠落・重複ID、重複JSONキー、整数外、余計なフィールドを厳格に拒否し、評点から既存原文だけを選ぶ。打ち切り・部分採用に進まない。H1には自由記述要約の容量追加生成がなく、保持率や状態更新率による実行停止もない。
- 出典は対象住人の経験と、現在のH1ヘッドから選ぶ。新規素材は完了した対象範囲の公開・本人限定イベントに絞られ、判断・発話への長期投影は保持本文だけ。サイドカーのSHA、範囲、版、各出典に基づく読み取りと原子的確定を確認した。隔離SQLiteで3回の整理、忘却候補の非復活、再起動後の復元、R3解消不能時のロールバックと確定診断の非生成を再実行した。
- 予約・事後計上・送信意図・不正本文と精算の分離・Unknown・復旧・重複精算の既存回帰を再実行した。通常のH1事後計上について互換HTTPの両アダプターを通過した。すべての異常条件をH1版で独立通過とする根拠はなく、上記の計数予約・明示復旧・TLS圧迫を再検証する。
- Rustワークスペース506件PASS、失敗0、既定除外24件。UI単体53件、操作・レイアウト18件、Tauri IPC登録4件、Tauri起動契約3件、通常版・DEV版のWindowsデバッグビルドとフロントエンドビルド、通常・DEV・製品境界を再実行して通過。方式選択UIの追加は見つからなかった。
- 空のworktree専用設定で通常版デバッグを起動し、作成されたSQLiteを終了後に読取専用で確認した。スキーマ51、世界・住人・生成実行・H1確定・旧DB保留はすべて0件。試験で起動したアプリは終了した。実LLMを伴う観察開始は未実施。
- 既定除外24件中8件を個別実行し、6件通過、2件失敗。失敗は上記のTLS圧迫回帰と、旧TLSの欠測利用量復旧 `local_resource_tls_memory_recovery_uses_a_new_id_and_estimates_missing_usage`。後者は基点でも `AccountingReviewRequired` で同じ位置相当から失敗した。TLSの通常・記憶結果試験は既定スタックで停止し、8 MiBで再実行してPASS。残る16件は未実施。実707e、OS資格情報・環境の確認、周辺TLSなどを一括の合格に含めていない。
- 厳格Clippyは対象も基点も未通過。両者の実行で `execute_memory_traits_with_gateway` の引数数と、既存TLS以外のローカルHTTPfixtureにある定数のassertionの同じ2箇所を照合した。今回の新規指摘は見つからなかった。
- GitHub ActionsのDocumentationとProduct Foundationは手動無効化され、対象HEADのチェックは0件。**CIはNOT RUN**。

## マージ前に解決する事項

P1の2件を修正し、計数済み予約と場から外した住人の復旧にフェイクの再現試験を追加する。HTTPS臨時整理のH1応答fixtureを更新し、成功と保全停止の両方を通す。事前検査のP2は安全な停止条件と見積もり根拠を明文化し、少なくとも範囲上限は通信前に照合する。旧方式の欠測利用量fixtureは既存失敗として管理する。クリーンスタート用の移行機能や専用バックアップ機能はマージの必須条件に含めない。

## 付録 クリーンスタートの手順

1. 旧環境の「世界」「場」「住人の管理」で、必要な名前とWORLD・PLACE・SOUL本文を控える。登録済みのWORLDとSOULは閲覧専用欄から内容を確認できる。定義ZIPやMarkdownファイルの入出力は未実装。必要な定義を手動で控えられない場合は、退避前に止める。精算済み履歴が必要なら「利用実績と復旧」から期間を指定してCSVを出力する。 [入出力の実装状況](../EXPORT_FORMAT.md)
2. 観察を停止する。「利用実績と復旧」、保留ジョブ、世界のトークン予算を旧環境で確認する。利用確認待ち、未精算、予約、未確定ジョブを既存経路で解決する。通信中、Unknown、確認不能が残る場合はDBの退避を保留する。未送信と確定できるものだけ既存契約で終端する。停止表示に加え、アプリを終了し、`mederium.exe` のプロセスが残っていないことを確認する。
3. リリース通常版の標準DBは `%APPDATA%\dev.mederium.desktop\generation-2\mederium.db`。通常版の開発ビルドは `%APPDATA%\dev.mederium.development\worktrees\<ビルドID>\generation-2\mederium.db`。DEVインスペクター、研究、別のworktree、製品データ直下の旧世代DBは対象外。確定した対象の `generation-2` をディレクトリごと退避し、存在する `mederium.db-wal`、`mederium.db-shm`、`mederium.db-journal`、`mederium.lock` も同じ単位で保全する。ロックファイルの存在だけで実行中かどうかを判断しない。
4. H1版の通常アプリを起動する。必要な世界・場・住人を新規登録し、接続・資格情報・世界予算を設定し直す。必要な能力評価と場への招待を明示してから観察を開始する。旧環境の精算済み履歴、予算期間、累積・残量表示は新DBへ引き継がれない。旧DBを退避してもOSキーストアの資格情報の削除や外部APIの請求取消は起きない。

手順2まで確認済みのリリース通常版だけに使用するPowerShell例。対象を選ぶ利用開始時の操作。レビューでは参照先を一時フォルダーへ切り替え、合成のDB・WAL・SHM・journal・ロックの5ファイルが一緒に退避されることを確認した。実際の利用者DBでは実行していない。

```powershell
if (Get-Process -Name mederium -ErrorAction SilentlyContinue) {
    throw 'Mederiumを終了してから再確認してください。'
}
$root = Join-Path ([Environment]::GetFolderPath('ApplicationData')) 'dev.mederium.desktop'
$source = Join-Path $root 'generation-2'
$item = Get-Item -LiteralPath $source -ErrorAction Stop
if (!$item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
    !(Test-Path -LiteralPath (Join-Path $item.FullName 'mederium.db') -PathType Leaf)) {
    throw '確認済みの製品DBディレクトリではありません。'
}
$name = 'generation-2-before-h1-' + (Get-Date -Format 'yyyyMMdd-HHmmss')
Rename-Item -LiteralPath $item.FullName -NewName $name -ErrorAction Stop
Join-Path $root $name
```
