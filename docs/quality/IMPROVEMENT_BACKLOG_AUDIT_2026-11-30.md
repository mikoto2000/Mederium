# 改善バックログの管理体系改訂・全項目棚卸し

2026-11-30の調査スナップショット。[依頼正本](../development/IMPROVEMENT_BACKLOG_AUDIT_TASK.md)。現在値の正本は常に[改善バックログ](../product/IMPROVEMENT_BACKLOG.md)であり、本報告の集計・残作業表は下記SHA時点の監査結果。後続更新でこの集計を独立運用しない。

## 調査基点・方法・制約

- `git fetch origin main` 後のmainは `c368e5c29d17e3be0b32500efdd8ca987d0651f4`。作業前のroot main `d7f1cc7` から4コミット進み、IMP-029〜033と「ながら観察」の原則が追加されていた。最新台帳に基づきIMP-001〜033の33件を全件対象にした。
- 専用worktree: `F:/project/mederium/.worktrees/improvement-backlog-audit`、branch: `codex/improvement-backlog-audit`。rootの未コミット変更はなし。別の `codex/model-catalog` は基点 `f4346b6` で未コミット変更を含むため、読取確認だけで保全した。mainにもmodel一覧取得の実装はあるが、別worktreeの新ModelPicker等を製品実装証拠へ加算していない。
- README、docs索引、DESIGN_TASK、依頼原文、PRODUCT_PRINCIPLES、REQUIREMENTS、OPEN_ISSUES、IMPLEMENTATION_PLAN、AC、追跡表、ADR0013/14/15（参照関係の0009〜12）、P1〜4と後続改善の検証/制限/安全性記録、Git履歴、GitHub PR/Issueを確認した。
- 各項目について、domain/engine、ApplicationService/Driver、LLM gateway/adapter/契約、予算・記憶・SQLite migration、Tauri registry/ACL、React画面と操作、通常/DEV entry・build設定、fixture/単体/E2E、診断を横断確認。具体的なコード・型/関数・試験・未実装の根拠は各IMP詳細に記載した。全項目に同じ層の実装を要求するものではない。
- 最新mainとPR20 merge `d7f1cc7` の差分はバックログとPRODUCT_PRINCIPLESだけ。製品Rust/React/SQL/依存/ビルド設定はPR20のマージ後検証対象から変わっていない。既存検証を参照したのであり、今回それらを実施したと主張しない。
- GitHubのPR検索で#1〜20、Issue検索で実Issue 0件を確認。主要PRのmerged/merge SHA/headとGitのmain祖先を照合。古いremote branch名の残存を未統合の証拠とはしない。GitHub searchはPRのstateを省略するため、主要PRの個別metadataでmerged=trueを確認した。
- 今回は製品変更・本物のLLM/有料API/利用者local推論・利用者DB操作・GUI起動を行わない。新しい生成品質評価や3OS実機検証も行わない。検証器のみPython標準ライブラリで追加し、新規依存/ライセンス追加はない。

## 管理体系の変更

旧一覧に対応状況列がなく、採否が「要望・詳細提案」「採用・形式提案」等に混在していた。IMP-027と029〜033は詳細にだけ存在し、表後の空行をまたいで進捗が分散していた。

採否を「未決定/試験採用/採用/保留/不採用」、対応状況を「未着手/調査中/設計中/設計済み/実装中/一部実装済み/実装済み/検証中/完了/対応不要」、例外「要確認」へ正規化。定義は正本へ記載した。提案文書の存在だけでは設計済みにせず、今回の未確定方式は設計中。PR mergeだけでは完了にしない。

全33件を10列の連続表へ載せ、各詳細の同一現在値・判断元・背景/案・main実装・根拠・残件/制約・更新履歴を統一した。IDの変更/再利用はない。旧本文・追補は[履歴専用ファイル](../product/IMPROVEMENT_BACKLOG_HISTORY_2026-11-30.md)へ原文のまま移した。履歴内の「未実装」や「採用」は当時の記述であり、現在値に使わない。保全本文のUTF-8/LFでのSHA-256は `472b2d48b9801c9e8b0010b8a4faaf41abb162d51c89927ad5d190ec70466c23`。

新運用は登録≠採用≠着手許可、試験採用≠正式採用、範囲/方式未決の分離、根拠の必須化、部分実装の残件、PR/merge/実装/検証の区別、関連PRでの台帳更新、履歴保全、一覧/詳細一致、Issueはタスク管理だけ、とした。AGENTSへ重複を避けて短く追記する。

## 採否・対応状況の集計

