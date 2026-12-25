# 住人転送の共有実装契約（#228・#229）

2026-12-24 JST。実装起点は `6369824d93156600164c077032c711d660f8d9ea`。初版の記憶付き移住・複製は利用者決定。後続の利用者確認により、#229 のファイル書出し・取込は元の住人の所属や参加を維持するコピーとする。明示移住による退役は #228 の同一ストア内に適用する。#228 の設計は `c2ec3e29b374d77ecb38ab36e107cd87cf7b5dcc` の `docs/design/MULTIPLE_WORLDS_AND_PLACES.md` と `docs/design/RESIDENT_TRANSFER_CONTRACT.md`。#229 の設計は `a4c09dc18e6508295e46c0e1804553219fb8d656` の `docs/design/RESIDENT_PORTABILITY.md`。[Issue #228](https://github.com/mikoto2000/Mederium/issues/228) · [Issue #229](https://github.com/mikoto2000/Mederium/issues/229)

## 責務と型

#228 が共有 Native モジュール `resident_transfer`、評価と本人記憶の来歴・永続化と移行、書込み対象の再検証、受入と退役・永続 receipt を担当する。#229 が版付きファイル・有限上限、既存ライブラリによる保護、Native ファイル操作・プレビュー・UI、ファイル側の照合値の算出を担当する。以下は内部の論理契約。ワイヤ形式と SQL 列名は各実装が決める。

| 型 | 内容 |
|---|---|
| `ObservationScope` | `WorldId, PlaceId`。同じ世界に属する組。選択版と実行権は別に管理する。 |
| `ResidentOrigin` | `StoreId, WorldId, Option<PlaceId>, ResidentId`。名前と独立した直近の転送元。 |
| `TransferKind` | `DefinitionCopy / MemoryCopy / MemoryMove`。ファイル経由は定義または記憶のコピー。同世界内の配置変更は別コマンド。 |
| `TransferSnapshot` | `Definition(ResidentDefinition)` または `Remembered(ResidentDefinition, AssessedState, H1Snapshot)`。Native 内部の値。 |
| `ResidentDefinition` | 名前、確定 SOUL、任意の正規化済みアイコン。 |
| `AssessedState` | 確定持続力・最大元気と符号付きの確定元気、評価方式と版・SOUL照合値・評価の元出典、特性・短期／長期容量と換算版。対応する暫定容量は専用の型で表す。 |
| `H1Snapshot` | H1版、正準UTF-8本文、確定長期ブロック（候補ID、保存順・バイト範囲・照合値・出典）、整理済み境界、本人内高水位、未整理の本人経験。評価済み・未経験の空headも表現する。 |
| `ExperienceTurn` | 本人位置、元ターンの不透明な出典、既存投影を元の順序で保持した本人経験。経験ゼロの正常ターンを含む。 |
| `ExperienceOrigin` | 元ストア・世界・場、当時の本人・ターン・イベント、順序と当時の話者表記。先の公開イベントへのFKにしない。 |
| `SourceGuard / DestinationGuard` | Native が発行・照合する元の版と確定状態、先の世界・場と各版、選択経由の選択版、停止状態・運転世代。書出しは捕捉時に元guardを照合する。 |
| `PackageKey / PackageFingerprint` | `(sourceStoreId, packageId)` と、版・種別・元出典・内容を束縛する照合値。#229 が検証済み内容から算出する。保存パスや暗号化し直した結果には依存しない。 |
| `AcceptanceReceipt` | 受入ID、package key（ローカル転送では操作ID）、照合値、受入ストア・世界・場・住人ID。削除後も本文なしの最小記録を保持する。 |
| `RetirementReceipt` | 同一ストアでの明示移住の元住人ID、操作ID、受入参照と元の退役結果。 |

## 書込みと再試行

- `capture_snapshot(source, guard, kind)` は整合した確定状態から許可項目を取得する。記憶付きは元が現役で、評価・H1・元気が確定し、関連する保留が無いことを照合する。ファイルへの書出しと受入はそれぞれの端末の操作で、元の現役・参加・所属と既存データを維持する。
- `accept_package(operation_id, package_key, fingerprint, origin, kind, snapshot, destination_guard, copy_policy)` は停止・運転権、対象版、本人投影、H1、評価・SOUL・容量を再照合し、新ID・配置・由来付き評価・記憶・未参加・receipt を一括保存する。受入で元気保留は0、モデル・行動・実行意図は未設定。定義コピーは評価待ち。先のIDと所属はNativeが決める。
- `transfer_local(operation_id, source_guard, destination_guard, kind)` は同じ受入を使い、異世界移住では元退役・元の退席公開待ちも同一SQLite transactionで確定する。複製では元を維持する。初版はストアの排他 operation lease を取得し、元・先の世界と場、対象住人の所属と版、停止状態を同じ書込み transaction 内で照合する。
- 同一コマンドID・要求の再実行は確定済み結果を返す。内容・種別・対象を変えた同一IDは競合。受入先では package key ごとに通常取込を1件に制限し、同じ内容の再読込は選択先や再起動にかかわらず同じ結果を返す。内容差替えを拒否し、削除済みなら削除済み結果を保持する。コピーの追加は既存結果の確認を経た新コマンドIDの明示操作。独立ストアでの受入はそれぞれのストアで確定する。

