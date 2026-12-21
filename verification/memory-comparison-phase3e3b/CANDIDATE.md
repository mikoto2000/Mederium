# Candidate

- 正式採用後の基点 `a3a488153c78b207c810fa5dc9679b9a0a1484bd`。
- SYSTEM は `summary-capacity-v1`。SHA-256 は `85dfd01d63d024a2bcf3416f856b7159c3e2acddf84f59606cec6dd1b2cbfcfe`。
- 通常整理は本人の短期容量到達時に、残量が半分以下になる最小の古い接頭列を対象とする。長期容量は厳密な確定上限。初回努力目標90%、容量超過時の追加生成の目標は初回目標と容量の80%の小さい方で、適格な場合に同一ジョブで最大1回。
- 容量は `memory-utf8-v1` で測る。UTF-8 バイト数を4で割って切り上げるモデル非依存の推定単位。プロバイダーの実トークンや世界の利用予算は別に記録する。
- [固定容量](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/CAPACITY_MANIFEST.json) は主要評価で3反復とも同一だった T14 の先頭の精算済み完全結果。短期・長期とも段階1、根拠は `supported`、容量は8,000／4,000。再評価や軸別の結果合成は行わない。
- 隔離DBの再現ではターン114に経験1〜58が最初のジョブに入った。

記憶整理には Responses API の `reasoning.effort = "none"` を使う案。記憶特性評価 v2 の再評価が別途承認された場合は、接続先の既定推論を使う。[共通条件と停止条件](APPROVAL.md)。
