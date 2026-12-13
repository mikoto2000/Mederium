# ResearchSeed v1 の入力

公開する入力は `researchSeed`、adapter `mederium`、schema `mederium-research-seed-v1`、version 1、capability `mederium-research-install-only-v1`。共通部の入力は版付き envelope、合成来歴、artifact ID、media type、長さ、digest。Python はその形とバイト列の結合を検査する。製品専用の妥当性判断は Rust の `research_seed.rs` が行う。

成果物は準備済み inbox 内の `<artifact.id>.json`。宣言されたバイト数と SHA-256 小文字16進を元バイトで照合する。UTF-8、オブジェクトキー昇順、空白なしの JSON。末尾 LF は最大1個で、ファイル digest の対象。実効状態 digest は LF を含まない正規化済み JSON。型付き表現への再変換で同じ値になることを要求する。未知フィールド、重複キー、別のエンコード、構造や版の不一致を拒否する。

来歴は `synthetic`、`fixture`、`isolatedOffline`、method version 1。出典 ID は成果物 `sources` と envelope の `sourceIds` の両方で必須。長さと登録順が完全一致し、重複がないことを Python と Rust の双方で検査する。空の出典列は両方が空の場合に許容し、長期記憶や frontier の整合は Native が検査する。本人の長期記憶は本人に属し frontier 以前の出典だけを参照できる。経験は resident にネストし、公開の履歴は別の列で持つ。来歴は入力の整合性を表す。外部署名や現実データの再利用許可を表す証票はこの契約に含まれない。

|カテゴリ|条件|
|---|---|
|世界・場所・住人|定義 v2 の検証を再利用。住人最大32。住人集合は定義と一致し、参加順に重複なし|
|能力・元気|研究指定。既存の持続力・容量表から導いた容量と一致。元気は0から持続力の上限まで|
|記憶|未整理経験は frontier より後で、座標までの昇順。長期本文、出典、revision、frontier を照合。既存の容量単位を使用|
|本文・件数|成果物512 KiB。経験・活動・公開履歴・出典本文は個別4,096 UTF-8バイト、長期本文32,000バイト。各列1,024件まで、経験・出典・参照・公開履歴の合計4,096件まで|
|合成座標|座標と乱数位置は最大1,000,000。UTCミリ秒と単調時計ミリ秒は別欄。乱数アルゴリズムは `fixture-u64-v1`、seed・単調時計は最大 2^53−1|

上限は既存の住人数・容量検証を保ち、パースと参照照合を入力バイトおよび件数の両方で制限する B1 の値。操作1行は既存の1 MiB、追加参照は単一512 KiB。固定 DTO の深さと JSON パーサの再帰上限を適用する。確定レコードの展開後上限は2 MiB、保存時は約2.67 MiBにヘッダーを加えたサイズ。同期中の一時ファイルは同じ上限の1個と小さな intent で、正常確定後に別の staging コピーは残さない。時計と乱数を実行に使う契約は後続で決める。

来歴の文字列は Unicode スカラー値として検査する。孤立サロゲートは Python の UTF-8 変換前に `ResearchProvenanceMismatch`。成果物の不正 UTF-8 または孤立サロゲートは `InvalidResearchArtifact`。Native の型付き契約では envelope が `InvalidInput`、成果物が `InvalidResearchSeed`。日本語・補助平面文字を保持し、置換や追加の Unicode 正規化を行わない。既存の制御文字制約は維持する。

追加した [共通変異ベクトル](../../scripts/experiment_harness/fixtures/research-validation-vectors-v1.json) 18件を両言語で実行する。共通ベクトルは [envelope](../../scripts/experiment_harness/fixtures/research-envelope-v1.json) と [成果物](../../scripts/experiment_harness/fixtures/research-seed-v1.json)。成果物 SHA-256 は `eae236de2a1c2d5082e2a215c82c293c3e86dab0627de7381bbfe2777a6fb4bd`。研究座標386、frontier 268、記憶 revision 3。入力上の過去は全て合成。
