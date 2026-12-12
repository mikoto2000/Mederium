# 実験用製品定義 mederium-resident-memory-v2

この契約は #132 以降の新規 Mederium 試行に適用する。入力例と適合性試験の正本は [JSON ベクトル](../../scripts/experiment_harness/fixtures/product-definitions-v2.json)。通常製品の編集用 DTO より厳しく、採用する原文と ID を送信前に凍結する。

| 対象 | 必須フィールド・制約 |
| --- | --- |
| definitions | `contractVersion`、`world`、`place`、`agents`。版は上記の文字列と完全一致 |
| world | `id,name,markdown,revision,intervalSeconds`。間隔は整数1〜86400秒 |
| place | `id,worldId,name,markdown,revision`。同じ世界に属する1件 |
| agents | 1〜32名、重複のないID。各要素は `id,worldId,name,markdown,revision,iconDataUrl,modelProfileId`。最後の2項目は明示的なnull。モデルは別の凍結設定で選択 |
| 共通 | 小文字・ハイフン付き・非nilのUUID。初期revisionは整数0。名前は100文字以下、本文はUTF-8で65,536バイト以下。空白だけの名前・本文と資格情報を示す予約文字列を拒否。未知フィールド、直接指定した容量、旧WORLDの整理条件を拒否 |

### 定義原文の文字規則

名前の上限は Unicode スカラー100個、本文は原文の UTF-8 65,536バイト。空文字列と、U+0009/U+000A/U+000D/U+0020/U+00A0/U+1680/U+2000–U+200A/U+2028/U+2029/U+202F/U+205F/U+3000 だけで構成される名前・本文を拒否する。C0・DEL・C1（U+0000–U+001F、U+007F–U+009F）は TAB、LF、CR だけ許容する。NUL と非スカラー値は不可。

予約文字列は比較時だけ ASCII A–Z を a–z とし、U+0130/U+0131 を i、U+017F を s、U+212A を k に写す。それ以外の文字は変えない。この固定写像で「sk-」「bearer と末尾空白」「api_key」「apikey」「access_token」「authorization:」の部分一致を拒否する。Unicode データベースの版やロケールには依存しない。比較用の変換は原文、保存値、送信本文、digest に適用しない。

**状態と予算。** 定義に保存するSOULは初期評価の入力。住人登録後、停止状態から製品の持続力・記憶力評価を実行する。本人の凍結SOUL、モデル・評価版、評価revisionを製品側で照合し、確定した短期・長期レベルを製品の版付き表で容量に変換する。初期評価にも既存の目的別送信・予約・精算を適用する。資源管理・予算付き試行では許可用途に `Stamina` と `MemoryTraits` が必要。容量の推定単位、世界のLLM利用枠、モデルのコンテキスト上限、試行・実験の予約上限は別々に扱う。[住人別容量](../design/memory-capacity/RESIDENT_CAPACITY.md)

**ダイジェストと承認。** 定義全体（契約版・WORLD・PLACE・全SOULの順序付き配列）のJSONを、オブジェクトキー順、空白・BOMなし、非ASCIIをUTF-8のまま正規化し、SHA-256を小文字hexで保存する。配列順は保持する。wireで欠落したnullを補って承認対象を作ることも拒否する。setup、承認参照、モデル・料金・資源条件を含むplan全体にも別のdigestがあり、journalのopen時に検査する。HTTPSのapproval-previewはplan digest・製品契約版・grant・lease全体に対するfingerprintを返す。authorize-httpsはその一致を要求する。旧プレビューを再使用する運用は不可。評価後に得る容量やexecution IDは結果としてG2・checkpointに残る。金額の整数、UTCミリ秒、操作ID、receiptの冪等性は従来の規約に従う。[共通JSON例](../../scripts/experiment_harness/examples/canonical-json-v1.json)

| 境界 | 判定と責務 |
| --- | --- |
| 実験定義 version 1 | Pythonが外枠、mode、stop-first、予算・予定を検証。validateとinitはオフライン。initは有効な定義のjournalだけを作成 |
| 製品定義契約 | 定義内、試行なしのworker照会、起動引数、helloに同一ID。Pythonはworkerを使う操作のowner取得前に照会。workerはUUID・試行claim・管理操作より前に一致を要求。initializeでも型・内容・承認済digestを確認 |
| JSON Lines | リクエスト・receipt・eventの運搬とcapability。定義の意味は上記の別フィールドで識別 |
| SQLite | 製品のG2と外部journal・予算台帳にはそれぞれのスキーマ。今回新しい移行処理はない |
| checkpoint | compatibleBuildは実装ソース等とターゲット由来の互換印。製品版・DBスキーマ・manifest・配布物digestも検査。分岐では同一の凍結設定を要求し、新trialの利用許可を別途取得。親の外部台帳は巻き戻さない |

### 実装を変更する場合

1. 製品の正本、凍結すべき項目、互換性を決める。意味や形式が変わる場合は新しい明示版を採番し、旧版を扱うバイナリを特定する。
2. 共通ベクトルの基底定義・既知digest・正常例と反例を先に更新する。各 `changes` は順に適用するパスと値で、`{"delete":true}` はフィールド削除。`keepDigest` が真の場合だけ元の承認digestを保持する。envelopesはCLIで実サービス定義を拒否する外枠試験。
3. 両言語の受理・拒否、版の照会、凍結後の改変、復元、会計、workerのバイナリ分離を検証する。1つの正常例が実initializeを通ることも要求する。
4. 未承認の定義を自動移行せず、新規試行でモデル・定義・用途・経路・予算を承認する。過去の結果は作成時の固定版で検証する。

```powershell
cargo build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
$env:MEDERIUM_TEST_WORKER=(Resolve-Path target/debug/mederium-experiment-dev.exe).Path
& $env:MEDERIUM_TEST_WORKER --definition-contract
python -B -m scripts.experiment_harness validate scripts/experiment_harness/examples/fake-600.json
python -B -m unittest -v scripts.tests.test_experiment_definition_contract
```

既存Windowsワークフロー「Product Foundation」にも実workerのビルドと同じ共通fixture試験を登録した。リポジトリ管理者によるワークフローの有効化状態はこの変更の対象外。

対応版の不一致は `UnsupportedProductDefinitionContract`。workerなしのvalidateはファイルの契約版を判定できる。実行ファイルの対応版は上の照会で調べる。旧ownerにはこの診断語がないため、現行workerの早期終了を `TransportClosed` と報告する。
