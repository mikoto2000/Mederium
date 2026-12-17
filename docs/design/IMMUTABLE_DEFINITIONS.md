# 登録済みWORLD・SOULの不変性（IMP-044）

## 定義の表記とテキスト形式（#87）

画面では WORLD・PLACE・SOUL と表示する。定義は自由記述の文字列であり、Markdown 記法は任意。山括弧を含め、画面では文字として表示する。同梱サンプルおよび将来の単独取込と ZIP で使う標準名は `WORLD.txt`・`PLACE.txt`・`SOUL.txt`。ファイルの文字コードは UTF-8 とする。製品は既存の SQLite 上の本文を同じ文字列として読み込む。将来のファイル入出力は [形式仕様](EXPORT_FORMAT.md) を参照。

## 世界の削除と定義訂正（IMP-080）

[世界の削除](WORLD_DELETION.md)は、停止中に明示確認を経て世界を作り直すための操作。登録済みの WORLD・SOUL の誤記は従来通り停止中の訂正から扱う。後述の削除導線を対象外とした記述は、IMP-044・IMP-049 を導入した時点の範囲を示す。

## 後継仕様（IMP-049）

2026-12-04のユーザー決定により、登録済み本文は通常閲覧専用とし、明示的な停止中に誤記訂正できる利用方針へ変更する。利用者が変更前後と注意事項を確認し、明示的に同意して確定する。暫定案の世界削除・作り直しは採用しない。

訂正は対象の本文と通常の設定revisionを原子的に更新する。実行中の処理と古いrevisionを拒否し、本文の入力制約を適用する。訂正履歴は保持しない。追加のLLM通信、再評価、記憶や利用実績の変更は行わない。次回の新規推論は訂正後の本文を参照し、既存の復旧入力はそのまま保持する。

[ADR0022](../adr/0022-stopped-definition-correction.md)に従い、migration 0036でWORLD・SOULの本文変更禁止triggerを撤去する。0037では住人IDの保護を保ちつつ、現在本文と持続力評価開始時の判定情報を分離する。mainの実装状況と未検証事項は[IMP-049](../product/IMPROVEMENT_BACKLOG.md#imp-049-worldmdsoulmdの誤記訂正と不変性制約の簡素化)を参照。

## IMP-044の採用・実装記録

2026-12-01採用。[依頼](../development/PERFORMANCE_ENERGY_TASK.md) Phase B / R01 / AC73〜76 / ADR0019。旧仕様の登録後WORLD/SOUL本文編集を置換する。PLACE本文、管理情報、記憶、現在行動の変更規則は維持する。

## 登録境界

- 手動作成のrevision=0は画面内draft。本文を確認・修正して「登録を確定する」。draft自動保存/専用永続化は今回追加しない。
- サンプルはnativeに同梱したUTF-8テキストを読んで世界・場・3人の編集フォームへ表示。読込みだけでは保存しない。「内容を確認して登録を確定する」で、固定IDの新規一括登録を同一transactionへ保存する。各name/本文を既存domain制約（100文字/64KiB）で事前検証する。失敗時に部分登録しない。
- 手動登録は管理queueの初回Accepted時に本文を固定。未適用の初回登録も別本文への置換を拒否する。適用済み本文がある場合はそれを正本とする。Rejectedで初回登録そのものが失敗した場合だけ、未登録draftを修正して新commandで登録できる。
- 設定revisionは名前/アイコン/モデル等の更新でも進む。本文の更新版数と同一視しない。登録済み本文は文字列完全一致（CRLF等を勝手に正規化しない）。現行の空本文許容は変えない。

## 強制する層と入口

| 入口/層 | 契約・実装 |
|---|---|
| domain | `validate_registered_markdown`、登録済みと異なる場合DefinitionImmutable。外部I/Oや依存追加なし |
| ApplicationService/IPC | save_world/save_agentは既存queue経由。静的エラーだけ返す。UIのreadonlyを信頼しない |
| accepted queue | applied正本/初回accepted previewと照合し、enqueue前に拒否。適用境界で再検証しRejectedを記録 |
| DTO/ConfigurationStore | 共通write_record_atでworld/agent本文を検証。メタ情報やPLACEは制限対象外 |
| SQLite | migration0039でUPDATEとINSERT（OR REPLACEを含む）の同一ID本文差替えを拒否。pending初回登録も照合。既存本文は変換しない |
| サンプル | sample_definitionsは読取りのみ。load_samplesは確認済みSampleDraft必須。空の世界へ一括登録、既存世界はConflict。内部テスト用load_samplesも同じ保存関数を利用 |
| 定義ファイル読込み | 製品には単独の定義ファイル取込/外部編集反映の入口なし。現在は画面入力と同梱include_strサンプルのみ。設計上の取込ボタンを実装済みとしない |
| ZIP/full/definitions | 製品の復元未実装。将来契約は下記。今回の実行試験対象にはしない |

SQLiteの外部編集者がtrigger自体を削除する行為、ファイルの改変・差替えまで防ぐ認証機構ではない。アプリの保存入口と通常SQL更新の整合制約である。DELETEして再登録する製品入口も追加しない。

## UI・情報境界

登録済みWORLD/SOULはescaped textの閲覧欄。本文textarea/本文保存操作は表示しない。名前やモデル等のフォームは「設定を保存する」とし、送信本文にFormDataの値を使わず登録済みの元文字列を渡す。PLACEはtextareaと保存操作を維持する。狭い画面では長文を折り返し、閲覧欄をスクロールできる。

別本文が必要な場合は新しい世界のデータ/住人として作成することを案内する。現製品は1データストア1世界/場であり、世界切替やデータ削除機能は今回追加しない。新しい世界のデータを作る将来導線・C0の世代分離は別設計。既存ファイルを削除する案内で代用しない。

定義の閲覧権とLLMへの送信範囲は別。本人SOULのみ本人判断へ、他住人のSOUL/MEMORY/内面は渡さない。通常内面・開始後MEMORY非公開、DEV専用ビルド分離を維持する。本文固定によって表示名変更から人格を再生成しない。

## 永続化・将来復元契約

migration0039は既存正本をそのまま保護する制約追加であり、本文/経験/MemoryHead/現在行動/会計の書換えをしない。SOUL由来持続力の入力が固定されることを提供するだけで、評価LLMや持続力の実装はC2へ分離する。

将来full復元は保存された本文と履歴を新規の復元データとして保持し、既存IDのWORLD/SOULを上書きしない。definitions/単独の定義ファイルの編集取込は新規世界/住人のdraftとしてpreview・確定し、新ID/新しいデータを使う。fullの改変を正当化するモード、既存住人のSOUL差替え、記憶の持越しによる別人格化は設けない。PLACEの既存編集許可と混同しない。archive版とDB schema版は独立し、秘密を含めない。

## 検証と制限

[実行記録](../verification/immutable-definitions/RUN_RESULTS.md)を正とする。既存のstale persona試験は本文変更から名前変更へ変え、設定revisionの競合拒否を保持した。旧schema再現fixtureはmigration0039のtriggerも除去してから旧版へ戻し、38/39両方の再適用を確認する。過去の仕様違反を許すために製品制約を弱めない。

新依存なし。LLM/有料APIなし。復元ランタイム、別OS、実機GUIの操作、持続力評価品質は未検証。

承認済みの記憶容量の後継設計でも、SOULの訂正手順は現行どおり。訂正の保存だけで記憶特性を再評価せず、停止中の明示操作と凍結したSOUL版を使用する。[住人固有の記憶容量](memory-capacity/RESIDENT_CAPACITY.md#永続化と再評価)。
