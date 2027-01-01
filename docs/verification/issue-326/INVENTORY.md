# Issue #326 通常版の文言台帳

[棚卸し報告・回帰計画](COPY_AUDIT.md) · [Issue #326](https://github.com/mikoto2000/Mederium/issues/326) · [固定 main](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/README.md)

85項目（P1 30項目、P2 19項目、維持 36項目）。ソースで確認した入口・文言群を単位に記録した。動的な値は［ ］で示す。引用符のない現行文言は要約。共有コンポーネントは入口別・用途別に記録した。先頭が P1 の提案は承認・復旧・保全を優先する候補、P2 は日常の案内を簡潔にする候補。「維持」は現行表示を回帰で確認する判定。採否はレビュー待ち。

## 共通・観察

| ID・根拠 | 現行の表示と条件 | 目的 | 提案・理由 | 関連する契約 |
| --- | --- | --- | --- | --- |
| [X01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceApp.tsx#L709) | 6画面のナビゲーション、世界・場の選択、切替制限のツールチップ。常時／観察中／別対象 | 画面の役割と選択先を示す | 維持。可視名とアクセシブル名を照合し、同名と選択中を識別できること。観察仲間の閲覧先と稼働先は独立 | R16・R46・R49 |
| [X02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceApp.tsx#L48) | 「利用実績や期間の確認が必要です」以下の長い固定エラー。失敗時 | 失敗理由と次の操作 | P1 簡潔化。復旧、時計、精算、未確定を根拠に応じて案内。汎用エラーを特定原因と断定しない。事実を持たない画面で「未送信」と表示しない | R36・AC80・114 |
| [X03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceApp.tsx#L88) | 「観察仲間」の「予算・利用実績」。モデルの保留が削除を妨げた場合のエラーマップ | 保留の確認先を示す | P1 表示名整合候補。「利用量 → 観察仲間の利用量」に合わせる。通常操作でこの文を踏む経路は未再現。Native の削除・保留条件を維持 | #315・AC156 |
| [X04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceApp.tsx#L819) | 状態取得失敗、操作エラー、通知。起動・取得失敗・操作結果 | 現状と再取得の必要性 | 維持。共通通知とダイアログ内エラーに同じ説明が出る場合に視覚的な重複のみ点検。起点と読み上げを維持 | R16・AC46 |
| [O01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L302) | 「観察を始める」「再開する」「一時停止」、開始不可の「再開の条件」、停止理由、記憶整理の復旧、状態ラベル、上限・残量。開始前／進行中／待機／休眠／異常停止 | 原因と復旧先を判別 | P1 条件表示の整理。停止理由・通知・復旧先を対応付ける。手動停止、休眠、処理中、再試行と前要求終了不明、開始と再開の操作差を維持。「再開の条件」は初回と再開で共用されるため、双方に通じる「観察に必要な準備」を候補にする | R16・R36・R44・AC109〜110・128〜131 |
| [O02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L436) | 「参加中の住人」「まだ出来事はありません。沈黙も、この場の日常のひとつです。」、過去／最新／新着 | 公開履歴と空状態 | 維持。初期表示と確定した沈黙、取得失敗を混同させない。公開履歴と追従位置を保つ | R11・R16・AC69・109 |
| [O03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L588) | 「会話を停止する」→「停止を要求します。履歴・記憶・未確定の利用は保持されます。」→「停止を確定する」。停止操作時 | 停止の結果を確認 | P1 見出しと本文の「停止」を整理。保持範囲、進行中の状態、確定・取消を維持 | R16・AC80・131 |
| [O04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L612) | 「観察の準備を確認」内の未準備住人・応答確認・復旧。準備不備 | 開始できない理由と直行先 | P2 簡潔化。共通文より対象に対応する次の操作を優先。必要な複数の理由やモデル識別は残す | #306・AC111〜112 |
| [O05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L654) | 「応答を確認するモデルを選ぶ」／「参加中の住人が使うモデル」。停止理由により応答確認が案内され、対象モデルが複数あるとき。1件の場合は応答確認を直接表示 | どの接続・モデルで確認するか判断 | P2 見出しと選択案内の重複を確認。接続が異なる同名のモデルを区別。確認を開くだけで送信しない | AC111〜112 |
| [O06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L716) | 封筒の2種に本文・文字数・届く時期を表示。情景は次ターンに届き、正常終了時に記録。封筒を開いた時点から世界・場・操作世代のいずれかが変わると警告し、投入を抑止する。話題の種は受付直後に記録され、次の会話から届く旨を表示 | 局所入力と公開時期 | 維持。通常時の「届け先」行の撤去を両種で維持。情景は凍結した対象で照合し、変更時は封筒の開き直しを案内する。話題の種は固有の案内と `introduceTheme` の世界スコープによる受付を維持 | #278・#317・R24・AC56・[表示と投入の分岐](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L733)・[話題の種のアダプター](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/platform/resourceTauri.ts#L534) |
| [O07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationHistorySearch.tsx#L183) | 「［場名］の履歴を検索」、キーワード・住人・開始／終了ターン、検索中／該当なし／失敗 | 公開記録に戻る | 維持。検索条件、結果0件と読み取り失敗、前後取得中を区別。対象の場は維持 | #275・R11・R16 |
| [O08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationBookmarks.tsx#L191) | 「しおり」「ターンの公開記録」、公開記録なし／読み込み失敗／コピー | 対象ターンの参照と公開本文の共有 | 維持。コピー対象とフォーカス、再取得、場別のしおりを保持 | R11・R16・AC46 |
| [O09](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationWorldTree.tsx#L220) | 「世界と場」の開閉、在席者アイコンと「ほか…人」、空や選択不可。観察ツリー | 対象と在席者を判別 | 維持。アイコン名、同名の区別、選択と開閉、フォーカスを保持 | #318・R46・AC137 |
| [O10](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompactObservation.tsx#L45) | 「通常表示に戻る」「直近の発話」「通常表示で復旧の案内を確認してください。」。コンパクト／復旧必要／取得失敗 | 状態を狭幅で把握 | 維持。通常表示へ戻って理由を確認できること。封筒等は通常表示に戻って利用する。コンパクトでの閉じる操作はネイティブ側のトレイ確認を照合 | R16・R45・#317 |
| [O11](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L670) | 「準備済みの住人にお手入れを届けます。外部送信はありません。」。観察のお手入れ | 効果・対象とローカル操作の識別 | 維持。住人側の「お手入れ」と同じ意味・用語を使い、対象条件を保持 | R29〜32・AC86 |
| [O12](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourcePreparation.tsx#L400) | 「次の1手」「必須の準備」、世界・場・モデル・住人・予算の進捗 | 準備と明示開始へ誘導 | P2 同一操作の補足を簡潔化。未登録、反映待ち、完了、前回利用の復旧を区別。#306 の完了後の入口非表示と既存の再案内を維持 | R16・#306・AC111〜112 |

## 箱庭・住人

| ID・根拠 | 現行の表示と条件 | 目的 | 提案・理由 | 関連する契約 |
| --- | --- | --- | --- | --- |
| [G01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L214) | 「ローカルから箱庭を始める」、クラウド・Markdownの説明、旧保存領域の警告 | 初回と既存データの所在 | P2 「サンプルを確認して箱庭を登録できます。登録時の外部送信はありません。」。旧保存領域の警告は該当時に維持 | NFR02・AC46 |
| [G02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L219) | 「サンプルを確認」。読込／内容確認／編集／登録 | 登録する世界・場・住人の確認 | P2 見出しから明らかな確認手順は短縮。登録範囲、後での誤記訂正、評価・招待の別操作は維持 | R16・AC46・101 |
| [G03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationCreation.tsx#L53) | 「新しい世界」「［世界名］の場」、世界追加／場追加のフォーム。箱庭ツリーの追加ボタン | 追加先と必須名の明示 | 維持。名前の制限と入力保持、取消、世界の追加時に最初の場も作ることを保持 | #307・R46・AC137 |
| [G04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L457) | 「世界の設定」「自分で世界を登録」。名前・本文・間隔 | 編集可否と反映を判断 | P2 フィールド直下に編集可否を集約。「世界の背景（WORLD）」と離れた技術見出しの重複を整理。範囲・登録後の訂正を維持 | R01・R34・AC73〜76・101 |
| [G05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L501) | 「世界の活気」。活気設定時 | 世界を選び回復の変更を判断 | 維持。選択肢、適用先と効果、計算・予算の説明を混ぜない | R29〜32・AC85 |
| [G06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L569) | 「場の設定」「場の様子（PLACE）」。「在席中の住人」「住人を招く・退出する」 | 場の編集と在席状況 | P2 定義閲覧で意味が通じる見出しに簡潔化。対象と操作範囲、空状態と参加誘導は維持 | R01・R16・R46 |
| [G07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceEditors.tsx#L676) | 「世界を削除する」、対象名の入力、不可逆、削除する定義・記憶・履歴と保存される実績等 | 破壊的操作の明示 | 維持。削除と保持の範囲、停止、未精算・Unknown、対象変更、名前確認、安全な取消を保持 | R41・AC119〜122 |
| [G08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceEditors.tsx#L758) | 「［WORLD または SOUL］の誤記訂正」「変更前（−）」「変更後（＋）」。箱庭／住人、停止時 | 前後の差と対象を確認 | P2 既存差分を中心に冗長な名称を整理。確認、現行履歴・記憶・利用保全、古い対象の拒否は維持 | R34・AC101〜104 |
| [R01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L629) | 「住人たち」「新しい住人を登録」、お手入れ、住人一覧 | 住人の管理、初期案内 | P2 ナビ「住人」と機能見出しの呼称を点検。準備済み住人・参加の有無と外部送信なしを維持 | #313・R16・AC86 |
| [R02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L248) | 元気、在席・未参加・別場、設定を見る、三点メニュー、未評価／評価中／利用不可等 | 普段見たい情報と対応が必要な状態 | 維持。#313 の配置・停止理由・メニュー・評価詳細を維持。正常時の技術情報を再掲しない | #313・R29〜32・AC83・90 |
| [R03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L632) | 「新しい住人を登録」。登録フォームと評価の確認欄（アクセシブル名「登録時の評価を確認」）、受付・結果通知 | ローカル登録と任意評価の分岐 | P1 事前案内と承認内の説明を短文化。選択した評価の種類・回数、SOUL、送信先・モデル、世界予算と料金、設定不足なら準備待ち、後から自動評価しない条件を維持 | [評価の確認欄](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceEditors.tsx#L423)、R16・AC83・AC90 |
| [R04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L349) | 「［住人］を場に招く」／「［場］に［住人］を招きます」。確認が必要な招待時。退出や即時操作も表示 | 対象と所属の確認 | P2 タイトルの住人名を本文で繰り返さず、本文に場を表示する案。直接実行の既存分岐、別場、遅延反映を維持 | #313・R46・AC137 |
| [R05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L382) | 「［住人］の設定」、使用モデル、持続力・記憶容量・評価根拠。評価不成功・保留も分岐 | 住人の状態と設定を確認 | P1 失敗・未知・精算待ち・精算済み／未適用の長文を状態別に短文化。前回結果・確定済みの記憶と容量を保全。技術情報は詳細の現位置 | #313・R23・R36・AC55・83 |
| [R06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L516) | 「持続力を評価」／「1回だけ評価する」、外部送信・使用量・成功時の元気 | 対象住人の明示評価 | P1 SOUL、対象接続・モデル、1回、世界予算・料金、既存の成功確定を短く並べる。「準備を進める」を評価名に寄せる案 | R29〜32・AC83 |
| [R07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L164) | 「記憶特性を評価」「記憶特性を再評価」「送信先を確認して評価する」。評価中、条件変更、停止、旧利用未確定 | 容量評価の明示承認 | P1 1回、本人SOUL、接続・モデル、予算、料金、元記憶・容量と旧保留の保持、新規実行と失効を確認位置に維持 | R23・R36・AC55・80 |
| [R08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResidentTransferControl.tsx#L92) | 「移動・複製」。同一世界の移動、別世界移住・複製、反映・停止の警告 | 元・先と元住人の扱い | 維持。移動は同一ID、移住／複製の新住人と元の扱い、確定記憶、対象変更、停止、取消を区別 | #313・R46・AC139 |
| [R09](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResidentFiles.tsx#L42) | 「ファイルに書き出す」。対象住人、定義／記憶付き、暗号化されない旨、共有範囲 | 共有の影響を明示。管理メニューと設定で表示 | P1 重複する平文の説明を警告内で一文に。本文の種類、第三者が読めること、元住人の保持、保存先・共有範囲の判断を維持 | #228・#229・#312・AC139 |

## 観察仲間・利用量

| ID・根拠 | 現行の表示と条件 | 目的 | 提案・理由 | 関連する契約 |
| --- | --- | --- | --- | --- |
| [C01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationCompanion.tsx#L117) | 世界・場ツリー、対象名、未確認数、世界がない／取得中・失敗 | 閲覧先と未確認を識別 | 維持。世界全体、同名の識別、未確認数を文字で保持。通常観察の選択と連動しない | #288・#315・AC150 |
| [C02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationCompanion.tsx#L494) | チャット履歴・質問・出典、返答の送信内容を確認、空状態・処理中・入力上限 | やりとりと公開根拠の閲覧 | P2 草稿を保持。モデル文脈超過とアプリ送信データ上限が別である現行案内を維持。復旧先が未特定の状態は #305 | #315・#305・AC151・154 |
| [C03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionDiaryPreview.tsx#L46) | 「日誌の連続確認位置」「未確認区間の候補」、読み込み中／取得失敗／候補なし／欠測／候補外 | 日誌候補と確認済み位置を識別 | 維持。候補、凍結した実送信範囲、連続確認位置、確定日誌の4つを保つ。新着で候補だけ更新 | #315・AC152〜153 |
| [C04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationCompanion.tsx#L390) | インライン「送信内容を確認」／「観察仲間が処理中」。対象・送信先（接続名と宛先）・モデル、回数・上限・最大出力、資料と範囲 | 操作ごとの実行承認 | P1 重複を短文化。確認内の全判断材料、専用予算、料金、共有送信枠、最大出力・欠測・候補外、明示承認・取消・中止を維持 | #315・AC154〜156 |
| [C05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ObservationCompanion.tsx#L46) | 「処理枠が使用中か、確認した条件が変わりました」ほか。予算不足／拒否／モデル未設定／容量 | 失敗の原因と再操作 | P1 現行のエラー分類の文言のみ。接続保留の理由取得と対象指定を必要とする案は #305 に帰属 | #305・#315・AC156 |
| [U01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L731) | 世界のトークン、利用可能量・確定消費・超過・未設定・精算待ち | 送信判定と実績の差を読む | 維持。現在の世界・期間、上限なし、旧期間や未確定との違いを保持 | R29〜33・R47・AC77〜82・141 |
| [U02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L776) | 「世界の上限設定」、有限／上限なし、期間等。保存前 | 制限と変更の効果を確認 | P1 「世界の上限」重複を整理し、トークンの単位、費用上限との区別、上限時の停止・休眠、設定の条件を維持 | ResourceEditors:470、AC77・81〜82 |
| [U03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L799) | 「新しい期間に更新」→「過去期間の利用・保留と履歴を残し、新しい期間を始めます。会話は自動開始しません。」 | 期間更新の影響を確認 | 維持。過去実績や保留の扱いと明示開始。観察仲間の専用期間と見分けられること | AC81〜82・156 |
| [U04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/WorldUsageHistory.tsx#L126) | 「現在期間の累積消費量」、グラフ・上限線・空／取得失敗 | 確定値、ピーク、上限や欠測の説明 | 維持。再取得、実績値、単位、過去の折れや欠測を保持。期間調整とは別 | R47・AC141〜145 |
| [U05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceUsage.tsx#L114) | 「過去の利用量」、UTC、開始を含む／終了を含まない。検索・結果・CSV | 明細の検索期間と集計 | P2 現在の予算期間への案内を短縮候補。検索時刻の意味と両端、対象、取得結果とエラー、CSV を維持 | R29・AC92・114・163 |
| [U06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceUsage.tsx#L277) | 「［接続／モデル／用途］の利用内訳」。過去の利用量のグループから開く | 実行内訳と計上の精度を確認 | 維持。対象、計数・推定・未確定、入力／出力・精算の区別を保つ | AC92・98 |
| [U07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L774) | 折りたたみ「未確定・精算待ちの明細」。世界選択、空、取得失敗、旧明細 | 対象実行を探す | 維持。接続確認が世界予算外である旨、ページ送りと古い保留を維持 | R36・AC114・162 |
| [U08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionBudgetPanel.tsx#L23) | 「観察仲間の利用量」「専用口座は世界ごとに管理します」。未選択／未設定／処理中 | 通常予算と専用予算を識別 | P2 説明を「世界ごとの専用予算です」に短文化。世界別、通常観察と別、専用期間での管理は維持 | #315・R49・AC155〜156 |
| [U09](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionBudgetPanel.tsx#L155) | インライン「専用期間の上限を確認」→「確認して専用期間を開始」 | 上限と旧期間の保全を確認 | 維持。数値・単位、世界、旧実績と保留、2段階と取消を保持 | AC155〜156・162 |
| [U10](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionBudgetPanel.tsx#L317) | 「観察仲間の利用実績」、UTC期間、予約・実績・計上・精算、頁送り | 実行単位の確認・復旧 | 維持。3つの数値と未知を区別。期間と対象範囲、旧明細と取得失敗を保持 | AC156・162 |
| [U11](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionBudgetPanel.tsx#L489) | 「接続先の明細で実績を確認」「接続先の明細で実績を訂正」「この実績で精算する」、保存済み精算・上限超過時の保留解除 | 専用口座の復旧を確認 | P1 技術語を短文化。根拠、確認チェック、対象実行、精算済み／未確定・超過の別、契約確認と精算を維持 | 同ファイル:395 以降、AC156・162 |
| [U12](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/PeriodUsageAdjustments.tsx#L39) | 「予算期間の利用量」、世界、通常／専用、UTC、参考値・残量・精算待ち・履歴CSV | 参考値と送信判定を区別 | 維持。参考値と精算済み、実際の残量を同時に識別。削除済み世界と失敗・空状態も保持 | R50・AC158〜164 |
| [U13](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/PeriodUsageAdjustments.tsx#L403) | 「利用量を調整する」「利用量の調整を取り消す」。入力時に世界・会計・期間との一致を確認し、確定前に参考値の前後、照合した対象実行件数または「要確認」を表示 | 任意調整の効果を確認 | P1 符号・単位・入力範囲を短文化。対象を照合できない差額は「要確認」として履歴に保存でき、参考値への適用は保留される旨を入力時と確定前に明示する。照合済みでは件数と適用後の参考値、取消では精算済み利用量へ戻る旨を示す。「予算残量や接続先の請求額は変わりません。」を両段階で維持 | R50・AC158〜163・[入力と確定前表示](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/PeriodUsageAdjustments.tsx#L478)・[適用の分岐](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/resource_ledger/period_adjustment.rs#L462) |
| [U14](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceBudgetAlerts.tsx#L17) | 「世界のトークン予算の残量が…以下」、通知時の値、設定先・確認 | 現在と通知時点の残量を区別 | 維持。対象としきい値、通知の意味と確認操作を保持 | R29・AC91 |

## 設定・接続とモデル

| ID・根拠 | 現行の表示と条件 | 目的 | 提案・理由 | 関連する契約 |
| --- | --- | --- | --- | --- |
| [S01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L941) | 目次、アプリ共通設定、接続とモデル・復旧・インポート等の節、タスクトレイ、アプリ情報 | 設定への直接移動 | P2 同一節のナビと見出しは用途が別なので維持。アプリ情報や装飾だけの重複は実表示を見て判断。確認再表示、保存失敗の案内を維持 | #309・R45・AC132〜134 |
| [S02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L1514) | 「接続先を追加」、「送信先のAPI URL」 | 接続名・URLの登録 | 維持。登録と経路承認の別操作、キー設定と送信先を明示 | R08・#209 |
| [S03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L565) | 「［接続名］の設定」「接続先を編集」、反映待ちの長文 | 接続先の変更とキー再確認 | P1 反映待ち・次の操作を短文化。表示の URL と接続名、変更後のキーと経路確認を保持 | R08・R28・AC64〜66 |
| [S04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L582) | 「生成リクエストのタイムアウト」。用途列挙、次回から適用、標準秒 | 待ち時間を設定 | P2 「次の生成から適用します」を先に。判断・会話／行動・記憶整理・2評価の対象、標準値と単位は維持。対象外の応答確認等に適用と誤読させない | R38・AC116 |
| [S05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L644) | 「APIキーを登録」／再登録必要・未登録・以前の削除確認中 | 接続の認証準備 | 維持。対象接続、OS保管、利用可否や再登録の区別。キー文字列等をログや結果に出さない | R08・AC42・54 |
| [S06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L652) | 「APIキーを削除」→「過去の利用や未確定の保留は残ります」 | キー登録の削除影響 | 維持。対象と履歴・保留が残る旨を保持 | R08・AC80 |
| [S07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L681) | 「送信先を承認」→「現在の経路を確認」→「表示した送信先を承認」。登録フロー内の同じ承認も対象 | 送信先・経路を明示承認 | P1 重複説明のみ整理。承認済み経路、URL、対象 IP、ネットワークとインターフェース、平文、本文と専用キーの許可の区別、有効条件、再承認を維持 | 同ファイル:423 の共通表示、R08・#209 |
| [S08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L695) | 「モデルを登録」。「モデル一覧を取得」、承認・キー・接続編集、手動登録、取得結果 | モデル登録と任意の一覧取得 | P1 同じ段階の重複表示を整理。取得の送信先と費用可能性、本文のない取得、手入力、失敗と承認の別操作を保持。外側ボタンも同じ契約で照合 | R08・#209・#320 |
| [S09](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L826) | 「モデル情報を編集」、文脈容量、最大出力、取得結果の出典 | 登録値と根拠を見直す | P2 容量の説明と未取得時の案内を整理。入力・出力合計と推論を含む出力の区別、未確認と手入力を維持 | R08・R23・R28・AC55・64〜66 |
| [S10](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L860) | 「［モデルID］の登録を削除」、過去実績、既定解除、利用する住人、停止／反映待ち | 削除の影響と制限 | P1 重複するモデル ID の本文のみ整理。接続、実績、影響住人、保留、既定解除、保存済み設定の保全を保持 | R08・#315・AC156 |
| [S11](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L1002) | 「API形式とモデル情報を確認」。手動 API／用途設定と候補の適用 | 確認結果と確定保存を区別 | P1 補足をすっきりさせる。対応形式・出典・非推論の適用先、未確認、対象変更、手動選択、明示保存を保持 | #210・R23・AC55 |
| [S12](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ModelFormatCheck.tsx#L120) | インライン「API形式の送信承認」。送信先・モデルID・固定の合成入力・試行回数・出力上限と予約、条件付き追加確認 | 方式確認の明示承認 | P1 数値の用途ごとに短い行を使う。初回と追加の条件、上限・予約・実績、料金、停止、取消を維持 | #210・R08・R23 |
| [S13](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L1436) | 「新規住人の既定モデル」「登録時の既定モデルを変更」。未設定／退役／停止必須 | 影響範囲と設定保存 | P2 見出しと選択ラベルの重複だけを整理。登録時の初期値、既存住人への適用範囲、設定無効時の案内を維持 | R16・AC46・[既定モデルの検証](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/docs/verification/default-resident-model/RUN_RESULTS.md) |
| [S14](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L1538) | 「外部送信を有効にする」。SOUL・世界／場の背景・会話・記憶・費用・予算・実行時期 | 製品全体の外部送信同意 | P1 長文を短い単位へ。送信先設定、データ種別、料金と世界上限、経路の承認、同意後の明示開始・個別評価を維持 | R08・R14・R16・AC90 |
| [S15](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/CompanionSettings.tsx#L85) | 「観察仲間」。プロフィール、SOUL、記憶容量、共通モデル、退役・最新版読込・再選択 | チャット・日誌共通の設定 | P2 説明を各フィールドに集約。版競合時の下書き、退役／未選択、明示保存と再起動を維持。事前承認UIを追加しない | #315・R49・AC149・156 |

## 設定・復旧、ファイル、Windows ネイティブ

| ID・根拠 | 現行の表示と条件 | 目的 | 提案・理由 | 関連する契約 |
| --- | --- | --- | --- | --- |
| [H01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L124) | 共通有限枠、停止、確認時の無推論、確認の失効、回数・上限・追加保持と料金。応答確認・評価復旧・記憶復旧で共用 | 承認フェーズを識別 | P1 目的別に定型文を短文化。確認で保存される場合があることと無送信を区別。「復旧」と付く共通成功文は応答確認と分ける | R36・AC80・111〜112 |
| [H02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L205) | 「モデルの応答を確認 — ［接続／モデル］」、固定の挨拶、入力計数・コンテキスト確保・応答後精算の説明。設定、準備、停止復旧から開く | 単回応答確認の承認 | P1 本文の具体案。接続・モデル、送信内容、料金、停止、以前の保留、経路別の通信上限と意味、失効を維持。接続確認は世界予算外（U07） | R17・R33・AC111〜112 |
| [H03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L284) | 「利用実績を確認」。接続先の根拠・入力／出力・対象、精算を承認 | 確定できる実績を精算 | P1 根拠・保全・ガードの説明を短く。「精算」ボタンで変更する対象と条件を確認。接続復旧・本文復元とは別 | R36・AC80・114・162 |
| [H04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L375) | 「期間と時計を確認」「表示した期間を承認」。時計の確認が必要な場合 | 期間の確定とガード解除 | 維持。現在の期間と時計の根拠、明示承認と古い確認拒否を保持 | AC81・162 |
| [H05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L545) | 「［住人］の持続力評価を復旧」。接続保留時の先行操作、新しい実行 | 追加評価の承認 | P1 「前回の利用を残し、承認後に新しい評価を1回行います」。接続名・設定済み URL・モデル、送信内容、料金、生成1回の上限、停止を確認箇所に維持。この確認型にはトークン上限がないため新しい値を推測しない | AC80・83・162 |
| [H06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L448) | 「記憶整理を上限内で続ける」「現在の設定で整理方針を確認」。再開・再計画と確定記憶保全 | 使う材料、条件、処理上限の確認 | P1 入口の文を短文化し続行／再計画の違いを残す。元記憶・履歴・保留の保持、外部送信、用途、回数・上限、費用は承認時に明示 | R23・R36・AC55・80 |
| [H07](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L656) | 「保存済み実績で精算」。確認ダイアログと明細上の操作、同じ説明 | 外部送信を伴わない精算 | P1 同じ説明を対象・根拠・停止・外部送信なしの短い文へ。確定ボタンを保持し両入口を別に検証 | R36・AC80・114・162 |
| [H08](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L487) | 「復旧が必要な処理はありません」「接続が保留中です」、住人・確定記憶・未確定一覧 | 保留と回復条件の把握 | P1 口座・接続・記憶それぞれの次の操作をまとめ過ぎない。設定内の注意・利用量の古い明細への導線を維持 | R36・R44・AC80・114・131 |
| [F01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/SettingsFileTransfer.tsx#L212) | 「インポート・エクスポート」内の世界と場の選択、切替、停止、対象外・空。サンプル／世界・住人の入出力 | ファイル操作の対象と切替の影響を確認 | P1 節の重複文だけ整理。選択した世界・場への切替と取消後の残留、対象・停止を明示 | #312・R46・AC137〜139 |
| [F02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/WorldSetFiles.tsx#L266) | 「ワールドセットを書き出す」、住人選択、平文ZIPと長期記憶の共有確認、保存先 | 構成と本文の共有承認 | 維持。平文、内面・過去発話が読めること、同じ番号・名前・場、選択時と保存前の双方、除外範囲を保持 | #301・R48・AC146〜148 |
| [F03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/WorldSetFiles.tsx#L478) | 「ワールドセットを取り込む」「サンプルワールドを選ぶ」。サンプル一覧、内容、既存／削除済み、新規追加、初期長期記憶 | 新世界の受入と準備 | P2 一般的な準備案内の技術語だけ整理。平文、本文の扱い、停止中、追加時の無送信・無課金、既存を維持する旨を保持 | #277・#301・#312・AC146〜148 |
| [F04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResidentFiles.tsx#L202) | 「住人をファイルから取り込む」。対象、内容、既存／別登録、対応しない旧形式、取消 | 受入先と記憶の扱いを確認 | P1 入力案内のみ整理。対象世界・場、平文の非公開記憶、初回と追加、元ファイル保全を保持 | #229・#312・R46・AC139 |
| [N01](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/application/tray_confirmation/dialog.rs#L14) | 「ウィンドウを閉じても観察は続きます」「今後この確認を表示しない」。通常／コンパクトの閉じる操作 | 閉じる・トレイ格納・明示終了の違い | 維持。終了方法、チェックの初期状態、取消と設定再表示を保持 | R45・AC132〜136 |
| [N02](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/application/tray.rs#L192) | 「観察画面を開く」「一時停止」「終了」、状態・ターンのツールチップ、格納失敗・利用不可パス | 背面動作と障害時の操作 | 維持。正常待機・処理・休眠・停止・復旧・終了の区別と理由を保持 | R45・AC133〜135 |
| [N03](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/resource_driver/stop_notification.rs#L33) | 「観察が停止しました」、世界・場・固定理由・アプリで確認。非手動の停止時 | 離席時に理由を通知 | 維持。通知本文の固定理由と公開範囲を保持し、クリックで既存観察画面だけを開く。場名の扱いと AC126 の記述差は #236 で追跡 | R43・AC124〜127 |
| [N04](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/resident_portability/dialogs.rs#L22) | 住人／ワールドセットのファイルを選ぶ・保存する各2種。Windows共通ファイルダイアログ | 選択で対象ファイル種別を確認 | 維持。選択、取消、旧形式案内、書き出し先に既存ファイルがある場合は元ファイルを保全して保存に失敗する扱いを維持。OS表示の日本語文面とキーボードは実機要確認 | #301・#312・AC147〜148 |
| [N05](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/crates/mederium-desktop/src/usage_export.rs#L37) | CSV保存、OSの上書き確認。過去検索と調整履歴の2入口 | 保存先と既存ファイルを確認 | 維持。2種のCSV、上書き確認・取消・失敗、秘密除外を維持。OS文面は実機要確認 | AC92・163 |
| [N06](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceEditors.tsx#L310) | 住人アイコンの取り込み入力・貼り付け。Windowsのファイル選択と形式エラー | 画像を選択し既存の状態を確認 | 維持。ファイル選択の取消、検証失敗、編集内容と保存済み画像の保全 | R26・AC58 |

## React のダイアログと台帳の対応

同じ呼び出しが複数の目的で開く箇所は、用途ごとの台帳行も示す。行番号は固定 main のソース上の呼び出し位置。共通コンポーネント内の `<dialog>` 定義は呼び出しの件数から除く。

| `ActionDialog` を使うソース | 呼び出し位置（行） | 台帳ID（行順） | 件数 |
| --- | --- | --- | --- |
| [PeriodUsageAdjustments.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/PeriodUsageAdjustments.tsx#L403) | 403 | U13 | 1 |
| [ResidentFiles.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResidentFiles.tsx#L42) | 42, 202 | R09、F04 | 2 |
| [ResidentTransferControl.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResidentTransferControl.tsx#L92) | 92 | R08 | 1 |
| [ResourceConnections.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceConnections.tsx#L565) | 565, 582, 644, 652, 681, 695, 826, 860, 1002, 1436, 1514, 1538 | S03、S04、S05、S06、S07、S08、S09、S10、S11、S13、S02、S14 | 12 |
| [ResourceEditors.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceEditors.tsx#L711) | 711, 801 | G07、G08 | 2 |
| [ResourceManagement.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceManagement.tsx#L219) | 219, 457, 501, 569, 632, 776, 799 | G02、G04、G05、G06、R03、U02、U03 | 7 |
| [ResourceObserver.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceObserver.tsx#L588) | 588, 612, 654 | O03、O04、O05 | 3 |
| [ResourceRecovery.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceRecovery.tsx#L124) | 124, 284, 375, 656 | H01（H02・H05・H06で共用）、H03、H04、H07 | 4 |
| [ResourceResidentCard.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceResidentCard.tsx#L164) | 164, 349, 382, 516 | R07、R04、R05、R06 | 4 |
| [ResourceUsage.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/ResourceUsage.tsx#L277) | 277 | U06 | 1 |
| [WorldSetFiles.tsx](https://github.com/mikoto2000/Mederium/blob/d7e14a82c3f5f333e8c35be666ceeecd0549307d/ui/src/WorldSetFiles.tsx#L266) | 266, 478 | F02、F03 | 2 |
| 合計 | | | 39 |

| 直接 `<dialog>` を使う表示 | 台帳ID |
| --- | --- |
| 封筒（情景／話題の種） | O06 |
| 公開履歴検索 | O07 |
| しおり一覧／ターンの公開記録 | O08 |

インライン表示には、観察仲間の送信承認（C04）、専用期間の確認（U09）、専用口座の精算（U11）、API形式の送信承認（S12）、世界・場の作成（G03）がある。Windows のトレイ確認・フォールバック、停止通知、ファイル選択・上書きは N01〜N06 を参照。

後続の採否と変更を [#346 の85項目台帳](../issue-346/INVENTORY.md) に記録した。上表は #326 棚卸し時点の記録。
