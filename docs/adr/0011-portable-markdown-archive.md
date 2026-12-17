# ADR 0011: 独立Markdownとmetadataによる可搬アーカイブ

状態: 外部レビューを受けた設計採用案（2026-11-28）、未実装。対象M-04/M-05、R01/R10/NFR01。

## 2026-12-17の名称追補（#87）

定義ファイルの標準名は `WORLD.txt`・`PLACE.txt`・`SOUL.txt` とし、UTF-8 の自由記述テキストとする。Markdown 記法は任意。現在の形式は [ZIP形式・復元](../design/EXPORT_FORMAT.md) を参照。以下の比較と判断は採用時点の記録。

## 背景

JSON内のMarkdownは機械検証しやすいが、WORLD/PLACE/SOULを直接読んで共有・編集する企画と使い勝手がずれる。Unknownが一件でもあるfullを拒否する案は、課金安全性と過去の記憶/会話を閲覧する権利を不必要に結び付ける。

## 比較と判断

| 方式 | 利点 | 欠点・採否 |
|---|---|---|
| JSON本文一体 | 単一schema、本文参照が簡単 | editor/共有時にエスケープが必要、不採用 |
| 独立.md+JSON/JSONL metadata | 手書き/閲覧/共有、履歴IDや会計と分離 | hash/参照の検証が増えるが採用 |
| 生SQLiteコピーを可搬形式にする | 内部再現が容易 | OS/DB schema/秘密混入・版依存のため不採用 |

実行時の正本はSQLiteのまま。archiveでは現在のWORLD.md/PLACE.md/SOUL.mdを唯一の本文、settings/revisionsは参照metadataにする。MEMORY.mdはactive主観要約の閲覧用、過去/中間要約は別本文とcoverage参照を維持し、取込で自由編集しない。

fullはhash/参照/会計/記憶headを厳密検証、手動編集した定義は別の新規取込として新ID/revisionで受ける。通常fullのhash不一致を黙認しない。definitionsは履歴/記憶/残高なし。単独.md取込は定義だけ、秘密/外部実行/自動推論を追加しない。

Unknownを含む整合fullもPausedで復元し、公開履歴/記憶を読める。会計guardがある間は推論禁止、既存実績/holdを保持。別installationはgrant=0/再認証/新予算、旧端末の停止や分散予算は保証しない。復元と実行許可を別の条件とする。

## 影響・検証・関連

MVPのUI/画面数を増やさずM01/M02/M04/M09で扱う。ZIP entry数は増えるため上限候補4096をP5で検証。秘密は全種除外、通常editorで可読でも完全バックアップの真正性はhashだけでは保証しない。C26/C27/V12を計画し、今回は試作しない。旧案は未配布のため実データmigrationなし。

[EXPORT_FORMAT](../design/EXPORT_FORMAT.md)、[DATA_MODEL](../design/DATA_MODEL.md)、[SECURITY](../design/SECURITY.md)、[ADR0009](0009-platform-independence.md)、[レビュー記録](../quality/reviews/2026-11-28-basic-design-review.md)。クラウド同期・BYOSは依然MVP外。
