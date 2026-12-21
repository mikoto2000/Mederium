# E5・E6の固定仕様と再現

## 比較設計

既存のU3経験ブロック、UTF-8バイト数÷4切り上げ、短期8,000／低水位4,000／長期4,000を維持する。原文、話者、順序、出典は保持する。S7の原文では実際に発した人と行動した人が異なる場合を明示し、話者タグをレンダリングとEmbeddingに含める。観察履歴からの復活は禁止。T2では前回の選択結果と今回の最小接頭列だけでグループを再計算する。旧LLM親は出典対応が不明な一塊として単独の候補にし、現在の経験との関連づけに用いない。

| 方式 | 重要度と選択 |
| --- | --- |
| B5 | B3の平均IDFとλ0.70を維持し、MMRの重複度をEmbeddingコサインだけに変更 |
| B6 | B4の特徴度0.50・新しさ0.20・汎用重要度0.30とλ0.70を維持。重複度はEmbedding 0.75とTF-IDFコサイン0.25 |
| B7 | B4の重要度・語彙の重複度を維持し、前後3ターンを候補とする |
| B8 | B7の選択を維持し、前後12ターン内の語彙コサインを近傍順位に使用 |
| B9 | B8の近傍順位だけをEmbeddingコサインへ変更 |

B7–B9はアンカーごとに最大2近傍、最大3件、グループ最大3,600バイト（900単位）の重複可能な一段の星型。単独の長い本文と旧親はグループ上限の適用外で、最後の予算は同じ。類似度が正の候補を小数6桁に丸め、同点は近いターン・小さいID。B7は距離だけ。同値の閾値で一律に落とさず、B8・B9で候補数の枠を共通にした。主体の構造化フィールドが歴史試料に揃わないためハードフィルターは使わず、書かれている話者と主体を保存する。関連性は事実の同一性を意味しない。

星型は連結を推移させない。各候補の新規メンバーの平均重要度と選択済みへの最大冗長度で決定的に順位付けする（小数12桁、同点はID順）。最大は低重要メンバーの巻き込み、合計は大グループ優遇、コスト比は短い経験優遇のため主比較では平均。最終シリアライズの文字・改行・出典をバイトで課金し重複を除く。残り容量に入らない候補は全体を見送り、古い側を残す末尾切断はしない。別アンカーの重複候補から一部だけ入る場合はあり、その分断も計測する。大きくなり続けるクラスタを持たず、分割や状態DBを要する改善は別設計。

T1は既存S1〜S5（G1とG2を個別保存）、T2は空状態から300・386ターン。T3は各96ターンのS6（別件・遠い更新・表現差）とS7（三人の話者と主体、参照・冗談・未確認・伝聞）で、B0/B1/B4とB5〜B9を固定比較。新規素材と正例・負例は出力を見る前に固定。感度追加はS3のB7窓2と5だけ。評価は関連候補、同じグループ、実際の保持を区別する。誤結合率は事前に確認した難しい負例のうち、候補集合にあるペアに限る。一般の精度を推定する設計ではない。

## ローカルモデル