| 採否 | 件数 |
|---|---|
| 採用 | 15 |
| 試験採用 | 1 |
| 未決定 | 13 |
| 保留 | 4 |
| 不採用 | 0 |
| 合計 | 33 |

| 対応状況 | 件数 |
|---|---|
| 未着手 | 9 |
| 調査中 | 0 |
| 設計中 | 7 |
| 設計済み | 0 |
| 実装中 | 0 |
| 一部実装済み | 7 |
| 実装済み | 0 |
| 検証中 | 0 |
| 完了 | 10 |
| 対応不要 | 0 |
| 要確認 | 0 |

| 採否 × 対応状況 | 未着手 | 設計中 | 一部実装済み | 完了 | 合計 |
|---|---|---|---|---|---|
| 採用 | 0 | 1 | 4 | 10 | 15 |
| 試験採用 | 1 | 0 | 0 | 0 | 1 |
| 未決定 | 4 | 6 | 3 | 0 | 13 |
| 保留 | 4 | 0 | 0 | 0 | 4 |
| 不採用 | 0 | 0 | 0 | 0 | 0 |
| 合計 | 9 | 7 | 7 | 10 | 33 |

クロス表の省略列（調査中/設計済み/実装中/実装済み/検証中/対応不要/要確認）は全採否で0。要確認0は全OSや品質を確認済みという意味ではない。具体的な未検証事項は各項目の残件で示せるため、現在値は例外状態に逃がさず判定した。

## 後続依頼用グループ

| 抽出グループ | IMP ID |
|---|---|
| 1. 採用済み・未着手 | なし |
| 2. 採用済み・調査中/設計中 | IMP-007（設計中） |
| 3. 採用済み・設計済み | なし |
| 4. 採用済み・実装中/一部実装済み | IMP-006、013、019、026（一部実装済み） |
| 5. 採用済み・実装済み/検証中 | なし |
| 6. 採用済み・完了 | IMP-003、004、005、014、015、023、024、025、027、028 |
| 7. 試験採用・未完了 | IMP-030（未着手） |
| 8. 試験採用・試験完了 | なし |
| 9. 未決定 | IMP-001、008、009、010、016、017、020、021、022、029、031、032、033 |
| 10. 保留・不採用 | 保留: IMP-002、011、012、018。不採用: なし |
| 11. 状況確認が必要 | 要確認状態はなし。実API品質・他OS・詳細方式等の未検証/未決は下記と正本の残件へ記録 |

「未決定・一部実装済み」はIMP-010/016/017。既存の圧縮基盤・基本登録dialog・サンプル/準備導線がある一方、候補の品質改善・全作成経路・tutorialを正式採用したとみなさない。

## 採用済み未完了の残作業・依存関係

推奨順はAlpha評価を継続した後の依頼作成に向けた案。今回の実装指示や未承認機能の確定計画ではない。

| IMP ID | タイトル | 現在の対応状況 | 実装済み範囲 | 残作業 | 依存項目 | 推奨実装順 |
|---|---|---|---|---|---|---|
| IMP-006 | 開発者デバッグ画面 | 一部実装済み | 独立DEVの記憶/元気/段階/旧Unknown/料金等のread-only検査 | ターン・LLM・イベント横断等の観測範囲を最小分割し実装。AC44の同一fake結果/RNG不変・OS条件 | 完了IMP-005、IMP-007との診断契約 | 1a: 観測baselineに必要な最小範囲 |
| IMP-007 | ターン単位ファイル出力 | 設計中 | 形式/診断項目の文書、DEVモック | JSONL等の形式/容量/rotation/欠損の決定、bounded writer、AC39自動記録/AC44異常・秘密・同一fake比較 | 完了IMP-005、IMP-006。Q45の未決部分 | 1b: 観測と連携してbaselineを確保 |
| IMP-019 | WORLDの背景・一般常識契約 | 一部実装済み | WORLD/PLACEを判断・発話・圧縮へデータ投影 | 説明と実promptの役割整合、AC43の意味確認。文言変更案の採否と品質比較を分ける | 観測baseline、変更時はIMP-006/007 | 2: 小さな契約確認単位。品質変更はbaseline後 |
| IMP-026 | LLM変更時の予算互換性 | 一部実装済み | 個別条件変更のrevision失効、非互換送信停止、既存活動/Unknown保持 | AC40のdefault一括影響/保存方式の範囲確定。Q44未決を解消するまで実装しない | 完了IMP-023/024/028、未決IMP-020/022 | 3: defaultsの採否後。安全制約は継続 |
| IMP-013 | ファンシー・ファンタジーUI | 一部実装済み | 通常観察、管理card、中央dialog、配色、限定画面の3サイズ回帰 | P5残画面/共通tokens、承認対象と受入条件確定、keyboard/拡大/contrast等 | 完了IMP-014/015/027、未決の作成系は独立採否 | 4: Alpha評価後のP5範囲として段階化 |