## 永続化・スコープ・情報境界

- 同じ世界内の配置変更はID・記憶・評価・元気を維持する。先で未参加・行動未設定とし、在席中だった場合は元の場にだけ退席を積む。異世界の先では新ID、移住の元だけ退役。退役は原本・記憶・履歴・会計を保持し、元を新規招待・評価・お手入れ・推論・転送の対象外にする。
- H1 は本人内の位置に対して `0 ≤ compactedThrough ≤ highWater` を維持する。旧住人の正のターン番号を初期位置にし、H1候補IDを維持する。新しい本人経験にだけ高水位以降の位置を振り、同じ確定ターンは既存位置を再使用する。再転送でも経験の当初の出典、正準本文・保持順・範囲を保つ。0・負値を含む確定元気は現行の復元値域で保持する。
- 私的データは当人が体験した公開イベントの既存投影、本人の一人称投影と確定H1に限定する。受入済みの本人記憶は元世界の削除から独立させ、本人の次回の投影・整理で使う。通常IPC、公開履歴・ログ、他人の入力への流出を検証する。
- 評価の来歴はローカル実行と転送由来を区別する。元の execution への先のFKや架空の実行を作らない。通信・usage・予約・精算・Unknown は元の所有者に残し、次の明示開始後の新規実行だけ先の口座に帰属する。転送の通信・予約・自動評価・自動開始は0。資格情報、承認、接続／モデル設定、旧処理を転送型に含めない。
- 場が checkpoint・未完了ターン・実行世代・公開待ち・停止／復旧・履歴を所有し、世界が予算・期間と住人を所有する。共有の経路隔離と時計gateは既存契約を維持する。一度に一場の実行権付与は coordinator の規則とし、永続状態と未完了ターンの制約は場単位。既に凍結した実行・精算の宛先をUI選択から引き直さない。
- 旧 Generation 2 の既存 migration を維持し、後続の変換を隔離コピーで検証する。新規の複数作成は、既存の利用経路すべてに所有者が貫通してから開ける。所有者不明、Unknown、矛盾した旧データは保全し、処理を拒む。

## #229 のファイル書出し・取込

2026-12-24 JST の利用者確認により、ファイルに書き出した住人の所属・参加・記憶と、取込先に新規作成した住人を独立して扱う。定義・記憶付きのいずれも先で新しいID・未参加にし、準備・招待・開始は既存の明示操作を使う。受入票の提出や元の退役を条件に置かない。#228 の明示移住の退役は、元・先を同じストアで更新する操作の一部。[設計差分](../product/OPEN_ISSUES.md)

## 検証の分担

#228 は Issue AC1〜4 と共通設計 D1〜D4 のローカル／共有部分を隔離 SQLite と Fake で検証する。#229 はファイル往復、破損・保護・サイズ、取込の再試行と元の状態保全を検証する。連携 fixture では別の世界・場・本人／他人、旧会計、H1、元気0・負値、元世界削除、再起動、保存途中と応答喪失を区別する。関連 R01/R02/R04/R07/R11/R14/R21/R29〜34/R41〜43、NFR01/NFR02、および既存 AC24/45/69/77〜90/95〜99/102〜104/119〜127。実装・検証の結果は設計判断と区別する。

## Native の利用可能な境界

定義コピーの保存には `ResourceDriver::accept_definition_package` が `DefinitionPackage / DestinationGuard / PackageCopy` を受け取り、IPC に直接露出しない `AcceptanceReceipt` を返す。#229 はファイルの検証と利用者による宛先確認を終えた時点でこの境界を呼べる。 `RememberedResident::validate_assessment_and_memory` は別ストア由来の確定評価、元気、H1本文・位置・出典を照合する。schema 55 の住人別カーソルは受入時の高水位以降に次のローカル経験を記録する。記憶付きの Native 捕捉は `ResourceDriver::capture_remembered` が停止中の確定データを読む。`ResourceDriver::accept_remembered_package` は `RememberedPackage` を検証し、先で出典付き評価・元気・本人記憶と受入記録を一括保存する。書出し元の退役操作を呼び出す必要はない。既存の参加・開始の操作を経て、先の本人投影と H1 計画から読み出す。[検証記録](../verification/issue-228/RUN_RESULTS.md)


## 製品入口と永続所有

