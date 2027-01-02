# #256 住人ファイルの平文 ZIP 統一 実装・検証記録

2026-12-25 JST。専用 worktree `codex/issue-256-resident-zip`、基点は main `262adab904f577375f186ff1d1fa0e2527a83ce0`。設計候補は別 worktree `issue-256-resident-zip-design` の `docs/design/RESIDENT_ZIP_DESIGN.md`（`fa81b37`）、#258 との境界は `codex/issue-258-world-transfer-design` の `WORLD_PACKAGE_TRANSFER.md`（`7292eaf`）と照合した。設計候補文書は本枝に未取込みのため、実装契約は [住人転送の共有実装契約](../../design/RESIDENT_TRANSFER_IMPLEMENTATION.md) の追記に記録した。

## 利用者決定と実装した契約

- 定義のみ・記憶付きの書出しと取込を平文 ZIP に統一し、保存名を `.mederium-resident.zip` にそろえた。合言葉の入力と CredUI プロンプトを廃止し、取込は「ファイルを選ぶ → プレビュー → 登録」の段数を増やしていない。
- 定義のみは `format=mederium-resident / scope=definition / formatVersion=1` を維持し、既存 ZIP と fixture の形式を変えない。
- 記憶付きは `scope=memory / formatVersion=2`、`intent=copy / snapshotVersion=1` とする。payload の `traits.json`・`memory/index.json`・`memory/short.jsonl`・`memory/h1.jsonl`・`memory/long.txt` は既存契約を再利用し、評価・元気・H1・本人位置・出典を維持する。
- 取込は manifest の `format / formatVersion / scope` で分岐し、別スキーマへフォールバックしない。旧 age v1 ヘッダー（`age-encryption.org/v1\n-> scrypt `）、記憶 v1 の平文 ZIP、その他の未対応の組は復号・変換・削除をせず `UnsupportedResidentFile` を返す。未知形式・破損・上限超過は `InvalidInput` とする。判定は最大側（12 MiB・8 entry・manifest 16 KiB）で行い、確定後は定義 2 MiB／3 entry／manifest 8 KiB、記憶 12 MiB／8 entry／manifest 16 KiB を適用する。
- 保存先ダイアログは両スコープで `.mederium-resident.zip` に統一した。開くダイアログは旧 `.mederium-resident.age` も選択可能にし、判定は拡張子ではなく内容で行う。
- UI は記憶付きの選択時に平文 ZIP・非公開記憶・本人が見聞きした発話の露出を掲示し、共有・同期フォルダへの保存は利用者判断と明記した。定義のみでも自由記述を共有することを明記し、取込の選択前と記憶付きプレビューで再掲する。
- `protection.rs`（age 入出力・Passphrase）、`dialogs.rs` の合言葉プロンプト、`age` 依存、`windows-sys` の `Win32_Security_Credentials` feature を削除した。`zip`・`tempfile`・`windows-sys` のダイアログ feature は維持した。ドメインのエラー型と SQLite schema は変更していない。

## 変更ファイル

