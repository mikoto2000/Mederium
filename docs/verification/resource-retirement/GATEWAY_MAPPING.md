# 旧NativeGatewayの撤去対応

R29/R31。旧Gatewayのproduction呼出し元は旧Actorの撤去後に残っていない。残る参照は旧Gateway専用integration試験7件、旧count TLS1件、旧input_count内2件である。通常の製品通信はResourceGatewayが所有する。

| 旧試験の保護 | 現行の検証先 |
|---|---|
| Pause後の結果/支払fact、無効化/ネットワーク更新 | resource_driverのcontext/scheduler、resource_bindingのsource再検証、dispatch_permit/transportの送信開始境界。新規送信禁止と送信後Unknownを別に扱う |
| 接続確認の個別承認、旧Unknownを保持する新実行 | resource_probe、resource_stamina_retry、resource_gatewayのfinite_probe/stamina_retry固定TLS。世界の通常口座を開放しない |
| 接続/profile変更で旧承認を失効 | resource_bindingのstamina_draft/source変更試験、NativeHttpSourceのsource/route再検証 |
| 不正purpose本文でも支払fact保持、同一ID再送禁止 | resource_gatewayのnormal_and_memory固定TLS、不正判断/正常失敗とresource_response・resource_ledgerのreceipt/claim試験 |
| 送信後中断/headers/Unknownの保留 | 共用transportの進捗/中断試験、G2 metadata_transport_failure/record_native_outcome/口座別receipt。transportそのものは撤去しない |
| 閉じたadmissionでDNS/新生成なし、補助計数の有限枠 | ResourceGatewayのNoNetwork試験とresource_ledger::metadata_countの有限quota/中断/再実行境界。旧金銭/Requests quotaを新token枠へ戻さない |
| 計数と生成のwire一致/生成1回 | ResourceGatewayのstamina/normal/finite_memory_count固定TLS、resource_payloadとcounted binding。旧金額の1請求というassertは廃止仕様 |

旧body契約・金額・Requestsの試験は現行仕様の試験として数えない。旧ソース/結果はb8905bbのGit履歴で保全する。新G2 TLS群を明示実行し、実APIを呼ばない。
