# 基本設計: ZIP 形式・復元

状態: 提案。関連 R09/R10、AC09/10、Q16/Q20。形式名 `mederium-archive`、formatVersion=1。秘密を除く可搬データで、DBの直接置換形式にはしない。

## 内容

```text
manifest.json
definitions/world.json, place.json, agents.json, connections.json
definitions/revisions.jsonl, model_profiles.jsonl
history/turns.jsonl, turn_agents.jsonl, events.jsonl, experiences.jsonl, memberships.jsonl
memory/summaries.jsonl, heads.jsonl
accounting/accounts.jsonl, periods.jsonl, executions.jsonl, usage.jsonl, reservations.jsonl, prices.jsonl
```

manifest 必須: format、formatVersion、archiveId、sourceInstallationId、createdAt（管理情報）、appVersion、schemaVersion、mode（full/definitions）、files[]（path/bytes/sha256/recordCount）、counts、containsSecrets=false。UUID/日時/整数は JSON schema で検証。金額は decimal 整数文字列。SHA-256 は破損検知であって送信元の真正性は保証しない。

allowlist DTO のみを出力。キー・credential_ref・OS保存名・任意ファイル・raw response・プロンプトログは除く。connections は認証要否と秘密なし接続設定だけ。会話本文や私的記憶自体の機密は自動除去できないため D08 で説明。full は復元整合性に必要な全履歴・記憶・会計を含める。履歴を除く場合は definitions として記憶・旧残高も除き、完全バックアップと呼ばない。

fullの設定revisionは過去履歴から参照される分も含める。pending管理操作・未確定turn・staging要約・実行中タスクは再実行対象として出力しない。確定済みexperienceから再計算する圧縮待ち状態は保持する。definitionsモードは現在有効な定義だけで、過去revision/モデル検証済み状態/所属履歴/会計残高を持ち込まない。取込んだモデル能力は再検証するまで未検証扱い。

## 検証上限（Q05、暫定）

圧縮ファイル256 MiB、展開合計1 GiB、各 entry 128 MiB、1024 entries、最大圧縮比100、JSONL一行2 MiB、合計100万 records を候補とする。stream で実測し中央directory申告を信用しない。超過は一部復元せず拒否し、利用者の手動上限解除を提供しない。大規模な実データで Phase 5 に再評価する。

絶対/UNC/drive/`..`/バックスラッシュ/空要素/非正規化 path、symlink/hardlink、重複・大小文字衝突、暗号化 ZIP、未宣言entry、未知のtype/schema/未来版を拒否。想定文字列の厳密な path allowlist を使い、展開先に任意 path を作らない。hash、件数、ID一意、FK、イベント公開範囲、turn一発話、summary参照、会計単位を全件検証。

## Import transaction と会計

1. 停止・全送信終了を確認。検証用 staging へ読込み、既存DBは未変更。未解決の execution がある full archive は世界復元不可とし、definitions のみ選択可能にする案。
2. D07 に件数、接続再認証、履歴置換、予算が戻らないことを表示。digest と current revision を確認対象に固定。
3. 整合バックアップ成功後、一つの transaction で世界データを置換し import receipt を記録。commit直前にも停止・revision・digest を再確認。障害時は rollback、キーを同時更新しない。
4. 同一 archiveId+digest は二重import拒否。archiveId同一・digest違いは不正。world/agent の内部IDは map を作って衝突回避し、会計origin IDは保持して実績を重複加算しない。

app ledger は世界の置換/初期化から独立して存続する。**インポート実績は参照用で、現在の利用可能予算を増やさない**。同一installationの旧世界復元では保存済みorigin accountの実績/holdを維持し、未知のoriginや別installationは AGENT budget grant=0、接続未認証、Paused で復元。利用者が新予算とapp上限を設定するまで推論不可。コピー先での未把握の外部請求を保証できない旨を表示する。複数端末間で上限共有する仕組みは設けない。

export は整合 read snapshot から一時 ZIP に書き、検証後に選択先へ atomic rename。同名上書きは明示確認、失敗時に不完全ファイルを完成品として残さない。backup/restore の電源断・容量・権限検証は Phase 5。

## 実行環境非依存の契約（NFR01）

SQLite table dumpではなく論理recordを定義する。参照はUUID、Markdown本文はUTF-8 JSON stringとして格納し、pragma/rowid/DDL/Tauri pathを形式に含めない。APIキーに加えOAuthのcode/verifier/token、ストレージ資格情報、署名付きURLも出力allowlistから除く。

ZIP codec/検証とファイル選択を分離し、nativeはOSファイル、将来WebはFile APIを候補にする。formatVersionとDB migration/schemaVersionを独立管理し、旧版変換はstagingで検証する。MVPは手動移送で、同期protocolや排他leaseへ流用しない。将来の進行状態共有も確定checkpointと未確定taskを区別し、送信中推論の複製実行を禁止する方針から評価する（Q27/Q28）。