- [archive.rs](../../../crates/mederium-desktop/src/resident_portability/archive.rs): 記憶 manifest を v2 化（`scope=memory, formatVersion=2`）、manifest ヘッダーの形式判定 `format_pair` を追加、`checked_entries` の版引数を明示化。
- [resident_portability.rs](../../../crates/mederium-desktop/src/resident_portability.rs): 平文 ZIP の入口 `decode_resident_file` と `RejectedResidentFile`、旧 age ヘッダー判定を追加。`Passphrase` と `ENCRYPTED_LIMIT` を削除。
- [remembered.rs](../../../crates/mederium-desktop/src/resident_portability/remembered.rs): 合言葉なしで記憶 ZIP v2 を直接書出し・検証する。
- [dialogs.rs](../../../crates/mederium-desktop/src/resident_portability/dialogs.rs): 合言葉プロンプトを削除し、保存拡張子を統一。
- [files.rs](../../../crates/mederium-desktop/src/resident_portability/files.rs): 記憶側の読取上限を 12 MiB の平文 ZIP 上限へ変更。
- [application/resident_files.rs](https://github.com/mikoto2000/Mederium/blob/a9efbf8e5aa59a6bbfe81e633b90a3686c25b7cf/crates/mederium-desktop/src/application/resident_files.rs): 書出しから合言葉を外し、取込を manifest 判定へ変更し、未対応を `UnsupportedResidentFile` として返す。
- [Cargo.toml](../../../crates/mederium-desktop/Cargo.toml) / `Cargo.lock`: `age` と不要 feature を削除（`zip 9.10.1`・`tempfile 3.27.0`・`windows-sys 0.61.2` は維持）。
- [ResidentFiles.tsx](https://github.com/mikoto2000/Mederium/blob/a9efbf8e5aa59a6bbfe81e633b90a3686c25b7cf/ui/src/ResidentFiles.tsx) / [ResourceApp.tsx](../../../ui/src/ResourceApp.tsx): 平文・共有範囲の警告、旧形式エラーの表示語彙を追加。
- テスト: `resident_portability/tests.rs`、`resident_portability/archive.rs`、`memory/resource_runner/tests/resident_file_lifecycle.rs`、`ui/tests/resident-files.test.mjs`、`ui/tests/resource-app.test.mjs`、`ui/tests/e2e/resource-app.spec.mjs` を更新。`protection.rs` を削除。

## 合成データによる検証結果

| 検証 | 結果 |
| --- | --- |
| 定義 v1 往復・形式維持 | Unicode/CRLF/PNG の往復、manifest が `scope=definition, formatVersion=1` のままであること、既存の破損・切り詰め・末尾追加・重複キー拒否を確認。 |
| 記憶 v2 平文 ZIP 往復 | `encode_captured_remembered` / `decode_remembered` / `decode_resident_file` で、評価・負の元気・暫定容量・H1・本人位置・出典・再書出しの由来継続を隔離 SQLite で確認。平文仕様としてファイルに私的本文が含まれることも確認した。 |
| 形式判定・旧形式 | 旧 age v1 ヘッダーは未復号で `Unsupported`、記憶 v1・未知版・未知 scope は `Unsupported`、未知 format・破損は `Invalid`。入力バイトが変化しないことを確認。 |
| 拒否・保全（既存回帰） | 既存ファイルの非上書き、同時公開1件、強制終了後の staging と確定名の保全、プレビューの期限・取消、取込の冪等・追加コピー・応答喪失後の再起動を確認。 |
| 住人まわり Rust（mock runtime） | `cargo test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --offline --locked resident_portability` は20件成功・1件既定除外。 |
| コマンド登録テスト（mock runtime 全体） | 449件成功・0件失敗・31件既定除外。 |
| ワークスペース全体 | `cargo test --workspace --locked --offline` は成功（`RUST_MIN_STACK=33554432`・`RUST_TEST_THREADS=2`・`CARGO_BUILD_JOBS=2`）。 |
| UI 単体 | `npm test` は67件成功。平文警告・定義のみの自由記述・プレビューの非公開境界・旧形式エラー語彙を確認。 |
| UI 形式・ビルド | `npm run format:check` と `npm run build` が成功。 |
| Fake Playwright（住人ファイル） | `resident files copy only after explicit registration and keep the source card` が1件成功（Chrome チャネル）。書出し時の平文警告とプレビューの再掲を確認。 |
| 製品・文書・起動検査 | `python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_tauri_startup.py`（4件）が成功。 |
| Rust 形式 | `cargo fmt --all -- --check` が成功。 |

- Windows の既定スタックでは既存の `approved_compatible_responses_assesses_stamina_and_publishes_speech_without_input_count` がスタック不足したため、`RUST_MIN_STACK` を引き上げて再実行した。この失敗は本変更の差分とは無関係な環境依存として区別する。
- ローカル原本は `.workflow-state/issue-256-*.log`、Playwright 結果は `.workflow-state/playwright-results/`。

## 未確認事項

- Windows 実 OS の保存・開くダイアログの実操作（拡張子付与、取消、既存ファイル競合、旧 `.age` 選択時の案内）と電源断時の平文 staging の扱い。
- #258 のワールドセット／観察バックアップの実装。本枝では形式と共通処理の境界を設計と照合しただけで、製品入口・世界ファイルは変更していない。共通基盤の切り出しは第二利用者実装時に判断する。
- 独立レビュー、実利用 DB、実 LLM、push、PR 作成、マージは未実施。
