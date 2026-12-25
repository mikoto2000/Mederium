# 基本設計: ZIP形式・復元

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。将来G2 fullは固定stamina/energy/kind/usage/Unknown/guardと本文・元記憶を新規復元データに保持、Paused。definitionsは新Pending住人。旧世代archive互換実装はしない。秘密を含めない。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

状態: 2026-11-28 外部レビュー修正版。関連R01/R09/R10/NFR01、M-04/M-05。形式名mederium-archive、formatVersion=2（活動・金銭分離を反映した計画。ZIP入出力の製品実装・配布データはまだない）。DB schemaVersionとarchive versionは独立。SQLiteは実行時正本、ZIPは論理可搬形式でDBファイル/DDL/rowid/Tauri pathを含めない。

## 独立テキストとメタデータ

定義は通常のテキストエディターで開ける独立ファイルとする。WORLD・PLACE・SOULは自由記述のUTF-8テキストで、Markdown記法は任意。ファイルの参照・ハッシュ・リビジョンはメタデータと照合する。[ADR0011](../adr/0011-portable-markdown-archive.md)に比較と理由を記録。

```text
manifest.json
WORLD.txt
world-settings.json
places/<uuid>/PLACE.txt
places/<uuid>/place-settings.json
agents/<uuid>/SOUL.txt
agents/<uuid>/agent-settings.json
agents/<uuid>/MEMORY.md                 # full、active summaryがある場合だけ
history/turns.jsonl, turn-agents.jsonl, events.jsonl, experiences.jsonl, memberships.jsonl
revisions/index.jsonl
revisions/<owner-type>/<uuid>/<revision>.txt
memory/summaries.jsonl, heads.jsonl, jobs.jsonl, steps.jsonl
memory/bodies/<summary-uuid>.md         # active以外の確定/中間要約
accounting/accounts.jsonl, periods.jsonl, executions.jsonl, usage.jsonl, reservations.jsonl, prices.jsonl
connections.json, model-profiles.jsonl
```

WORLD/PLACE/SOULの現在本文は所定の .txt ファイルを唯一の本文正本とし、settingsはID/revision/markdownPath/hash等のmetadataだけ。過去revisionはrevisions/indexと .txt ファイルに保持し、現在revisionの重複本文を作らない。summary metadataも本文を重複保存せずbodyPathで参照。active summaryの本文はMEMORY.md、履歴/成功済みstagingはmemory/bodiesへ保存し、head/previous/range/execution参照を維持する。MEMORY.mdは編集用の記憶入力ではなく閲覧用、full編集後の無条件head置換は不可。

fullは確定履歴、個別経験/記憶、過去定義、会計全状態、成功済み要約step/coverageとMissing段階を含む。socket/実行可能task/資格情報/未適用pending commandは含めず、未完turnはinterrupted snapshotとする。definitionsは現在WORLD/PLACE/SOULと設定のみ、記憶/履歴/実績/旧grantはなし。model能力は出典を保持しても取込後再検証、接続は再認証/送信先確認。

## manifestと検証

必須: format/formatVersion/archiveId/sourceInstallationId/createdAt/appVersion/schemaVersion/mode、files[]のpath/bytes/sha256/recordCount（本文ファイルはnull）、counts、containsSecrets=false。定義・記憶の本文ファイルはUTF-8で厳密にデコード、byte hashは改行も含めそのまま計算。UUID/版/整数/金額10進文字列/参照/visibilityをschema検証。hashは破損検知で真正性の証明ではない。

fullは全hash/件数/FK/revision/step coverage/1turn最大1発話/口座projectionを一致検証し、一件でも不正なら拒否。definitionsを手動編集した場合は新しい定義として再取込する手順を使う。通常ZIP取込のhash不一致を黙認せず「編集した定義を新規取込」で本文/metadataを再検証し、旧archiveId/receiptを流用せず新しいID/revisionとmanifestを生成する。fullでこの編集モードは使えない。

単独WORLD.txt/PLACE.txt/SOUL.txtはM01/M02/M04の「定義を読み込む」でユーザー選択→UTF-8/サイズ/preview→対象への明示保存とする。ファイル名から任意path/所属/予算/接続を推測せず、front matterも実行しない。単独MEMORY.mdの取込はMVP非提供。ZIP内の定義編集でも新規推論/自動モデル変更/記憶編集はしない。

