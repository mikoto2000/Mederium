# Phase 2 自己セキュリティレビュー（作業中）

対象: R02/R03/R04/R05/R07/R09/R10/NFR01、AC02/03/04/07/09/10/27/28/32。自己レビューは外部承認や全gate達成とは区別する。

| 境界 | 確認 | 残件 |
|---|---|---|
| domain/engine | 時計/RNG入力、純粋Scheduler/TurnMachine、本人投影と他者sentinel、偏りのない抽選 | P4 active memory/圧縮 |
| IPC | 13業務command、raw secretはdurable Changeに含めない。MockRuntimeで許可/拒否を実登録に照合 | release実WebView全行列、G1は閉鎖 |
| 管理 | 対象別accepted/applied revision、FIFO、冪等receipt、失敗依存、失敗した新規targetのpreviewなし | 全容量障害/復元matrixは後続 |
| 公開 | 待機テーマ/入退出は実turnへだけ移送、在席budget0にも経験、発話最大1、私的eventと終端は同一transaction | DB待機の注入試験PASS、実S3待機試験は未実施 |
| gateway/予算 | mock専用有限口座、予約→永続意図→実行、既精算/Unknownを分離。同execution再送なし | 実HTTP/日次月次/価格/全scopeはP3 |
| Windows | OS CSPRNG、owned HWNDのpower登録/破棄、Driver最後の参照までdatastore排他、close新規dispatch拒否 | Windows X64/S3の4caseと連続mock実UI PASS。未検証OS/CPU/配布はG6を維持 |
| UI | Reactはnative値とallowedControlsを表示。text escape、技術時刻/予算をLLM contextへ渡さない | 全26画面/a11y/配布は後続 |
| 依存 | windows-sys 0.61.2の必要featureを既存lock packageへ追加。MIT OR Apache-2.0の実ファイルを確認 | Linux既知glib問題/全NOTICEは従来gate維持 |

検出して修正した指摘: 書込みtransactionの取得待ち前だけのepoch確認を、取得後のchecked commitへ変更した。取得待ち中の変化を再現したSQLite試験1 PASS。実OS試験とは別に記録する。未検証の連続実行/実LLM/資格情報を解放して進めない。

実キー/有料API/製品の実LLMは0回。完了済みLAN隔離試験を製品から再実行しない。結果は[実行記録](RUN_RESULTS.md)。

追加の検出事項: GUI featureなしのtest exeにもpower adapterのCommon Controls v6依存が入るため、manifest条件をWindows全体へ修正した。初回CIの0xc0000139と、GUI-featureだけの検証漏れを実行記録へ残す。実S3の4case PASSだけでCI失敗を無視してマージしない。

最終接続: G2の実機結果を記録し、Windows x64でpower登録成功後だけ固定mockの連続操作を有効化。通常Driver/MockRuntimeはclosedのまま、gateを開くIPCは追加しない。GUI-feature全workspace66 PASS/3 ignored、通常feature64 PASS/3 ignored、Clippy/build PASS、native Resume→自動turn3/4→Pausing→Paused/turn5→設定180秒復元→再起動Pausedを確認。実機の対象範囲とG1/G3以降の未達を区別し、未検証の実LLM/資格情報を有効化しない。このWindows有効経路で未対処のCritical/High指摘は検出していないが、第三者承認や全OS保証を意味しない。
