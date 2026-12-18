# C5の現在のDEV実行・診断範囲（PR58）

現行G2の資源/判断/抽選/会計/回復を観測する`diagnostic-dev`を実装し、[形式](DIAGNOSTIC_TRACE_FORMAT.md)と[検証](../verification/resource-diagnostics/RUN_RESULTS.md)へ整理する。最終CI/main統合前の進捗は検証記録を正本とする。この節に続く旧モック/全DEV提案は履歴であり、今回すべてを採用・完成とした意味ではない。

専用の分析画面や通常版のdebug unlockを設けず、同じApplication/ResourceDriver/通常観察画面を別ビルドで使う。Memory Inspectorは独立したread-only版として残す。通常のUI/CSV/profileはDEV内部値を受け取らない。

```powershell
npm run build
cargo +1.99.1 run -p mederium-desktop --bin mederium-diagnostic-dev --features diagnostic-dev,custom-protocol --locked
cargo +1.99.1 run --release -p mederium-desktop --bin mederium-diagnostic-dev --features diagnostic-dev,custom-protocol --locked
```

これは起動方法の説明であり実API利用の許可ではない。初期のNative gate/能力確認/経路/OSキー/予算/明示評価と開始を迂回しない。Fakeはcfg(test)だけのraw wire差替えで、製品にFake/実APIの実行時選択を追加しない。

固定identifier`dev.mederium.simulation`で通常/InspectorからDB・lock・cache・log・OSキーを分ける。Debugはさらにworktree別、Releaseは固定simulation root。[保存先とnamespace](DIAGNOSTIC_TRACE_FORMAT.md)。旧DB・既存キー・他版のdataを自動コピー/移行/削除しない。

診断はこのDEV実行で既定ON、`MEDERIUM_DIAGNOSTIC_TRACE=0`で当該起動だけOFF。有限queue/rotation/欠損counter/開始終了を持ち、ログ障害は業務エラーへ返さない。性能計測は別設定（開発ビルドで既定ON、Releaseで既定OFF）で、[metadata-only profile](PERFORMANCE_PROFILE.md)を使う。通常版に診断変数/型/writerをコンパイルしない。

`python scripts/analyze_diagnostic.py <diagnostic JSONL files>`で完全性・判断省略・疲労/行動種別・用途/住人別usage・正常/失敗turn・own/other/user careを分析できる。runEndだけを全保持の証拠にせず、Unknown/欠損を0や現在状態から補完しない。理由の新規/履歴を区別し、生のSOUL/MEMORY/判断理由/LLM全応答は出力しない。5段階/500正常turn/trace ON/OFFとwriter障害/原文秘密除外・別承認の有限Alpha計画は検証記録を参照。

---

# 旧DEV設計・部分実装の履歴（現行C5範囲と区別）

# 開発者観測基盤

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。既存read-only Memory Inspectorを保持。実行診断は別compile-time diagnostic-dev/identifier/storeで既存UI/Driverを再利用し、新分析画面を追加しない。通常版から内部writerへ到達させない。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

R14/R15、ADR0013。確定: 専用ビルド/通常版除外/読取診断/ターンファイル出力。以下の具体方式は推奨設計、採否待ち。製品コード未変更。

## ビルド境界

Rust `developer-tools` feature（defaultなし）に専用DTO/query/イベント組立/コピー/trace writerとIPC handler登録をまとめる。`debug_assertions`やDebug/Releaseだけで判別しない。最適化DEVも可能。通常entryとDEV frontend entryを別にし、通常のmodule graphからdebug importを切る。tree shakingだけを除外保証にしない。Tauri capabilities/command permission manifestも別構成、featureとfrontend/ACL不一致はbuildを拒否する。実行時フラグ/環境変数/設定/隠しshortcutによる解除は設けない。

通常buildで診断snapshotを作ってから捨てることもしない。既存の会計/障害ログは維持し、公開snapshotと管理queryからprivate payloadを除く。DEV eventは既存turn/gateway/memoryの結果を観測する最小port、domainへファイルI/O/JSON/OS依存を持込まない。引数評価前からcompileで除外する。

## 識別と保存先（Q45）