上限候補: 圧縮256 MiB、展開合計1 GiB、各entry128 MiB、4096 entries（独立テキストファイルの増加を考慮し旧1024案から変更）、比100、JSONL一行2 MiB、100万records。stream実測で制限し、P5大規模検証で確定。動的pathは検証済みUUID/整数revisionと列挙したpatternだけ。絶対/UNC/drive/..、backslash、非正規化path、symlink/hardlink、大小文字衝突/重複、暗号化ZIP、未宣言/未知entryを拒否。任意pathへ展開しない。

キー/credential_ref/OS保管名/OAuth code-verifier-token/storage資格情報/署名付きURL/raw response/プロンプトログをallowlistから除く。本文へ利用者自身が書いた機密は自動除去できずD08で確認する。ファイル選択とcodecを分離し、将来File APIでも同じ論理契約を使う。

## 復元と実行許可を分離（M-04）

1. ローカルの新規送信を停止し送信済み終了/Unknown確定まで保存、既存DBは保持したままstaging全検証。不明課金があること自体は拒否理由にしない。
2. D07で世界/記憶/会計未解決/再認証/残高非復元を表示し、digestと対象revisionを確認。整合backup成功後に一transactionで世界・会計参照・receiptを取込む。
3. 復元は必ずPaused、未解決会計ありはAccountingReviewRequiredガードを付ける。通常は公開履歴/復旧metadata閲覧が可能、記憶本文はDEVのみ、開始/再開と推論は拒否する。Unknownを根拠付き解決するまで自動稼働/新規実行なし、結果Missingは管理復旧可能。
4. 同じarchiveId+digestは二重取込拒否、同ID/digest違いも通常fullでは拒否。world/agent ID衝突は内部map、会計は(origin installation,execution,account)で重複排除し、古いreceipt/精算行を消さない。

同一installationで既存会計があれば現在の実績/hold/訂正revisionを優先し、古いarchiveのgrantや未解決状態で巻戻さない。archiveにしかないorigin実績/holdはappendして残量へ反映する。片方が新しいと証明できない矛盾は両根拠を隔離し、厳しい方の負債を保持、照合前は再開不可。

別installation/未知originは、履歴会計を参照と未解決負債として保持し、活動用accountのgrant=0、旧残高を使わない。現在のapp/world予算と同単位の旧Unknownは**0 grantへ減算して活動不能にするのではなく**復元会計guardで開始を止める。根拠付き照合で解決後、再認証/送信先確認/新しい本人容量・予算/全体予算を明示設定して新accountを開く。履歴の実績を新accountへ二重消費せず、元の請求と新予算は別と説明する。端末間の合算上限/旧端末停止を保証しない。

世界の置換/初期化でも既存app台帳は独立保持し、Unknownを削除しない。exportは整合snapshotから一時ZIP→検証→選択先へatomic rename、未完成品を完成扱いしない。将来同期protocol/分散lease/ライブ再開はMVP外。

archiveのsourceInstallationIdは署名された本人証明でない。取込データだけを根拠に既存消費/holdを減額する訂正や追加grantを承認せず、既存台帳への減額はM07の独立した根拠付き照合が必要。同originの偽装/古いarchiveでも現在の義務を削除できない。

第2回レビュー補足: 復元guardはPaused専用でなくapp/world/account scopeで永続。Stoppedや再起動でも保持し、start/resume/ConnectionTest/新ID要約の全送信を拒否する。archiveのguardを捨てず現行blockerと和集合にし、根拠付き照合CASでのみ解除する。

## v0.6 拡張候補と通常版の閲覧制限

非公開化により、上記「記憶閲覧」はDEVまたは利用者の外部調査に限定する。通常版full復元は公開履歴と会計/復旧metadataを閲覧可能、記憶本文の通常画面/IPC読出し不可。MEMORY保持・復旧・Unknown guardは維持し、記憶をZIPから除いて復元不能にする要求ではない。

definitionsはbinding intent（inherit/custom）と任意seedを追加する候補。ただし開始後のactive memoryをseedへ複製しない。fullはintentと実効設定snapshot/revisions/lock/head/会計を保持。app default snapshotは参照用、別installationのdefault/接続先を無断上書きしない。同じ接続ID文字列でも認証/宛先の同一性は保証せず明示再対応付けする。未解決inherit/defaultなし/非互換はdraft/Paused・実行不可、勝手にeffective値をcustomへ切替えない。