IMP-026の安全制約は採用済みだが、未決default機能の実装開始を要求しない。採用部分を保存し、未決部分との依存を明示している。IMP-019も具体的なprompt文言案を無断で採用しない。

## 判断が必要な候補

| IMP ID | 利用者が判断する事項 |
|---|---|
| IMP-001 | 一時倍率機能自体の採否。Q48の倍率/待機動作は候補 |
| IMP-008 | 初期MEMORYの採否。seed形式・開始lock・移行/復元条件（Q46） |
| IMP-009 | 自然言語STATEを導入するか。単一text/3field比較と更新契約（Q46） |
| IMP-010 | 日常記憶品質の改善を採用するか。評価軸/比較条件。P4の機能合格と品質を分離 |
| IMP-016 | 基本登録dialogを超えた新規/sample/file等の作成体験の採否 |
| IMP-017 | 初回tutorial全体の採否、段階/再開/draft。採用済みの費用確認順序は維持 |
| IMP-020 | app default LLMの機能採否と継承/個別方式（Q42/44） |
| IMP-021 | 新住人用予算templateの採否/コピー契約。固定初期値100とは別（Q43） |
| IMP-022 | defaults利用簡素化と作成後参加の既定（Q52）。020/021採否後 |
| IMP-029 | 一回性の情景イベントを採用するか。持続環境/GMとは分離 |
| IMP-031 | 判断参加抽選を変更するか。追加推論/消費/自律性への影響を独立比較 |
| IMP-032 | 公開行動を採用するか。内面非公開、更新/保存/他者入力/記憶境界 |
| IMP-033 | 小型観察モードを採用するか。window/最前面/配置と通常状態の同一性 |

試験採用IMP-030は、沈黙入力除外の比較希望を確認できたので試験採用とした。具体設計・実装着手・実API試験は今回行わない。空の圧縮範囲/coverage/原記憶保全、同等初期条件、自然さ/消費/連続性の評価方法を整える必要がある。試験完了後の正式採用は別判断。登録commit `23fe1b8` のみで試験実装・結果はない。

保留4件は旧台帳に記録された将来延期を維持。新たな保留/不採用判断は作っていない。名称/商標Q51は改善IMPへ混在させない。

## フェーズとの整合

| フェーズ | 調査時点の実績と残件 |
|---|---|
| P1/P2 | #5/#6でWindows最小基盤と固定mockターンを統合。後続gateをこれらの初期合格で解放しない |
| P3 | #7、merge `f3c28b3`。会計/通信/限定観察UI、限定実APIは当時の条件内。旧3活動方式はR22で置換 |
| P4 | #12、merge `5e1286f`。Windows Memory Alphaの本人記憶/有限圧縮/復旧/独立最小DEV、local CI36・Rust396/UI40・Fake100ターン・GUI・main回帰。Phase 4実装範囲は完了。実LLM要約品質/3OS配布を完了に含めない |
| 4.5A | build分離をP4へ前倒し、記憶/予算検査を実装。全DEVとターンファイル出力/AC44は未完了。A全体を完了にしない |
| 4.5B | #7/#20で接続試験・観測・方式判定/理由・個別互換保護が先行。app default/予算template/全作成簡素化は未決・未実装。B-1全部の設計案を採用済みにはしない |
| 4.5C | WORLD投影とP4圧縮基盤はある。日常品質改善/seed/STATEの採否と比較は未了 |
| 4.5D | Alpha体験評価中。一時倍率・skip・長時間評価/trace比較全体は未実装/未検証 |
| P5 | #7/#13〜20で観察・管理・復旧等を前倒し。一方全47画面/統一意匠/全tutorial/ZIP codec・入出力/検索等は未完。Phase全体未完了 |
| P6 | macOS/Linux実機・installer/署名/配布・権利等のgateを維持 |

[IMPLEMENTATION_PLAN](../development/IMPLEMENTATION_PLAN.md)に現在地と履歴の区別を追記し、旧「4.5/5全て未着手」の現在形を修正した。[追跡表](REQUIREMENTS_TRACEABILITY.md)のv0.6表も「設計/モックのみ」から先行反映と未決/残件を区別する参照へ変更。新規R/ACを追加・変更せず、既存R14〜22/AC39〜54との対応を更新した。POST_ALPHA_IMPACTの当時main=P2は履歴として保持する。

## 既存記録との不一致・修正した表記

