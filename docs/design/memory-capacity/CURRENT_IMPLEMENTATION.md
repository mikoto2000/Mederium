# 現行実装の調査

この文書は Phase 3e-1 時点のターン数ベース方式の調査記録。住人固有の容量ベース方式は [基本設計](BASIC_DESIGN.md) を参照。

履歴資料。調査対象は比較用の main `ca824b8` の通常製品のネイティブ経路。

## 保存と公開境界

| データ | 現行の意味 |
| --- | --- |
| `simulation_turns` と `experienced_turns` | 世界ターンと住人別の経験リンク。通常整理の計数対象は確定結果を持つ経験ターンで、世界のターン番号の差とは異なる |
| `simulation_events` と `agent_experiences` | 当人が経験したイベントへの参照。場の許可済みイベントと本人の意図・発話権のみを順序付きで投影する。他者の Self と運用・台帳情報は入らない |
| `memory_heads` | 住人ごとの revision、`compacted_through`、現行要約ソース。要約参照以降の未整理経験を `active_memory_in` が取得 |
| `memory_jobs`・`memory_job_turns`・`memory_sources` | 対象ターン・前要約・経験・背景と契約版の凍結。住人ごとに未確定ジョブ1件 |
| `memory_steps`・フロンティア・候補 | 計数、断片、段階要約と出典範囲。候補保存とヘッド確定は別工程。再起動後に検証済み候補を再利用できる |
| 観察履歴 | 公開イベントの投影。ヘッド更新は住人の入力範囲を進める。公開履歴や元イベントを消す処理は伴わない |

`snapshot::project` は公開本文を必要に応じて話者付きで、本人の判断や発話権を本人視点の文字列で表す。場の会話・活動・沈黙に加え、本人の振る舞いが短期部分を占める。記憶の要約と経験は発話判断・会話行動生成へ入る。SOUL、WORLD、PLACE、同席情報は別入力。`resource_payload.rs` が生成本文を組み立てる。

出典は [snapshot.rs](../../../crates/mederium-desktop/src/memory/snapshot.rs)、[commit.rs](../../../crates/mederium-desktop/src/memory/commit.rs)、[resource_payload.rs](../../../crates/mederium-desktop/src/resource_payload.rs)。

## 発動と処理回数

- `memory_turns` の初期値は100、`compression_percent` は20。未整理の確定経験が閾値に達した住人から、古い順に `max(1, floor(経験ターン数 × 割合 / 100))` ターンを選ぶ。0件なら対象なし。技術的圧迫の場合は閾値未達でも同じ割合式を使う。未整理経験が0件でも前要約があれば臨時整理の素材になる。この場合は確定範囲を据え置いたままヘッド版を更新できる。
- ネイティブサイクルは次の発話判断前に参加者の既存ジョブまたは通常整理を処理する。判断の文脈圧迫や送信前の元気最大容量超過に限り、素材があれば臨時整理を1バッチ追加し、ターンを再準備する。送信済みの発話判断や会話生成の失敗からのやり直しは行わない。
- 通常ジョブは深さ16、生成ステップ128。計数・素材サイズ・分割のガードも別に存在する。経験読出しは件数65,536・元ペイロード64 MiB、ステップ素材は4,096範囲・1 MiBの割当制限を持ち、復旧UIの新規生成承認は最大8回。波ごとの予約と実行ID固定を維持する。結果欠落・予算待ち・構成・進捗不足の理由はジョブ側で区別する。
- 会話の入力適合は `postpaid_context_fits` が生成本文のUTF-8バイト数÷4切り上げ＋出力枠で確認する経路を含む。公式計数が使える整理経路と、互換接続先のローカル近似は別。記憶整理は元気0でも必要に応じ実行でき、世界予算・承認は適用される。公に発話した本文による元気消費は記憶容量から独立している。

出典は [domain/memory.rs](../../../crates/mederium-domain/src/memory.rs)、[configuration.rs](../../../crates/mederium-domain/src/configuration.rs)、[generation2.rs](../../../crates/mederium-desktop/src/generation2.rs)、[native.rs](../../../crates/mederium-desktop/src/resource_driver/native.rs)、[resource_turn_runner.rs](../../../crates/mederium-desktop/src/resource_turn_runner.rs)、[復旧条件](../../../crates/mederium-desktop/src/memory/player.rs)、[ADR0023](../../adr/0023-public-speech-energy.md)。

## 50%の努力目標と出力上限

`range_text` はステップで選んだソース範囲を順に改行で連結する。該当範囲に入った前回要約・経験・途中要約が素材計測に含まれる。SOUL・WORLD・PLACE・参加者は素材文字列から独立し、送信する全リクエストには入る。厳密計数経路は専用の `memory-meter-v1` のフレームも計測し、互換の近似経路も計測用リクエスト表現のバイト長を使う。従って `source_tokens` を本文単独のモデル実測値とは扱えない。

計測結果を版・内容ハッシュと照合してステップへ凍結し、`max(1, ceil(source_tokens / 2))` を `sizeGoal.targetTokens` に渡す。出力トークン枠はモデル側の上限と実際の入力文脈を基準に調整される。50%の未達だけで拒否する処理はない。素材が収まらなければターン、イベント、文字境界の順で分割・統合し、どのステップもその時点の素材で目標を計算する。このため最終ヘッドに絶対上限は生じない。

出典は [runner.rs](../../../crates/mederium-desktop/src/memory/runner.rs)、[steps.rs](../../../crates/mederium-desktop/src/memory/steps.rs)、[resource_count.rs](../../../crates/mederium-desktop/src/memory/resource_count.rs)、[resource_model.rs](../../../crates/mederium-desktop/src/resource_model.rs)、[プロンプト仕様](../MEMORY_SUMMARY_PROMPT.md)。

## 変更面

選定・容量集計・最終候補の容量判定・新しい設定と移行状態は追加設計が必要。イベント投影と公開境界、版照合、ジョブと断片出典、ヘッド原子確定、復旧の承認、送信・精算は再利用する。通常UIの世界編集フォームでは旧100/20を引き継いで保存する。ZIPの往復は設計上の将来契約で、通常製品の既存機能として扱わない。 [世界編集](../../../ui/src/ResourceEditors.tsx)・[エクスポート仕様](../EXPORT_FORMAT.md)。