Mederium DEV/[DEV]タイトル、別app identifier・appdata・Credential Store service namespace・process lock・trace pathを推奨。同じOS store参照を共有せず、通常データを自動移動/接続/再認証しない。既存dataは明示ZIP取込でPaused/guard/再同意を維持。OSごとのidentifier/保存先/キー移行影響はWindows/macOS/Linuxで別検証、今回は未実装。

## Debug UI

O03はDEV-Turns、O04はDEV-Agents/Memoryへ歴史的対応を保持。別window推奨、readonly。Agents: SOUL/energy/本人state/summary/raw/ranges/revision/実効LLM/binding/budget。Turns: 時刻/対象/参加抽選/意思・欲求・架空理由/重み・既存乱数/結果。LLM: execution/provider request ID/用途/入力出力（任意）/model・adapter・price・default revision/usage・費用根拠/予約精算/欠落。Memory: seed/追加/圧縮前後/失敗/coverage/revision。World: 背景/参加者/scheduler、未実装stateは未実装表示。

タブ/agent/turn filterは保存済みread modelだけを読む。画面closeでsimulationを止めず、表示でLLM/乱数/予算/記憶を変えない。強制編集/step/巻戻し/秘密/非公開chain of thoughtの取得なし。reasonはキャラクターが出力した架空理由として表示する。

## 発送と障害

確定した業務結果から診断イベントを生成し、bounded queueへ送る。trace失敗で業務commit/抽選/料金を変えない。overflow/ディスク不足/権限エラーは欠損カウンタとDEV警告、再送LLMなし。通常saveとtraceは別、trace完成を業務commitとしない。仕様は[トレース](DIAGNOSTIC_TRACE_FORMAT.md)。

検証: 通常/DEV×debug/releaseの4構成、bundle import/文字列/command registry/ACL不在を照合、直接debug IPC呼出拒否を実機確認。両構成で同じfake LLM/時計/乱数入力に対し会話/抽選/予算/記憶/乱数消費を比較。compile成功だけで非混入合格にしない。

## Phase 4 の限定実装

冒頭の具体方式未採用/製品未変更は設計時点の記録。Phase 4の明示実装依頼で、記憶の読み取り専用検査に必要な `memory-dev` / 独立entry / 固定別保存先 / 別OS資格情報namespace / 3 read IPCだけを実装した。通常版ではcollector/DTO/handler/frontend/権限をcompile時に除外し、DBを作成せず既存のDEVコピーのみread-onlyで開く。全DEVタブ・live trace・JSONL・exportは将来の4.5Aであり未実装。[手順](../verification/phase-4/DEVELOPER_INSPECTOR.md)、[ADR0013](../adr/0013-observer-and-developer-builds.md)。


## 2026-11-30: 予算・料金診断の追加

独立memory-inspectorの住人詳細へ活動口座・B/付与/消費/予約/繰越/available/元気、金銭方針、adapter、方式試験根拠、直近料金source/amount/reasonをread-onlyで表示する。件数上限と切捨て表示を持ち、生snapshot/資格情報を返さない。通常app-shellには同Inspector DTO/commandを公開しない。JSONL全体は計画のまま。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## AOD調査で確認した不足

現行はmemory-inspectorの限定read-only機能であり、turn全体/参加理由/重みと既存draw/候補除外/全用途usageの分析やJSONL writerは未実装。既存のactivity処理段階を住人の公開行動へ転用しない。[設計の観測表](AMBIENT_OBSERVATION_DESIGN.md)で、既存DBにある事実と今後の記録を分けた。

追加の観測では保存済み/既存処理値だけを使い、LLM/RNG追加0、秘密を受け取らない型allowlist、未確定/commit/欠損の識別、通常版非混入を条件にする。行動導入後は前/提案/確定値と採否codeをDEVだけへ。readerやwriter追加は今回未着手。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


[IMP-041性能ログ](PERFORMANCE_PROFILE.md)はADR0018の限定例外として通常版にも存在する。DEVのread-only agents/detail/stepはSQL取得時間のみ同じ性能ログへ記録し、取得した本文・内面・記憶・診断値を渡さない。DEV診断JSONL全体の実装/完成を意味しない。
