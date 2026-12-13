# 研究要求との突合

## いつの証拠か

表は調査時点の実装の判定。D01〜D12 によって採用した対応方針と段階分けは [利用者判断](DECISIONS_REQUIRED.md) に記録した。

[引継ぎ時の計画](https://github.com/mikoto2000/Mederium/blob/b200683a400c393aaff151f29f137c606ccf19f2/verification/memory-comparison-phase3e3b/OBSERVATION_EXPERIENCE_EVALUATION_PLAN.md)・[実行前結果](https://github.com/mikoto2000/Mederium/blob/b200683a400c393aaff151f29f137c606ccf19f2/verification/memory-comparison-phase3e3b/OBSERVATION_EXPERIENCE_RESULTS.md)・[E11-A/B](https://github.com/mikoto2000/Mederium/blob/b200683a400c393aaff151f29f137c606ccf19f2/verification/memory-comparison-phase3e3b/CONTINUITY_ORIENTED_RESULTS.md) を区別する。E11-A/B の保存済み素材による継続性・保持は観察体験の実証ではない。R は採点資料を参照した研究用の上限比較。通常運転で到達可能な選択方式として扱わない。

引継ぎ時点の公開 #138 は b200683。Stage 0 の隔離・入力・評価票は PASS、Native 専用 E2E は PARTIAL。24分岐の fixed_input は受け渡し用。Stage 1 は0/3で BLOCKED、Stage 2 と人手評価は未実施と記録されている。この時点の阻害要因と、その後の独立経路による結果を別記する。

|引継ぎ要求|現行 DEV の判定|main で既に使えるもの|不足と設計先|
|---|---|---|---|
|Gap-01 固定時点から正規進行|未対応|定義登録、正規復元、通常の Native サイクル|Fresh は空、restore は正規 DB だけ。研究入力の検証・投影・導入 receipt がない。[初期状態](INITIAL_STATE_AND_BRANCHING.md)|
|Gap-02 HTTPS 前提|対応済み|意図した承認・固定宛先・最終予約|HTTPS を維持。環境適合は未確認。HTTPS の再開発は不要|
|Gap-03 別ホスト HTTP|未対応|通常製品の LAN 経路と明示同意|DEV のソケット許可と両立しない。localhost 例外では届かない。[選択肢](TRANSPORT_OPTIONS.md)|
|Gap-04 90件・wire・時間・先行完了|部分対応|実験共有の総量、実 wire、価格、期限、未解決保留、署名付き資源制御|用途別共有枠・順序、残り時間、個々の生成終了と精算の合流がない。[実行方針](EXECUTION_POLICY.md)|
|Gap-05 追加送信禁止|部分対応|用途 allowlist、製品の補正判定・出力検査|同一用途内の理由と親が必要。通常評価を省略する目的で製品判定を無効にできない。[接続点](ARCHITECTURE.md)|
|Gap-06 過去と実績の分離|未対応（研究起点）|checkpoint 来歴、観測 v3、元出典検証と会計|与件の履歴・能力と正規確定行を分け、集計起点を持つ。[来歴](ARTIFACTS_AND_EVALUATION.md)|

引継ぎ順に対応。各機能の対応度と回帰根拠は[現行機能](CURRENT_STATE.md)で個別に判定した。

## 研究側だけで進んだ点

2026-12-13 JST の文書更新時に公開 #138 の HEAD が 248a2e1d2a5ba75331d21489085a66b2fe4b4619 であることを再確認した。[公開された E11-C1 技術結果](https://github.com/mikoto2000/Mederium/blob/248a2e1d2a5ba75331d21489085a66b2fe4b4619/verification/memory-comparison-phase3e3b/OBSERVATION_EXPERIENCE_RESULTS.md) によると、独立経路で24分岐すべて、正常30ターン、判断60件・発話29件、正常沈黙1ターン、合計89生成、利用量553,612トークン、残存生成0。人手による観察体験評価は未実施。通常 Native の永続化・承認・最終予約・精算・長期運転の統合証拠には数えない。main の拡張は引き続き必要で、研究側と相互に着手条件を追加しない。

- 167f5ef の `crates/mederium-desktop/examples/e11_semantics.rs` は build_scene、Turn、FrozenResourcePayload、uniform_below_u128 等を利用。独自の commit がメモリ上の場面を更新する。正規 G2 への初期導入や通常 NativeCycle 全体の再利用を実証していない。
- 同版の `verification/memory-comparison-phase3e3b/observation/run_direct.py` は capsule、verified_wire、run_branch、LiveMonitor.before/after と独立送信を結合。固定入力の検査、話者の対応、送信前後の完了確認という要求に具体化がある。独立した HTTP 送信、ローカルの gate.complete と DEV 外部台帳の会計・解放には同等性の証拠がない。
- 0829211 までの test_run_direct.py に相手当選、沈黙、2ターンの可視性、判断・発言失敗、別分岐非継承のループバック試験がある。cecffda の追加考察を方式採用と解釈しない。研究用 runner が進んでも main の Gap-01〜06 の差分は残る。

移行前に、4-B/C の入力と公開状態、4-D の理由付き予約、4-F の先行通信の終了証拠、4-G の元出典照合を揃える。移行候補は検査仕様・失敗反例・匿名化要件・完了証拠フォーマット。移行する場合は元の入力、正規化規則、コード版、投入順、応答と結果 digest を固定し、再生で同じ入力・公開射影・使用量を比較する。対応不能な証跡は出典付きの旧形式で保持し、G2 実績や承認には変換しない。H/R/M の構築、採点キー、独自 commit、特定機器の監視値、独立送信は共通化しない。変換・実運転は別判断。