| 対象 | 旧表記/問題 | 今回の整理 |
|---|---|---|
| 全件 | 別列と書いてもStatus列なし。候補/採用/実装状況が混在 | 10列と詳細の独立した現在値。33件のID一致 |
| IMP-027/029〜033 | 一覧欠落。027追補が複数見出しに分散 | 全件一覧化、027は1つの現在詳細。追補原文を保全 |
| IMP-003〜005 | 初版「設計/モックのみ」とP4追補が併存 | Windows採用範囲を完了、全trace/他OSは別 |
| IMP-006/007 | 独立DEVの実装と全debug/traceの混同リスク | 006は最小検査の一部実装、007は形式未確定・writerなしの設計中 |
| IMP-010 | 圧縮基盤の実装と品質改善の候補が混在 | 未決定/一部実装済み。Fake機能検証≠日常記憶品質 |
| IMP-013/014 | 「未実装」とP3の画面実績が併存 | 013は限定意匠の部分、014は封筒の採用範囲を完了 |
| IMP-015/016/017 | 全て好意的評価案とされ基本UIの後続採用が見えない | 015管理入口は後続採用/完了、016/017は親候補未決/基本経路だけ部分 |
| IMP-020/021/022 | R22追補の存在でdefaultsまで実装済みに見え得る | 機能採否未決/設計中。固定初期値100はtemplateではない |
| IMP-023〜025 | 初版の「要望・詳細提案/未実装」 | R22明示依頼による機能/保守方針の採用と製品・fixture検証を反映 |
| IMP-026 | 安全制約採用とdefault一括変更の提案が混在 | 採用/一部実装済み。個別保護とQ44未決を分離 |
| IMP-027/028 | 「実装worktree」「最終mergeは追跡」のまま | PR13〜20のmerged/merge SHA/main回帰まで照合した限定完了 |
| IMP-030 | 試験希望と未決定が1つの採否文字列 | 試験採用/未着手。正式採用・試験実装・実API承認とは別 |
| IMP-029/031〜033 | 詳細案/原則の確定から採用を推定し得る | 個別機能は未決定/未着手を維持 |
| R/ACの旧割当 | 管理入口/外部配信/画像に速度用AC42、動的環境に内部拡張用AC43を割当 | 015はR21/AC46、006/007はAC44、023〜026はR22/AC49〜53へ追跡を補正。011/012/018の候補専用ACは未採番とし、無断で新ACを作らない |

## PR・コミットの統合証拠

GitHub APIで主要PRのmerged=trueと以下のmerge SHAを確認し、全て調査基点mainの祖先と照合した。実行結果は各PR本文とリポジトリのRUN_RESULTS/SECURITY_REVIEWを突き合わせた。過去の自己レビューを第三者レビュー済みとしない。

