# ADR0012: Phase 0 の実測範囲と条件付き移行

日付: 2026-11-28。状態: 技術判断として採用。製品機能の利用開始・Phase1実行は未許可。

## 背景

追加H-08/09・M-08〜10の設計を先に修正し、[Phase0報告](../verification/phase-0/SUMMARY.md)の隔離probeを実行した。WindowsでOS store/SQLx/reqwest/Tauriの成立性を確認した一方、製品統合・他OS・実LLM・実sleepは未確認。Linux推移依存glibにunsoundnessがあり、全OSを一括GOにはできない。

## 判断

3crate/domain純粋/actor/ApplicationServiceと既存ADR0010/11を維持する。Phase1はCONDITIONAL GOとし、domain/ports/fake/Windows基盤から着手可能。ただし今回開始しない。SUMMARYのG1〜G6で秘密・会計・連続実行・通信・記憶・復元・各OSを個別に解放する。未実装製品の安全性がprobeで証明されたとは扱わない。

Windows keyringはcore1.1.0/store1.1.0を候補に、明示target/Local persistence/同一entry直列化。Tauri2.12.7のAppManifest custom command permissionと最小capability/CSPを候補にする。SQLx0.9.1/reqwest0.13.5をnativeだけへ隔離。lock/feature/licenseを製品採用時再確認する。通常テストはfake/loopbackで実LLMを呼ばない。

Linuxはglib問題を上流修正版・検証済patch・到達性/緩和審査のいずれかで解決し、実機検証するまでnative実行/配布を解放しない。GTK3依存へsemver非互換なglib0.20を強制上書きしない。OS要件を撤回する仕様変更は人間判断に戻す。

## 比較

全体GOは未検証機能を安全と誤認させる。全体NO-GOはI/OのないdomainとWindows成立性まで否定し、問題の影響範囲と一致しない。従ってWindows基盤・fakeだけを先行し、重大な未確認機構は製品の当該操作を閉じたまま検証する。

## 影響・見直し条件

実装計画へG1〜G6を追加する。依存問題/秘密返却/原子性/guard迂回/元データ損失が製品試験で判明したら、そのgateは閉じてNO-GOへ再判定。未測定timeout/文脈/並列/圧縮上限を正式値へ昇格しない。同梱profileもDoc/Mock/Unknownを区別し、料金不明・旧価格で有料実行しない。
