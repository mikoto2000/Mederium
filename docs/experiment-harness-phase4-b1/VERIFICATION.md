# 検証

2026-12-13 JST。Windows x64、Rust 1.99.1、Python 3.12。合成素材と既存の Fake または隔離ループバックを使用。通常利用の DB・実資格情報、固定旧 Baseline、既存の研究素材は検証対象外。

|ステップ|Red と Green の証跡|コミット|
|---|---|---|
|B1-1|旧履歴を持つ通常 SQLite は拒否前に保全ファイルを作成。独立形式で現行・旧版とも7変種を副作用前に拒否。両版の正規 DB open／再 open 成功|`88c42ab`|
|B1-2|検証なしの拒否実装で正例が失敗。型付き検証後、共通ベクトル、型・来歴等の負例が成功|`35b1a50`|
|B1-3|導入未実装で正例が失敗。隔離公開、同一操作の receipt、異なる操作の拒否、再起動と未完了隔離が成功|`81519f0`|
|B1-4|旧 DEV は研究 hello を返せない。新 DEV では合成導入と再起動、Native の禁止操作群、正規起動による再 open の拒否を確認|`1ed5b00`|
|B1-5|正規 checkpoint を対照とし、実 worker が確定した研究容器に差し替えた場合に、現行・旧 DEV の Native restore と CLI fork を拒否。意図書込み、staging、公開の各境界で障害を注入|`6a457ca`、`d6a1638`|

## 実測結果

- 通常 Rust workspace は終了コード0。製品ライブラリは254件成功、23件は既存明示実行用の除外。既存の移行・復旧・会計と新しい形式試験を含む。
- 最終 Rust 差分 `8a99692` のフィルターなし DEV ライブラリは292件成功、16件除外。500・600ターンの Native Fake 境界、loopback TLS の予約・中断、401ページの保全を含む。
- 最終の出典 ID 衝突対策では Red で世界 ID の流用を再現し、Green で研究 Rust 6件が成功（`8a99692`）。Python／Native の ResearchSeed 4件も成功。意図同期前後、staging同期後、公開後の応答消失、実際の staging open 失敗、owner競合、確定後の入力差し替えを検証。
- Native worker 統合15件成功。通常オプションの Python ハーネス回帰は58件中56件成功、600ターンの明示オプトイン2件はこの実行では除外。Python の500＋100長時間オプトインは成功。正常600ターン、境界観測24件、checkpoint 500・600、停止 checkpoint からの fork、整理7件、Fake 952要求・38,080トークン、保留0件を照合。250＋250＋100の追加回帰も成功。同一試行で正常600ターン、境界観測24件（住人別の独立 SQL 監査を含む）、checkpoint 500・600、整理24件、Fake 2,330要求・93,200トークン、保留0件を確認。個別に完走済みの500＋100を重複実行する前に、長時間 discovery を終了した。
- 通常 Tauri バイナリ構成のオフライン型検査は成功。通常 feature で DEV バイナリを指定すると Cargo が feature 要件で拒否。DEV の型検査と整形、Markdown 347件のリンク・製品境界検査、差分検査は成功。Clippy は終了コード0。差分外の既存警告4件を記録した。
- Python capability 検証の追加 Red では JSON の `true` を数値1として受理し、Green では版の型と capability リストの要素・重複を検査して拒否。`e951a2e`

## 再現コマンド

```powershell
$env:RUST_MIN_STACK = '8388608'
cargo +1.99.1 test --offline --locked -p mederium-desktop --test research_format_open -- --nocapture
cargo +1.99.1 test --offline --locked --workspace
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib
cargo +1.99.1 build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
$env:MEDERIUM_TEST_WORKER = (Resolve-Path target/debug/mederium-experiment-dev.exe).Path
# 旧版の照合時のみ MEDERIUM_B1_LEGACY_WORKER を旧版の隔離ビルドに設定
python -E -s -B -X utf8 -m unittest discover -s scripts/tests -p 'test_research*.py' -v
$env:MEDERIUM_TEST_600 = '1'
python -E -s -B -X utf8 -m unittest discover -s scripts/tests -p 'test_experiment*.py'
cargo +1.99.1 fmt --all -- --check
cargo +1.99.1 check --offline --locked -p mederium-desktop --features experiment-dev
cargo +1.99.1 check --offline --locked -p mederium-desktop --features app-shell --bin mederium
python -B -X utf8 scripts/check_docs.py
git diff --check
```

版固定と旧版同等条件は [永続形式](PERSISTENCE_FORMAT.md) を参照。実測した旧 DEV worker SHA-256 は `9cef435a9e879528129ec59a4b92e632673555337f9b607a9446f06e1ea43984`。この旧 worker は互換性試験用の隔離ビルド。現行の DEV worker（Rust 差分の最終コミット `8a99692`、通常とは別の `target/b1-final` を使用）の実測 SHA-256 は `f262aff207ce7cdb9a6069127db03916bd09711e221d08ef25000b5ccf82912b`。

## ローカル証跡

専用 worktree の `target/b1-evidence/` に、両版の実 open、導入障害、Native、通常 workspace、DEV、Python 回帰の主要出力を保存。合成600ターンの追加作業領域、バイナリ、DB 本体は専用 worktree または専用試行領域にあり、Git に登録しない。既存設計の B1 見積もりは5〜10人日。今回の時刻と変更規模はコミットで追跡し、人日としての実績換算は行っていない。

## 計測境界

正規 open では DB 全バイトと副生成物を比較し、所有ロックの生成・不変・解放を独立測定した。研究の Native pipe では拒否前後の全試行ファイルの内容を比較した。排他中の `owner.lock` はバイト比較から除外し、所有・解放は別に試験する。正規 restore の宛先に SQLite が生成されないことも検査する。receipt の実行・ターン・整理・会計増分は0、usage は未報告。研究 worker に通常の dispatch／台帳／資格情報を渡す構成がないことを確認した。

台帳 open・資格情報保管・grant・lease・送信口をそれぞれ独立監視する専用フックによる IR-06 一式は未実証。通常版の Tauri invoke 登録表に汎用 DB 取込み・checkpoint restore は存在せず、対応する通常版の取込み起動試験は対象外。旧 DEV の restore は研究固有の名前空間を拒否。確定容器を正規 checkpoint の状態ファイルへ差し替えてファイル digest を合わせる試験は現行・旧 DEV で実施した。Native は `IncompatibleSnapshot`、CLI fork は `ArtifactDigestMismatch`。fork のローカル手続 journal は既存挙動どおり残るが、両入口とも宛先の G2 DB を作らず、元の checkpoint も変化しない。通常の利用者保管や実環境を参照する試験は実施しない。実 LLM、有料 API、計数、モデル一覧取得、実サービスへの接続は各0件。
