# 発話判断の効率化に向けた先行研究サーベイ（初版）

2026-12-23 JST。関連：[Issue #116](https://github.com/mikoto2000/Mederium/issues/116)、[研究ノート](RESEARCH_NOTE.md)。

## 1. 目的と位置付け

利用者の判断により、現行の1,000ターン観察と並行して文献調査を進める。現在の製品・観察条件・H1を変更せず、実装や実モデル比較は始めない。1,000ターン到達後のコスト研究では発話判断を優先する。全住人に毎ターン判断1回、発話成立時のみ生成1回という仮定では、判断・生成回数は N × T + U（住人数N、ターン数T、発話成立ターン数U）になる。実送信数・負荷は別途照合する。

問いは「人間の入力を待たず、観察者が不在でも自然に暮らす複数の住人について、LLMを呼ばずにどこまで発話判断を担えるか」。既存の対話システム・ゲームAI・自律エージェント・古典的NLPを横断し、既存方式と研究上の差分を調べる。自然な沈黙や発話しない自由は欠陥ではない。発話率を最大化する研究ではない。

## 2. 調査方法と限界

初版は探索的な文献サーベイ。検索語群は multiparty turn taking, addressee identification, conversational obligations, non-player character procedural dialogue, self-motivated dialogue, social practices, utility-based action selection, BDI, goal-oriented action planning。ACL Anthology、DiGRA、ISCA Archive、IEEE、ACM、AAAI、著者・研究機関の公開論文、GDCの実務資料を優先した。1966〜2021年の、現代の大規模生成モデルに依存しない研究・技術を選択。小規模ニューラル方式も比較候補として区別して含む。

下記の16件を初回の読解候補とし、公開本文または一次資料の要旨・該当箇所で関連性を確認した。全論文の精読・再現、網羅的な検索・重複除去・適格性審査、研究品質の系統的評価、引用ネットワークの完全な追跡は未実施。従って系統的レビューや新規性の証明ではない。文献の成果とMederiumへの転用仮説を区別する。

## 3. 最も近い先行研究：手続き的な住人同士の対話

| ID・書誌 | 原研究の内容 | Mederiumへの転用仮説・限界 |
| --- | --- | --- |
| P01 Ryan, Mateas, Wardrip-Fruin (2016), [A Lightweight Videogame Dialogue Manager](https://doi.org/10.26503/dl.v2016i1.798), DiGRA/FDG | Talk of the TownのNPC間に、対話行為、会話上の義務、会話目標、会話フレーム等を用いた手続き的対話管理を導入。対話の流れと自然言語表現の責務を分離し、ランダムな会話組立との自然さの比較を報告 | 発話する必要性と発話表現を分ける直接的な先例。本文では離散ターン、二者対話限定、会話目標のプランは事前作成。多人数化、自由記述SOUL、長時間放置、推論削減効果は本研究で検証が必要 |
| P02 Ryan, Mateas, Wardrip-Fruin (2016), [Generative Character Conversations for Background Believability and Storytelling](https://alumni.soe.ucsc.edu/~jor/publications/ryanGenerativeCharacterConversationsDemo.pdf), Social Believability in Games workshop | 同じ対話管理器をNPC双方に適用してプレイヤー入力なしに会話を進めるデモ・構想 | 背景で進行する会話を観察する発想に近い。P01と同一系統で、独立の品質実証や多人数長期運転とみなさない |
| P03 Evans, Short (2014), [Versu—A Simulationist Storytelling System](https://doi.org/10.1109/TCIAIG.2013.2287297), IEEE TCIAIG 6(2), 113–130 | テキスト型の対話劇。反応的な共同プランとして社会的状況を表現し、状況は行動候補を提示するにとどまり、各エージェントが効用に基づき選択 | 役割、約束、日常の共同活動が発話・行動候補を作る構成の先例。ただし記述済みの社会的規則・行動を必要とするため、ユーザーの自由記述による創発性・設定工数との交換条件がある |
| P04 McCoy et al. (2014), [Social Story Worlds With Comme il Faut](https://doi.org/10.1109/TCIAIG.2014.2304692), IEEE TCIAIG 6(2), 97–112 | Prom Weekの基盤。特性、感情、関係、過去の社会的出来事を表現する規則系で、文脈に合う社会的行為を選択する | 関係性・個性を古典的選択に生かす例。ただし著者が記述した社会的規則への依存があり、自律放置の体験や自由な文章定義への適用は未確認 |
| P05 Suzuki, Ishii, Okada (1998), [Organizing Self-Motivated Dialogue with Autonomous Creatures](https://doi.org/10.21437/ICSLP.1998-74), ICSLP（[公開本文](https://www.isca-archive.org/icslp_1998/suzuki98_icslp.pdf)） | ATRのTalking Eye。タスク達成だけを目的としない自発的な日常会話と自律的な計算構成を検討し、対人印象の実験を報告 | 会話の目的達成と人格・親しみの印象を分離する発想が合う。人間とシステムの音声対話で、MederiumのNPC同士の離散ターン・長期観察とは異なる |

P01の本文（Preliminary Definitions、Core Notions、Related Work）では、対話中の質問への応答期待、会話目標、対話の表現と進行管理が区別されている。関連研究としてVersuやTraumの対話研究も挙げており、ゲームAIと対話システムの交差領域は実際に存在する。P01/P02は特に先に精読する価値がある。P01の会話自然さの比較対象はランダム組立であり、現行LLM方式に対する非劣性を示したものではない。

## 4. 発話権管理・多人数対話・古典的NLP

| ID・書誌 | 原研究の内容 | 転用仮説・限界 |
| --- | --- | --- |
| P06 Sacks, Schegloff, Jefferson (1974), [A Simplest Systematics for the Organization of Turn-Taking for Conversation](https://doi.org/10.2307/412243), Language 50(4), 696–735 | 人間の会話における次話者の指名・自発的な発話・現話者の継続等の局所的な発話順序を記述 | 現話者が次を指名した場合と、誰でも話題を始め得る場合を区別する基礎。人間の会話の記述であってMederium用の実装・品質評価ではない |
| P07 Skantze (2021), [Turn-taking in Conversational Systems and Human-Robot Interaction: A Review](https://doi.org/10.1016/j.csl.2020.101178), Computer Speech & Language 67, 101178 | 発話終了予測、中断、視線や発話などの手がかり、多人数対話を整理したレビュー | 関連文献の入口。音声・非言語手がかりはMederiumの表示ログに存在しない場合があり、音声応答の短い遅延をそのまま成功条件としない |
| P08 Bohus, Horvitz (2011), [Decisions About Turns in Multiparty Conversation: From Perception to Action](https://www.microsoft.com/en-us/research/publication/decisions-turns-multiparty-conversation-perception-action/)（[本文](https://erichorvitz.com/ICMI_2011_decision_theoretic_turn_taking.pdf)）, ICMI | 会話状態の不確実性、結果の費用、処理遅延を考慮し、発話権の取得と待機を期待効用で比較。過去ログを用いた分析 | 発話と待機の価値を同じ尺度で比較する設計。元の音声タスクは長い沈黙で発話を促す制約等があり、その制約をテラリウムに無条件に転用しない |
| P09 Traum, Rickel (2002), [Embodied Agents for Multi-party Dialogue in Immersive Virtual Worlds](https://doi.org/10.1145/544862.544922), AAMAS | 仮想空間内の複数参加者について、近接、注意、会話参加、発話と非言語行動を扱う | 場内状態と会話参加を分離し、実際の参加・注意から反応候補を捉える参照。3D・視線などを仮定せず、既存状態で何が取得できるかから検討 |
| P10 Traum, Allen (1994), [Discourse Obligations in Dialogue Processing](https://aclanthology.org/P94-1001/), ACL | 質問と応答のつながりを、意図や目標とは別の会話上の義務で説明 | 指名質問や未回答の問いを反応候補にする発想。義務を強制発話や既存の約束管理機能へ直結させず、拒否・保留・沈黙も許す |
| P11 Raux, Eskenazi (2009), [A Finite-State Turn-Taking Model for Spoken Dialog Systems](https://aclanthology.org/N09-1071/), NAACL-HLT | 非決定的有限状態機械と費用行列で発話権行動を選択。発話終了検出に適用した評価 | 発話中・待機等の限定状態、費用・遷移の扱いの参考。既にターン境界が確定するMederiumには音声終端検出をそのまま導入しない |
| P12 Ouchi, Tsuboi (2016), [Addressee and Response Selection for Multi-Party Conversation](https://aclanthology.org/D16-1231/), EMNLP | 多人数対話における宛先と応答を文脈から選択するRNNモデルを評価 | テキストの話者・宛先・文脈を区別する評価の参考。小規模学習型モデルの比較候補で、純粋な規則系ではない。また宛先選択だけで自発的発話判断を解決したとはいえない |
| P13 Weizenbaum (1966), [ELIZA—A Computer Program for the Study of Natural Language Communication Between Man and Machine](https://doi.org/10.1145/365153.365168), CACM 9(1), 36–45 | キーワードと文章の変換規則による入力への応答 | 名前・関心語等の規則ベース特徴量の発想。自発的発話の要否、多人数発話権、長期関係性を評価した方式ではなく、単純な文字一致だけで沈黙させない |

追加の追跡候補：Jovanovic & op den Akker (2004), [Towards Automatic Addressee Identification in Multi-party Dialogues](https://aclanthology.org/W04-2317/)（書誌確認済み、要精読）、Bohus & Horvitz (2009), [Models for Multiparty Engagement in Open-World Dialog](https://www.microsoft.com/en-us/research/publication/models-multiparty-engagement-open-world-dialog/)（会話への参加・離脱、今回は会話への関与と物理的な場の参加を区別して調べる）。初版16件の表とは別の次回追跡対象とする。

## 5. ゲームAI・自律エージェントの意思決定

| ID・書誌 | 原研究・技術資料の内容 | 転用仮説・限界 |
| --- | --- | --- |
| P14 Rao, Georgeff (1995), [BDI Agents: From Theory to Practice](https://cdn.aaai.org/ICMAS/1995/ICMAS95-042.pdf), ICMAS | 信念・欲求・意図に基づくエージェントの合理的行動と実装を検討 | 現在の状況、関心、継続中の意図を分離する設計。自然言語のSOUL・H1を完全に構造化することは前提とせず、既存状態との重複や意図の固定化に注意 |
| P15 Dill, Mark (2010), [Improving AI Decision Modeling Through Utility Theory](https://www.gdcvault.com/play/1012410/Improving-AI-Decision-Modeling-Through2d), GDC（実務講演） | 応答曲線、重み付き確率等を用いて行動選択の連続的な評価を改善するゲームAI技法 | 反応の必要性、関心、元気、直近の発話機会をスコア化する候補。既存の元気・抽選と二重に制御しない。査読論文によるMederiumでの実証ではない |
| P16 Orkin (2006), [Three States and a Plan: The AI of F.E.A.R.](https://gdcvault.com/play/1013459/Three-States-and-a-Plan), GDC（実務講演） | 有限状態と探索による行動計画の組み合わせを解説 | 行動の着手・進捗・終了、実現不能時の再計画を考える参考。明示的な行動集合と世界状態を必要とするので、自由な会話の発話判断より後に検討する |

Bates (1994) の believable agents / Oz Project も人物の生きている印象という評価目的について次回追跡する（[著者の当時の講演概要](https://hci.cs.stanford.edu/courses/cs547/speaker.php?date=1994-03-18)）。

## 6. 初回調査から得た設計上の仮説（未採用）

優先度は、実験方式の正式採否ではなく、次に精読・検討する順序。

1. **高：発話機会を評価する軽量な候補選定**。P06/P08/P10/P12を参照し、名前による指名、問いかけ、直近話者、前回の発話からのターン差、住人が知り得る話題、現在の活動など取得できる特徴を分類。明確な反応機会を失わない方法を検討し、不明な場合は既存LLM判断へ委ねる比較候補を残す。宛先・次話者・発話意思は同じではない。
2. **高：効用ベースの発話判断と待機・自発開始の比較**。P03/P08/P15を参照し、待機も正規の選択肢とする。既存の元気・疲労・抽選との責務を照合し、特定住人の恒常的な排除、発話の強制・固定化、長期沈黙からの復帰不能を回避できるかを検証する。確率的選択は候補であり、分布や係数は事前に決めない。
3. **中〜高：対話管理と表現の分離**。P01/P02/P03/P10を参照し、発話の要否、応答予定の宛先や対話上の状態、表現生成を分離できるか検討する。1回の既存生成から補助特徴を得る案は別比較にする。追加のLLM呼び出しや出力契約の変更が必要なら利益と負担の両方を数える。
4. **中：軽量モデルとの比較、一括判断**。P12を入口に小規模学習型判定も検討する。ルールのみ、軽量モデル、ルール＋現行LLMの選択的利用を区別。一括判断では住人固有記憶や秘密が別住人へ混入しないことを前提とし、単なるHTTPの回数削減を品質改善とみなさない。
5. **後続：詳細なBDI・計画・社会的規則**。P03/P04/P14/P16は活動完結・関係性・意図の継続に有望だが、自由記述定義と既存製品の前提を大幅に変え得る。初手では導入せず、判断効率化だけで不足する場合に調査する。

例：棚で茶請けを探す住人、回答を待つ住人、静かにお茶を味わう住人が同席する。全員に意味判断を繰り返す代わりに、既存状態や直近の発話から応答機会を推定することが研究候補になる。ただし、静かにしていた住人の自発的な話題開始も魅力であり、長期間候補から除外しない。実状態・生成描写を混同せず、各住人に見える情報の範囲を尊重する。

## 7. 1,000ターン到達後の比較に向けた準備

- 現行系列から用途別実送信数、入力・出力・推論量、キャッシュ、時間、会計を基準計測。住人の参加状態と判断の実装責務を確認する。観察の実ログを保全し、全LLM方式を対照とする。
- 保存済み状態・固定素材で、明示指名、曖昧な宛先、話題転換、活動中の応答、自然な沈黙、自発再開、多人数の発話機会を含む場面を作成する計画。現行LLM判断は参考ラベルであり唯一の正解としない。独立した人手評価で、重要な反応の取りこぼしと不要な呼び出しを測る。
- 候補絞り込みで削減した呼び出しだけでなく、追加分類・計数・再評価・生成・記憶整理を含む総負担を比較する。回数、トークン、時間、電力・費用（取得可能範囲）を区別。
- 連続観察は固定素材の結果を踏まえ別途計画・承認。現行の住人定義・H1・場制約・会計／復旧契約を維持した隔離比較、既存8指標と断続観察の主観評価を行う。品質許容差・削減目標・停止条件は基準計測後に事前登録する。

## 8. 中間結論・未解決事項

発話管理と自然言語生成の分離、住人間の手続き的対話、社会的行動候補の効用選択は既に先行例がある。Mederiumの研究上の問いはそれら自体の新規性ではなく、自由記述の世界・住人と有限容量記憶を持つ多人数の離散ターン型箱庭で、観察者の介入なしに体験を維持したまま、従来のLLM判断の一部を代替できるかである。既存研究がこの条件を全て満たさないと断定するには追加の系統的調査が必要。

初版ではP01、P03、P08、P05を中心に、詳細なアルゴリズム、評価データ、限界を精読し、関連研究・後続研究を追跡することを推奨する。研究候補は未採用。750ターンの確認と1,000ターン観察を継続し、製品コード、利用者DB・設定、推論サーバー、実LLM通信には変更を加えない。
