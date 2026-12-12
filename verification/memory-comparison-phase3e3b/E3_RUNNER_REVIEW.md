# E3 固定素材ランナー調査と開始判定

2026-12-13（JST）。レビュー基点 `0c21543739c2619e95104056a449980712801646`、main `dc8f8acad91112cad385ab78940da63e0de2a8bf`。PR #138の既存worktreeで調査した。今回の承認は、同じ承認・計数証明・厳格予約の契約を両モデルの各試行で維持することを条件としている。

## E3-D0の結果

既存DeepSeek対照の固定経路は `http://gx10-707e.local:8888`、モデル `DeepSeek-V4.1-Flash-1017`、`reasoning.effort=none`、製品の入力計数 `Unavailable`、推論込み総出力保証は未確認。前回のランナーはこの経路とモデルを明示的に照合し、隔離DB上の固定経験や親要約をふだんの記憶整理処理に渡していた。利用量は実績の事後計上で記録し、容量を検証した。[前回の有限追加生成](CAPACITY_RETRY_8000_RESULTS.md) · [固定素材と対照結果](MODEL_COMPARISON_RESULTS.md)

今回要求された厳格経路には、以下の二つの境界がある。

1. DEV workerのHTTPS定義・モデル登録・承認はHTTPSを要求する。既存の707eのHTTP定義は入口で拒否される。
2. 互換Responsesで承認済みの推論能力を指定しても、DEVモデル契約は非公式経路の入力計数に `Unavailable` を要求する。仮のHTTPS経路に置き換えたオフライン試験でも、`OpenAIExactInputTokens` を指定すると拒否される。正規の計数証明がない厳格トークン予約では、生成の送信は拒否される。

既存の設定を保ったままAstra対応ランナーを増やすだけでは、707eを同じ厳格経路に通せない。設定値の書換えでは計数・総出力の根拠も得られない。今回の停止条件に従い、ランナー実装と生成の前で停止した。 [DEVモデル境界](../../crates/mederium-desktop/src/experiment/https.rs) · [実験の予約・承認](../../crates/mederium-desktop/src/experiment/admission.rs) · [ハーネス定義検証](../../scripts/experiment_harness/mederium.py)

## 既存処理と最小構成案

| 部分 | 再利用できる処理 |
| --- | --- |
| P1〜P3のソース | 既存のpreflightでP1・P2の凍結フレームを検証し、P3は過去の隔離DBを読み取り専用で再構成。SYSTEM・USERの正規化ハッシュ、親要約・対象範囲・努力目標を照合する。 [固定素材の検証](model-comparison/preflight.py) |
| 単独実行と通常整理 | `run_resource_memory_jobs` はネイティブの既存ジョブ処理。DEV公開の `advance` は観察ターンの操作であり、整理後に発話判断へ進み得る。固定素材専用の操作なら、単独ジョブのジョブID・隔離DB・実行期限を明示的に絞り、既存処理へ渡せる。 [記憶整理ランナー](../../crates/mederium-desktop/src/memory/resource_runner.rs) · [ターン経路](../../crates/mederium-desktop/src/resource_driver/native.rs) |
| 計数・承認・SHA・送信意図 | `ResourceGateway::count` が製品内の計数証明を作り、厳格予約と送信直前の照合がそれを使う。同じ凍結ペイロードで送信意図を保存し、実験アダプターも実際に送信するバイト列とclaimのSHAを比較する。E3の実装では、固定素材ごとに事前承認した生成SHA・計数SHAと照合してから既存アダプターに渡す必要がある。 [ResourceGateway](../../crates/mederium-desktop/src/resource_gateway.rs) · [実験送信アダプター](../../crates/mederium-desktop/src/experiment/admission/dispatch.rs) |
| 効用と費用の精算 | 製品の利用量正規化・世界予算・口座別精算、DEV側の価格根拠とUSD予約・精算を再利用する。結果を拒否しても正常な利用量は精算し、Unknown／Invalidの待機分を再送や概算で解放しない。 [価格根拠](../../crates/mederium-desktop/src/experiment/admission/evidence.rs) · [USD精算](../../crates/mederium-desktop/src/experiment/admission/pricing.rs) |

A案でモデルプロファイルを差し替えるだけでは、旧ランナーのHTTP・事後計上契約が残る。B案で公式Responsesのガードを追加しても、単独整理のライフサイクルと通常会話への進行抑止が必要。C案の固定素材専用DEV操作に、B案の固定SHA照合だけを付ける構成なら、Astra側は既存の正式な計数・送信・精算・容量検証を再利用できる。C案を設計上の推奨とし、通常製品へ新しい操作を追加する必要はない。既存707e条件の境界はA〜Cのどれでも残る。

現行の両モデル共通契約を維持する最小の次の条件は、707e対照に承認済みHTTPS経路と、同一入力を保証する実計数・総出力上限の根拠を用意すること。その根拠に対応する最小のDEV互換認可の設計と、保存済みP3対照の比較可能性の再確認が必要となる。既存707eの事後計上を対照だけに認める方法や、Astraだけを先行させる方法では、今回の両モデル共通の実行条件を改める判断が必要となる。

## 確認と判定

- E3-D0 **PASS**。固定素材の再構成と既存事前検証4件、ハーネス3件、DEV Rust 8件が通過した。追加した2件は、既存HTTPの拒否、仮のHTTPS互換経路でも厳密計数宣言を拒否することを確認する回帰試験。Astraの能力照合と、偽Responsesでの送信SHA一致、精算、正常／未確定／異常、本文拒否を既存試験で再確認した。
- E3-D1 **BLOCKED**。上記境界の変更が必要となるため、通常製品とDEVの実行契約は現状のまま。変更はDEV・ハーネスの試験と報告に限る。
- E3-D2 **PARTIAL**。既存経路の回帰および境界拒否は確認済み。固定素材をDEV専用操作から厳格予約へ接続する統合試験は、D1未着手のため未実施。
- E3-A **BLOCKED**、E3-B **NOT RUN（開始条件不成立）**、E3-C **NOT RUN**。E3-A最終判定前で停止したため、P3の到達可能な採点分母の固定、707eの実行時の配備・単独利用枠の確認は未実施。公式モデルや料金の再照会も今回は実施していない。前回の公式入力計数6,927／8,732／10,948は観測履歴として保持しており、実行用の計数証明に流用していない。
- 今回は推論サービスへの通信、生成、Embedding、費用が各0。原本・固定素材・過去成果物9,643ファイルのSHA-256差分0。容量遵守、状態更新、誤情報、正常な忘却、生成時間の新しい比較値は欠測。
- 現行 `summary-capacity-v1` の維持推奨を継続。新しいモデル品質の評価はなく、正式採用は保留。
