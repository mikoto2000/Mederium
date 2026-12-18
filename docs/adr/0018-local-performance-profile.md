# ADR0018: 通常Releaseでも起動時選択できるローカル性能計測

- Status: Accepted (2026-12-01)
- 根拠: [今回依頼Phase A](../development/PERFORMANCE_ENERGY_TASK.md)、IMP-041 / R15 / AC70〜72

ADR0013のDEV分離を維持し、通常版に許可する診断を固定operation・単調時計・UUID識別子の性能計測へ限定する。本文・理由・内面・記憶・元気・抽選の値を渡せない独立writerを採用し、IMP-007の完成を前提としない。有限channel・固定リング・専用threadを使用する。起動設定は `MEDERIUM_PROFILE=1` でON、`0` でOFF。未指定時は [#173](https://github.com/mikoto2000/Mederium/issues/173) により開発ビルドでON、ReleaseでOFF。生成通信の実測区間、実効タイムアウトと終了理由を固定フィールドで記録する。stdout/rendererへのpayload返却、実行時のDEV解除、外部telemetryは作らない。

代替の引数方式はTauri dev/各OSの引数転送が増えるため今回は採用しない。全SQLや全UIイベントのtraceは過剰なので業務境界に絞る。disabledのheap allocationを避けるため既存pin-project-liteのpin射影でFutureを一つだけ保持する。副作用を追加するdomain APIの変更は不要。

[ログ契約と制限](../design/PERFORMANCE_PROFILE.md)。Phase B/Cの採用内容・実装完了をこのADRから推定しない。