既存v1記録はcustom、lock証拠あり/不明はlockedとして読む候補。追加必須fieldを導入する際はarchive formatVersionを2へ上げ旧版→明示変換、未知major拒否。DB版と独立。未配布設計なので確定version/移行fixtureはP5で決める。認証秘密/OS store参照/trace全文は通常ZIPに含めない。importで推論/自動test/残高復活/Unknown解除なし、同installation非巻戻し/別installation grant0を継承。


## formatVersion2の活動・金銭分離（計画改訂）

R22/ADR0015。fullはmoney policy、条件revision付き確認、fee facts（source/nullable nanoUSD/reason）、connection method evidence、catchup/原予約参照を含める。definitionsにはRequests/Tokensの新規テンプレートのみ。旧Moneyは互換migration用に識別し新方式への明示設定を要求する。秘密・credential reference・HTTP生レスポンスは含めない。

旧v1 fullは既存金銭保護をProtectedとして維持し、既存Money活動とUnknownを変換/解放しない。旧v1 definitionsからMoneyを新規利用できる状態にはせず再設定を要求する。別installationは金額上限なし確認を再承認、活動量/残高/金銭保護を無断再付与しない。曖昧な料金はUnknown、未知majorは拒否。同installation復元で古い実績/hold/fee revisionへ巻き戻さない。

現在の製品はSQLite schema36の移行までを実装し、ZIP import/exportは引き続きP5の未実装。したがって今回ZIPの実装済み往復や旧archive復元成功は報告しない。計画上の受け入れはAC52、実装時は新旧full/definitions fixtureで検証する。


## R26 アイコンの可搬性（計画）

将来のdefinitions/full ZIPは住人のoptionalアイコンを安全なPNG資産として扱い、画像バイト上限・画素上限・相対パス・重複/ZIP爆弾検査を必要とする。元ファイルのパス/ファイル名/EXIFや外部URLは含めない。現在はAgentDtoのローカル保存のみを実装し、ZIP import/exportはP5未実装のまま。今回の画像登録をZIP往復の実績に数えない。


## AODの行動状態の入出力案（P5未実装）

公開行動を採用した場合のfullは確定状態と公開履歴/参照を保持してPaused・last observedで復元する案。definitionsは一時的な現在値を含めず初期unknownを推奨する。旧archiveで行動がなければ捏造しない。異なる場所/在席/旧revision/会計や記憶の非巻戻しを検証する必要がある。秘密/内部推論/資格情報は従来どおり除外。[設計](AMBIENT_OBSERVATION_DESIGN.md)。設計資料を追加しただけでZIPの製品往復成功とはしない。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


## IMP-044による取込先の制約

[登録済み定義契約](IMMUTABLE_DEFINITIONS.md)を優先する。単独WORLD/SOUL/definitionsの編集取込は新規世界データ/住人のdraftへ限定し、既存本文へ明示保存して上書きする旧記述を置換する。fullは保存定義を新規復元データとして保持する。既存IDのSOUL上書き・full本文差替えモードは設けない。現在、ファイル取込/ZIP製品ランタイムは未実装。

## 容量ベースの記憶への拡張設計

承認済みの後継設計。定義のみの形式ではSOUL等の定義から新規住人の登録手順へつなぎ、評価済みの特性・容量・記憶は復元しない。

完全復元では、SOUL、持続力・元気、短期・長期記憶力と確定容量・版・由来、評価方式・換算表の版、短期・長期記憶、記憶リビジョン・整理済み範囲、利用実績・精算を同じ整合スナップショットに含める。暫定状態も由来とともに復元する。既存の Paused を維持し、取込や復元だけで外部送信や再評価を行わない。秘密の除外は現行契約を継承する。[住人固有の記憶容量](memory-capacity/RESIDENT_CAPACITY.md#移行取込復元)。

## Issue #258 の観察状態バックアップ

第2段階の [観察状態バックアップ設計](OBSERVATION_BACKUP.md) では、利用者管理の鍵による認証付き暗号化を前提とする。現行の世界観察の確定境界を対象にし、過去の確定消費は読取専用の参考履歴として保持、新しい予算は復元先で明示設定する。旧案との差と保護方式の選択は [決定・未決事項](../product/OPEN_ISSUES.md#issue-258-observation-backup) で追跡する。
