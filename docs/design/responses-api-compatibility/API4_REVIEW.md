# API-4レビュー対応と最終検証

レビュー基点は `ff7d43b5acb74aa1f56f3d403f2c9ae24a59dfa2`。比較対象のmainは `cf81bdc999b550529883b76c6803a1be6b9af6f0`。PR #144の既存ブランチと専用worktreeを使用した。

## R6〜R8

- **R6 対応済み。** 公式の `usage.input_tokens_details.cache_write_tokens_details` は省略可能。存在する場合の内訳は30分の `ttl_30m_tokens` と12時間の `ttl_12h_tokens`。実装、正負のfixture、設計、実装報告の表記を照合した。誤記は実装報告に1箇所あり、文書を修正した。公式パーサーが使うフィールド名と検証ルールは維持した。 [OpenAI Responses APIリファレンス](https://developers.openai.com/api/reference/resources/responses/methods/retrieve) · [公式のキャッシュ内訳例](https://developers.openai.com/api/docs/guides/prompt-caching)
- **R7 対応済み。** 旧フラグと新しい集合をORで判定すると、集合から非推論を解除しても旧フラグが許可を復活させることを再現した。現行設定では `ConfirmedReasoning.efforts` が正本。集合のない旧行だけ `ResponsesNone` を非推論と解釈する。UIは旧版の能力をチェック欄で表示し、編集時に `support=unknown` として保存する。最後のチェックを外した場合は集合を省略する。非推論を使用中なら用途の変更後に保存できる。新旧形式が同居する設定は集合を優先し、従来どおり `Unsupported` と集合の併記は拒否する。ネイティブの保存・ロード・DEV定義とUIで照合し、既存の版付き固定ペイロードや歴史行は変更しない。
- **R8 対応済み。** API-3では、互換経路がTTL詳細の再デコードに失敗した場合に詳細を省略扱いにしていた。例えば、有効なJSON数値の形をした `1e400` は元のデコーダーではInvalid、API-3の互換Responsesでは入力内訳を被覆済みと扱えた。同じ経路を使うChatにも影響する。公式と互換の入力内訳型を分け、互換側にはAPI-3以前のSerdeデコードと被覆規則を復元した。R7・R8は再現テストの失敗を確認してから修正した。

### 互換ResponsesとChat Completionsの比較

表は報告総量を省略した場合の判定。API-3前と今回修正後は同じ。同じ58条件をAPI-3前の隔離スナップショットと修正後のコードの両方で実行した。書込とTTL詳細の組み合わせに加えて、入力詳細直下の未知フィールドも確認した。Chat Completionsで報告総量が利用できる場合は、既存の総量採用規則を維持する。

| TTL詳細 | 書込省略 | 明示null | 0 | 正値 |
| --- | --- | --- | --- | --- |
| 省略 | Known | Known | Known | Unknown |
| 明示null | Known | Known | Known | Unknown |
| ゼロ内訳 | Unknown | Unknown | Known | Unknown |
| 正の内訳 | Unknown | Unknown | Unknown | Unknown |
| 片方の欠落・未知の詳細 | Unknown | Unknown | Unknown | Unknown |
| 数値範囲外の詳細 `1e400` | Invalid | Invalid | Invalid | Invalid |

## 最終照合

承認済みのD1〜D4、R1〜R8、API-3a〜API-3cの終了条件を照合した。旧DefaultとNonReasoningのワイヤ、Astra相当の `low`、用途の独立性、能力の失効・解除、版付き送信意図と固定バイト列・生成SHAを確認した。フェイクResponsesと隔離SQLiteで正のキャッシュ書込、異常利用量、成功本文による昇格防止、本文拒否と精算の独立性、事後計上・厳格予約・訂正の一度だけの反映を確認した。中断・再開・容量超過時の有限追加生成は既存の回帰テストで確認した。追加依存や資格情報を含む出力の追加はない。

## CIとマージ判断

GitHub Actionsはリポジトリ全体では有効。登録済みのDocumentationとProduct Foundationはどちらも `disabled_manually`。PRイベントにドラフト除外の条件はなく、DocumentationのPR変更パスには今回のMarkdownが該当する。push側はmainが対象なので、作業ブランチへのpushは対象外。CIはNOT RUN。GitHubのブランチルール・保護のAPIはプラン制限で403となり、必須チェック設定は取得できなかった。 [GitHubのPRイベント仕様](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#pull_request)

READMEに記録されたローカル検証・レビューによる代替運用を適用する場合も、最新headの承認と通常のマージ判定を確認する。ホストCIの成功は記録しない。E3は保留。マージ後のPR #138でmain取り込み、隔離プロファイル、入力上界、凍結ペイロード・予約・精算、実験側10 USD制限と利用承認を照合する。

## 回帰実測

| 検証 | 結果 |
| --- | --- |
| Rustワークスペース | 502件成功、既存ignore 23件。前回よりR7・R8の2テストを追加 |
| DEVライブラリ・隔離worker | DEVライブラリ286件成功、既存ignore 16件。隔離worker 15件成功 |
| Tauri IPC・起動・DEV連携 | 通常IPC 4件、DEV IPC 1件、起動3件、Pythonと隔離worker・ローカルHTTPSの連携11件成功 |
| UI・ビルド | UI単体53件、画面操作・レイアウト18ケース成功。通常版とDEV版のフロントエンド、Windowsネイティブの開発プロファイルでビルド成功 |
| 文書・境界 | RustとUIの書式、文書・リンク、製品および通常版／DEV版の境界、退役契約36件、バックログ12件、隔離probe 3件、差分検査が通過 |
| 厳格Clippy | 同じツールチェーンと引数でレビュー基点・変更後を実行。両方で `resource_driver/native.rs:365:1` の `too_many_arguments` と `resource_driver/tests/registration_contracts.rs:1039:17` の `assertions_on_constants` を検出。メッセージと位置が一致し新規指摘0。2種類だけ許容した再検査は通過 |

依頼された回帰をローカルで個別に実行した。原本・固定成果物は既存目録の9,643ファイルをSHA-256で照合し、差分0。PR #138の先端は `a043be7f`。本番データ、設定、記憶整理方式、プロンプトに変更はなく、実LLM生成・課金は0件。

API-3a／3b／3cはPASS。R6〜R8は対応済み。API-4技術レビューはPASS。ホストCIはNOT RUN。既存のローカル検証・レビュー運用に照らしてマージ判断用の証跡はREADY。実際のマージは最新headへの利用者承認とGitHubの保護判定に従う。E3は保留。