| PR | 主対象 | merge SHA |
|---|---|---|
| [#5](https://github.com/mikoto2000/Mederium/pull/5) | P1基盤 | `4abea33f486506fe9ac733bf1d03944019403918` |
| [#6](https://github.com/mikoto2000/Mederium/pull/6) | P2ターン | `253739c5177e4e03a9fc8340e89566688600c70d` |
| [#7](https://github.com/mikoto2000/Mederium/pull/7) | P3/観察/接続 | `f3c28b3ff3a62f4a03f927c406a5b789c35b0e8d` |
| [#8](https://github.com/mikoto2000/Mederium/pull/8) | 初版設計/バックログ | `42ebe725b019e98a9263ffde7e639b3974646914` |
| [#12](https://github.com/mikoto2000/Mederium/pull/12) | P4記憶/独立DEV | `5e1286f0bb7534b6ad7fd8d81f973fa1ccf7badc` |
| [#13](https://github.com/mikoto2000/Mederium/pull/13) | 通常UI整理 | `747867e1387ad5308eefbdec9a0a29339a3b63e3` |
| [#14](https://github.com/mikoto2000/Mederium/pull/14) | 開始不可案内 | `39b94469eee4d9dcc2581d7931090fcbb5954e4e` |
| [#15](https://github.com/mikoto2000/Mederium/pull/15) | 対象移動/時計 | `1bd477772f25d85b6557fd4ef6be11765f9de12f` |
| [#16](https://github.com/mikoto2000/Mederium/pull/16) | 方式保存競合 | `f21c9889448e644b017afc8c2adec9119a5c1c52` |
| [#17](https://github.com/mikoto2000/Mederium/pull/17) | 出力推奨/容量 | `c14b26d8237355d52ef8f7487fc5f565bcba9e11` |
| [#18](https://github.com/mikoto2000/Mederium/pull/18) | 接続復旧案内 | `9f9df2a0e29175072c56b4bc194f3aa6ded61022` |
| [#19](https://github.com/mikoto2000/Mederium/pull/19) | 会話スクロール | `d85dce9a92fa3ef7454adf44939d8136a5fb6e4c` |
| [#20](https://github.com/mikoto2000/Mederium/pull/20) | 活動/金銭分離 | `d7f1cc7fd49e938facdaddc8691d1417bf0b34ca` |

PR18には別途許可された無課金local接続の生成1回が記録されている（旧2件のUnknown保持）。リポジトリの当初RUN_RESULTSの「許可待ち」はその試験前の記録。今回の新規実API成功やR22後の実API試験とは扱わない。P3の公式計数/生成試験も、当時の固定snapshot/期限・回数内の個別証拠である。

## 今回の検証・レビュー・セキュリティ

検査器はimport対象未実装のRedを確認後、12回帰（正常、表/詳細重複、欠落、列不足、表分断、不正採否/状態、現在値不一致、不明IMP参照、空根拠、要確認の理由/追加確認）をGreenにした。既存台帳へ統合した `check_docs.py` はStatus列不足でRedとなり、文書改訂後のGreenを確認した。独自DB/フレームワーク/サービスは追加しない。

文書リンク/表/ID/現在値/履歴保全、採否の出典、限定ACとphase全体の区別、全採用未完了と未決の抽出を自己レビューした。レビューで旧AC42の誤割当と後続R22/AC44の追跡不足を見つけて補正し、現時点で変更範囲内の重大な未解決指摘なし。通常/DEV・元気の公開例外・Unknown/元記憶/予約・同一ID再送禁止・実API別承認に変更なし。ユーザーの秘密やローカル実データを成果物へ含めず、既存コード/検証文書だけを参照する。新しい依存は標準ライブラリ以外なし。製品の安全機構に変更なし。独立した第三者レビューは未実施。

| 今回実行した検証 | 結果 |
|---|---|
| `python scripts/check_docs.py` | 182 Markdown、リンク/表/fence/R/AC/モックID、全33件の一覧/詳細/状態値が合格 |
| `python -m unittest discover -s scripts -p test_backlog_contract.py -v` | 12件合格。Red→Green確認済み |
| `python scripts/check_product.py` | 3crate/純粋依存/service経由/IPC/CSPの境界合格 |
| `python scripts/test_tauri_startup.py` | 3件合格（内包するRust build-script試験1件も合格） |
| `python -m unittest discover -s verification/phase-0/logic -v` | 決定的安全モデル18件合格。製品機能完成の証拠には転用しない |
| `python -m unittest discover -s verification/phase-0/supplemental -v` | probe安全制約3件合格。推論リクエストなし |
| 読取専用の棚卸し照合 | 元33 IDの集合一致、履歴本文とGit blob/hashの完全一致、主要13 mergeのmain祖先、PR20後の製品差分なしを確認 |
| `git diff --check` | 合格 |
| `node scripts/test_wireframes.cjs`（追加の任意確認） | `playwright`未導入で起動前に停止。モック/画像/UIは変更しておらず、新規依存やブラウザーを導入せず未実施として記録 |

今回の変更に対応する文書/検査器の検証を実行し、製品全Rust/UI/E2Eの再実行はしていない。旧38工程の全local CIや実機結果は対象SHA付きの既存証拠として参照した。必要な新規実API/他OS/品質評価を今回成功と扱わない。

今回の実測・対象SHA・PR・CI・merge/清掃の最終結果は次節に記録する。既存の全38 local CI結果を今回のCI成功へ流用しない。

## 作業結果（最終SHAの証跡はPRで追跡）

文書/検査器の検証と自己レビューは完了。最終headとPRの実測結果は同PRへ記録する。GitHub ActionsのDocumentation/Product Foundationは本調査で両方 `disabled_manually` と確認。mainの保護/Ruleset APIはプラン制限403で必須条件を確認できない。今回依頼§16は過去の例外承認の転用を禁止しているため、ローカル検証の合格だけで今回のPRをマージしない。Actionsを勝手に再開せず、代替承認または必要CIの確認ができるまではPR/worktreeを保持する。マージ後回帰・worktree削除はこの条件が解消するまで未実施。

変更対象: 改善バックログ、履歴、今回依頼原文、本報告、AGENTS、IMPLEMENTATION_PLAN、REQUIREMENTS_TRACEABILITY、OPEN_ISSUES、docs索引、`scripts/backlog_contract.py`/`test_backlog_contract.py`/`check_docs.py`と既存文書CIへの回帰コマンド。製品コード/UI/SQL/依存を変更しない。
