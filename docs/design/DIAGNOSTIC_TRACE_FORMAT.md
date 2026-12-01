# 診断トレース形式候補 v1

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。C5の採用範囲は資源/判断/会計のDEV JSONL。旧全MEMORY復元/金銭trace候補は今回対象外。diagnostic-dev限定、schemaVersion1・queue256/record16KiB/file8MiB×4、normal profileと型/保存先を分離。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

IMP-007、R15、ADR0013。ターン単位自動記録は確定。JSONL/下記数値/完全snapshot頻度は提案。通常版にwriter/組立処理を含めない。

## ファイルとレコード

runごとのmanifest.jsonとevents-000001.jsonlに集約し、過剰な種類別ファイル分割を避ける。manifest: schema_version=1、app version/Git SHA、run ID/start、初期WORLD/PLACE/SOUL/任意seed、participant IDs、prompt version、実効LLM/継承/default/価格revision、根拠、初期予算/方式、間隔/圧縮設定。キー/credential参照/認証URL/query/ヘッダーを含めない。

```json
{"schema_version":1,"run_id":"demo","sequence_number":12,"event_id":"e12","timestamp":"2026-11-29T00:00:00Z","turn_id":"t3","agent_id":null,"execution_id":null,"kind":"TurnEnded","commit_status":"committed","outcome":"silent","complete":true}
```

候補schemaの共通fieldはschema_version/run_id/world_id/place_id/turn_id/agent_id/event_id/execution_id/memory_revision/timestamp/sequence_number、無関係IDはnull。run内単一writerの単調sequenceでファイル横断順序を定める。因果は関連IDで表し、壁時計順だけに依存しない。

| kind | 記録内容 |
|---|---|
| TurnStarted | 固定参加者、元気/口座snapshot、state、memory/profile/default/price revision |
| DecisionCompleted/Skipped | 対象/省略理由、意思/欲求/架空理由、実行ID、採否 |
| SpeakerSelected | 候補/重み/既存抽選値/当選、追加RNGなし |
| LlmCompleted/Failed | request用途/設定revision、latency、本文採否、usage成分/確度、cost取得根拠、予約/精算参照 |
| MemorySeed/Append/Compacted | 元revision/新revision、source coverage、追加内容/圧縮前後全文、成功/失敗 |
| StateCommitted | 採用後のみstate前後/revision。通常eventへ流さない |
| TurnEnded | spoken/silent/failed/interrupted、spoken時speaker_id、確定snapshot refs、latency、完全性/欠損数 |
| SettingsChanged/Gap/Error | 再生速度/有効設定revisionの変更、欠損sequence範囲/理由、安全なerror code |

未確定はcommit_status=pending、成功commitの結果はcommitted、中断はinterrupted。ログ成功をcommit証拠の代替にしない。発話/沈黙がない失敗を正常沈黙と記録しない。turn開始だけでcrashしたrunは末尾に終了レコードがなく不完全と判定する。

## 記憶復元と容量比較

毎turn全文snapshotは実装単純だが人数×記憶長×turn数で増大。推奨は初期全文+append/圧縮前後全文+revision連鎖、100turnごと完全snapshot候補。汎用event sourcing基盤は作らず、記憶だけの連鎖を検証する。連鎖欠損後は次の完全snapshotまで復元不能と明示。任意turnの完全復元はcompleteな範囲だけ保証し、推測補完しない。

上限候補: queue256件/8MiB、record2MiB、file16MiB、run256MiB、総計1GiB。閾値は実測前。超大recordは切捨てを完全本文と呼ばずGapとする。番号付きrotationとmanifestの順序一覧、run上限到達はtrace停止+警告、進行中runを黙って消さない。容量整理は利用者の明示削除、既存saveへ影響なし。trace無効でも会計履歴は通常通り保存する。

末尾改行なし/不完全JSONは最後の一行だけ隔離して読む。中間不正行・sequence欠番・重複は検出し完全性false。queue drop時は欠損counterをmanifestと後続Gapに記録、全部保存不能の異常終了も正常完了印を付けない。

全文prompt/response保存はDEV個別設定でoffを推奨。内部記憶trace自体にも創作/私的内容があることを案内しローカル保存・自動uploadなし。secretを受け取らない型allowlistを先行、error/URLはsafe code/非秘密IDへ。自由textへの認証echoを検出した場合はtraceに転記せず隔離し、秘密除外を単なる正規表現マスクだけに依存しない。

## 外部分析例（DuckDB、実行は未検証）

```sql
SELECT speaker_id, count(*) AS speech_count
FROM read_json_auto('events-*.jsonl', format='newline_delimited')
WHERE kind = 'TurnEnded' AND outcome = 'spoken' AND commit_status = 'committed'
GROUP BY speaker_id;
```

同じIDでDecisionCompletedとSpeakerSelectedを結合すれば希望/当選比、TurnEndedで沈黙率/latency、LlmCompletedのcost source/model revisionで費用、MemoryCompactedで圧縮頻度を集計できる。金額集計は整数nano単位で行い浮動小数点を会計へ戻さない。モデル品質は記録だけから自動断定しない。


## 2026-11-30: 活動・金銭分離によるtrace契約改訂

計画中JSONLにはactivity.unit(requests/tokens/legacyMoney)、energy basis、予約/精算revision、moneyPolicy.mode/revision、fee.source/nullable amountNanoUsd/reason、adapter、probe結果/usage有効性/token上界根拠を追加する。Unknownのamountはnull。生本文/秘密/credential referenceを追加しない。既存実装は独立DEV読取り画面までで、JSONL出力は未実装。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## AODの記録候補（形式未採用・writer未実装）

[設計/不足項目](AMBIENT_OBSERVATION_DESIGN.md)に合わせ、Decision eligibility/参加済みdraw/skip code、精算後energy/候補重み/除外code、input countと推論の別カウンタ、構造検証code、公開行動の旧/提案/確定値・採否を候補fieldへ追加する。モデル内部推論やAPIキーを取得せず、架空reason/全文入力もprivate扱いで通常UIへ流さない。

観測有無A/Aは同じFakeのLLM/RNG/公開結果/会計/記憶を比較し、記録失敗はGap/完全性falseへ。queue/record/run上限は既存値を提案として維持し、勝手に採用済みや0負荷と扱わない。過去の未保存理由を現在状態から埋める分析は禁止。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


IMP-041の性能ログは[独立schemaVersion 1](PERFORMANCE_PROFILE.md)。通常版にも存在するため、このDEV診断形式のpayload/内部値は共用しない。IMP-007の診断writer完成とは区別する。
