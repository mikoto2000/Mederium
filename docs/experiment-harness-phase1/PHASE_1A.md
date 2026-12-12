# Phase 1a DEV worker と初期化

## 起動

Windows x64 の専用ワークツリーで実行する。

```powershell
cargo build --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
cargo build --locked --release -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
```

現行workerでは `--definition-contract` で対応する製品定義版を照会する。通常起動は製品定義版、実験 ID、試行 ID の順で、IDは小文字ハイフン付き UUID を使う。[現行の契約](../experiment-harness-phase3a-regression/DEFINITION_CONTRACT.md)

親プロセスから標準入力・標準出力をパイプで接続する。標準エラーを診断用に別に受け取る。起動エラーは固定コードを標準エラーに返し、終了コードを非ゼロにする。

## 保存と起動後の状態

Windows の Known Folder API が返す固定ローカルドライブの `LocalAppData` を基点とする。試行ディレクトリは `dev.mederium.experiment/experiments/<experiment-id>/trials/<trial-id>`。祖先を順に固定し、reparse point を拒否する。専用ディレクトリの保護 DACL と所有 SID を照合し、試行の新規作成と OS ファイルロックで競合を拒否する。試行 ID は同じ親実験で再利用できない。プロセス異常終了後に残った試行の調停は Phase 1b の責務。

初期化は親が承認した定義の選択、digest の一致、入力型と製品の定義検証を前提とする。利用許可の判断は親の責務。初期化操作は定義のスナップショットを受け、G2 の世界・場所・住人登録を一つのトランザクションで確定する。新規 DB のターン・公開/非公開イベント・経験・記憶ソース・実行証跡が空であることを確認し、通常と同じ `ResourceDriver` を Paused で構成する。初期化に失敗した試行は Blocked になる。

## 設計・要件との対応

- EH-D01 は専用 feature と継承した標準入出力の JSON Lines で実装。通常と他の DEV 用 feature との併用はコンパイル時エラー。
- EH-D02 は新規試行への定義再登録で実装。元の製品保存先を開く操作を持たない。通常と既存 DEV の資格情報 namespace による誤参照を防ぐため固定の実験 namespace を追加した。Phase 1a の操作にキーの登録・読出しは含まれない。
- R08/R09 と AC09/16/28 は経路および資格情報境界。Phase 1a は操作の許可リストは初期化・状態照会・終了に限定し、実 API の送信権限は Phase 2b で扱う。R14/R15 と AC39/44 は通常と DEV のビルド・観測境界。R23/AC45/55 は新規試行の空の記憶と初期化。R29〜33/R35/R36/R38 と AC77〜100 は同じ G2 保存、Native 実行、会計契約を Fake 比較の根拠に用いる。
- Windows MVP のみを実装。Windows の隔離を提供しないターゲットの worker ビルドは拒否する。既存の `windows-sys`（MIT OR Apache-2.0）と `uuid`（MIT OR Apache-2.0）の feature を追加し、パッケージ追加はない。
