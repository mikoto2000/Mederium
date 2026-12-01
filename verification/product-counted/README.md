# 有限Alpha試験計画の検証

現行binaryは計画JSONの検証だけを行う。通信・鍵取得・推論・旧trial実行経路を持たない。[旧試験の記録](HISTORICAL_PROVIDER_TRIAL.md)は過去の証拠として保存する。

`cargo run -p mederium-desktop --bin mederium-counted-proof --features desktop-shell,custom-protocol,secret-boundary-proof --locked -- --validate-plan ABSOLUTE_FILE`

JSONはmain.rsのAlphaPlanに一致するcamelCase・未知field禁止・16KiB以内。schemaVersion=2、planOnly=true、公式HTTPS接続先、明示model、人格1〜3、ターン1〜10、metadata上限1〜128、生成上限1〜64、出力上限1〜1024、正の整数文字列の世界トークン上限とnano USD上限、最大30分の有効期間、stopOnUnknown=true、automaticRetry=falseを要求する。秘密を含めない。

検証成功は実API利用許可ではない。モデルの現在の仕様確認と別途明示承認を要する。現在は実LLM・有料APIの利用許可を取得していない。
