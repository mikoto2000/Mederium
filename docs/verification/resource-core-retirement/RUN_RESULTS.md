# C4b-4 共有Memory・旧財務層の整理

base main6b5efa3726420236f2a276ed2291aea000ddb17f。依頼全体の残るC4/C5を継続する。旧DB互換/移行や実LLM/有料APIは追加しない。R29〜32/AC77〜94、IMP-043/026/031の後継仕様に合わせ、現行G2の保護を確認して責務ごとに旧層を撤去する。

## Memory保全の移植と再評価不足の修正

[対応表](MEMORY_MAPPING.md)に旧26試験の保護と現行の後継を記録した。100→20の原文選択/他住人非公開/非削除、閾値とpressure、住人/場の変更でのモデル操作前停止、frontier revision CAS/Prepared後の書換拒否、完了済み無経験turnの非通信head更新、巨大sourceの読込拒否/明示再評価をG2で検証する6件を追加した。過去のSQL turnは保存fixtureであり500正常ターンの証拠ではない。

最初のportはtest import不足のコンパイル失敗を修正した。その後5件成功。巨大source試験は現行G2の再評価reviewがGateClosedになる実際の不足をRed（5pass/1fail）確認した。再評価だけは古いsource本文を読み込まずmetadataで照合し、通常Continueの上限/本文hash検査は維持した。Greenは6件成功、既存resource_recovery12件成功。新依存/schema/実APIなし。Native/proof全targets Clippyと通常frontend buildも成功。全体統合は後続で実施する。