公式テキスト版 `litert-community/embeddinggemma-2-text-270m-litert-lm`、固定版 `9be6e8b90982095dc05c2bd162e4b954ee4dbac7`、SHA-256 `2d079ee2f6f066b1f368e8d7c819f55214eaef1d0513b312321901f30ab286fb`。164,626,432 bytes。元のマルチモーダル公式配布の確認時リビジョンは `f9972ac22e696a105c482202646979e33e4b5a1e`。実測対象は270Mのテキスト版で、公式仕様は130M transformer＋140M埋め込み表、int4 QAT、最大8,192トークン、768次元、縮約128/256/512。100以上の言語を掲げ、日本語は今回のCPU実測でも扱えた。配布ページの表記はApache-2.0。再配布する場合はモデルとランタイムのライセンス・通知を固定版ごとに確認する。実験では再配布しない。 [公式の量子化テキスト版](https://huggingface.co/litert-community/embeddinggemma-2-text-270m-litert-lm) · [公式モデルカード](https://gemma.ai/models/embeddinggemma/model-card-v2/)

LiteRT-LM API 0.20.1のWindows x64、CPU 4スレッドを使用。ローカルファイルを直接ロードし、モデルリポジトリのコードをロードしない。Embedding専用API、対称比較用の公式プレフィックス `task: sentence similarity | query:`＋話者付き原文、ターン番号なし、768次元、float32 L2正規化。長さ超過はERROR、本文の切り詰めや分割平均を許可しない。短い入力は16件まで、UTF-8で1,500バイト超は単独で実行する。初回の長短混合バッチは長い親と同じバッチが重く、完成前に終了した。長さ別実行に切り替えた後、比較条件・素材・モデルは維持した。ベクトルはモデルSHA・固定版・同梱トークナイザー・実行設定・入力表現・正規化からキーを作り、候補として渡されたIDにだけ配列を返す。キャッシュや出力ファイルは選択対象の拡張に使わない。 [公式プレフィックス](https://gemma.ai/models/embeddinggemma/model-card-v2/#1-task-instruction-prefixes) · [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM)

代替候補として多言語E5-small（MIT、固定版 `614241f622f53c4eeff9890bdc4f31cfecc418b3`）と多言語MiniLM-L12-v2（Apache-2.0、固定版 `e8f8c211226b894fcb81acc59f3b34ba3efd5f42`）を確認。後者のAVX2 ONNXを予備取得したが、公式第一候補が実行できたため推論比較は未実施。公式C APIはFFIを介したRust連携の候補。ONNX Runtimeは対応する正式なモデル形式を入手した代替案で、今回の .litertlm の互換性は仮定しない。 [E5-small](https://huggingface.co/intfloat/multilingual-e5-small) · [多言語MiniLM](https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2) · [ONNX Runtime C API](https://onnxruntime.ai/docs/get-started/with-c.html)

## 先行研究

- Parkほか、2023 UIST、arXiv:2304.03442は経験ストリームからの新しさ・重要性・関連性による検索と生成による省察を組み合わせる。保持容量に合わせた不可逆な忘却の直接比較は扱っていない。 [Generative Agents](https://arxiv.org/abs/2304.03442)
- Kim、Baek、Jeong、Hwangの公開プレプリント arXiv:2606.13177は類似度で候補を挙げ、LLM判定で削除・統合・保持を反復する。今回も類似性を候補に使ったが事実の統合はしない。 [MemRefine](https://arxiv.org/abs/2606.13177)
- Kangほかの公開プレプリント arXiv:2607.17545 v2は保持と統合の差を予算・質問応答の正確性で比較する。Yang、Sun、Wei、Huの公開プレプリント arXiv:2601.04463 v2は過去の対話履歴をLLMで自己質問して間欠的に掘り返す。既に忘却した経験を再参照しない設計とは前提が異なる。 [Retain or Consolidate?](https://arxiv.org/abs/2607.17545) · [ProMem](https://arxiv.org/abs/2601.04463)
- ColacoとLahjoujiの公開プレプリント arXiv:2607.08032は文脈の圧縮を下流効用と資源のトレードオフとして整理する。今回の目的は自然な忘却を含む住人の交流で、質問応答の正答率だけで採否を決めない。 [What to Keep, What to Forget](https://arxiv.org/abs/2607.08032)
- 語彙重み・グラフ中心性・冗長度の基礎は以下。B7–B9の局所グループはTextRankやLexRankの中心性ではなく、一段の近傍を使う。 [SaltonとBuckleyのTF-IDF](https://www.sciencedirect.com/science/article/pii/0306457388900210) · [MihalceaとTarauのTextRank](https://aclanthology.org/W04-3252/) · [ErkanとRadevのLexRank](https://arxiv.org/abs/1109.2128) · [CarbonellとGoldsteinのMMR](https://www.cs.cmu.edu/afs/cs/Web/People/jgc/publication/MMR_DiversityBased_Reranking_SIGIR_1998.pdf)

## 再現手順

Python 3.12の隔離環境へ `litert-lm-api==0.20.1`、`numpy==2.2.6`、`psutil==7.1.3` を固定インストール。Hugging Face公式ページの固定版から .litertlm を別ディレクトリへ取得し、ハッシュを照合する。ネットワーク経由の推論は不要。 `PYTHONPATH` に並列ディレクトリの `extractive` を追加する。 `SOURCE_ROOT` は前回の素材・採点票を含む成果物の親。 `BASELINE_RUN` は前回試作の `run01`。 `INPUT_DIR` は新しいGit管理外ディレクトリ。`related-labels.json` をそこにコピーする。 `RUNTIME_CACHE` と `OUT` は実験用の別パスで、`OUT` は未作成にする。

```text
python -B -m unittest -v
python -B holdouts.py INPUT_DIR
python -B run_related.py manifest.json SOURCE_ROOT INPUT_DIR MODEL RUNTIME_CACHE OUT
python -B evaluate.py manifest.json SOURCE_ROOT INPUT_DIR OUT BASELINE_RUN
```

候補・グループ・選択・容量・タイミング・出典評価を別ファイルに保存。 `vectors.npz` やモデル・個別抽出結果はGit管理外。前回B0〜B4の主要結果と連続処理は選択ハッシュで比較する。
