# G2の無通信画面fixture

現行binaryは実API campaignを実行しない。旧承認・金銭／Requests口座を使うコマンドは廃止した。[旧試験の記録](HISTORICAL_ALPHA_CAMPAIGN.md)は過去の証拠として保存する。

`cargo build -p mederium-desktop --bin mederium-playable-proof --features desktop-shell,custom-protocol,playable-proof --locked`

`--prepare-only NEW_ABSOLUTE_DIRECTORY`は専用generation-2 DBへサンプル3名をPending・未参加で登録し、公開snapshotと所有markerを保存する。通信・鍵・元気の無料付与はない。

`--view-only EXISTING_ABSOLUTE_DIRECTORY`は所有markerを検査し、通常と同じG2コマンド／画面を開く。推論と資格情報変更は無効。閉じる際は通常の停止・drainを使う。

これは画面fixtureであり、正常ターン数、500ターン検証、実モデル評価の証拠ではない。