- 通常の登録と切替は `create_observation_world`、`select_observation_scope`、既存の場登録を通る。世界ごとに選択した場を保持し、ストアで観察する場は coordinator が停止境界で切り替える。選択の永続状態は SQLite に保持する。画面の書込みは実行プロセスと操作コンテキスト、宛先の版を照合する。
- 予算、期間、住人と旧会計は世界に帰属する。場は配置、公開待ち、ターンの所有、checkpoint と停止・復旧の記録を持つ。場の選択や追加にかかわらず、元の場に確定した履歴と本人経験は元の出典を保持する。現在の scheduler が使う checkpoint は、選択した場の記録を投影する。
- 通常の `transfer_local_resident` は `Relocate / Copy / Move`、元と先の版、操作 ID を受け取る。場移動は同じ住人 ID の配置を変更する。異世界移住は新 ID の記憶付き受入、元の退役、元の場の退席を一括保存する。複製は同じ受入を使い、元の住人の参加を維持する。再試行は保存済みの操作記録を解決する。
- 同世界の場移動では、元の退席と管理用の在席投影を同じトランザクションで確定する。先の場の通常招待はその版を使う。
- schema 61 で旧履歴の場帰属を照合する。残る場から帰属を一意に決められる旧履歴は保持する。明示された出典と所有行の矛盾、帰属を一意に決められない履歴はアップグレード全体を戻す。公開履歴の場内ターン順と、本人の H1 整理位置・元ターン番号を別々に保持する。
- schema 62 の管理操作の帰属を使い、世界削除は選択中かつ停止した対象世界の住人・場・履歴・管理作業だけを対象とする。別世界の確定会計、保留、記憶、checkpoint と、受入先に保存した記憶の写しは維持する。帰属未確定の履歴・処理は削除前に拒む。
- schema 63 で場別に運転世代、停止理由、再起動復旧のターン参照を保存する。Native の観察サイクルは開始時の世界と場を使い、停止通知に世界・場・世代を付ける。同じ観察対象が開かれていれば観察画面へ遷移し、それ以外では箱庭に戻る。
- 通常 IPC は場の選択と操作結果を返す。本人記憶と受入元の評価出典は Native 内部に保持する。

### 通常観察の再試行と対象世界の削除

- #249 の schema 53 を維持し、#228 の追加 migration は版54以降で適用する。schema 64 は場作成前に適用したテーマを、所有世界の最初の場に接続する。世界削除時は場が割り当てられていない公開待ちも所有世界で除去してから、対応する管理 receipt を削除する。
- 場の定義、本人投影、予算、休眠は明示された世界・場を参照する。coordinator は初版の実行権を一度に一場に絞る。選択中の互換 checkpoint への反映は coordinator の責務とする。
- 通常観察の再試行は [R44](../product/REQUIREMENTS.md#r44) に従い、新しい実行 ID と同一ターンの連番付きリンクを使う。元の世界・場・運転世代が有効な間だけ登録・送信が進む。停止・世代変更・再起動で旧ドラフトを送信できなくなっても、既に受け取った使用量と Unknown は元の会計に残る。選択単一・比較評価では [用途別の再試行契約](../experiment-evaluation/EVALUATION_RETRY_DESIGN.md) を使う。
- 対象世界の削除では、その場の元ターンに結びつく再試行リンクを削除する。過去の会計と接続隔離・解除の証拠を保持する。削除対象の Unknown や未精算が残る場合は既存の削除ガードが拒む。

## #256 の平文 ZIP 統一

2026-12-25 JST。利用者決定により、住人ファイルの定義のみ・記憶付きの両方を平文 ZIP に統一した。保存名は `.mederium-resident.zip`。形式の判定は manifest の `format / formatVersion / scope` で行う。

- 定義のみは `format=mederium-resident, scope=definition, formatVersion=1` を維持する（既存 ZIP・既存 fixture と互換）。
- 記憶付きは `scope=memory, formatVersion=2`（`intent=copy, snapshotVersion=1`）とし、定義と既存の記憶 payload（`traits.json`・`memory/index.json`・`memory/short.jsonl`・`memory/h1.jsonl`・`memory/long.txt`）を保存する。
- 旧合言葉形式（age v1）は先頭ヘッダーだけで検出し、復号・変換・削除をせず `UnsupportedResidentFile` を返す。記憶 v1 の平文 ZIP と未対応の `scope / formatVersion` の組も同じ扱いとし、別スキーマへのフォールバックはしない。未知形式・破損・上限超過は `InvalidInput` とする。
- 記憶付きは暗号化されないため、書出し前に共有範囲と非公開記憶・発話の露出を掲示し、取込の選択前とプレビューでも再掲する。元ファイルと既存の受入・receipt は変更しない。
- 検証結果と未確認事項は [記録](../verification/issue-256/RUN_RESULTS.md) に残す。
