export const modelContractMessages: Record<string, string> = {
  ModelVerificationRequired:
    "「接続先」→対象モデルの「モデル情報を確認・変更」でモデルの仕様を確認し、「変更を保存」を押してください。その後「料金・能力を設定」を保存してください。",
  ModelBillingMismatch:
    "「接続先」→対象モデルの「モデル情報を確認・変更」で「課金特性」を、今回選んだ「料金の確認」と合わせて保存してください。無課金なら「自己管理・無課金を確認済み」、有料なら「有料」です。",
  ModelCapabilitiesChanged:
    "送信先・モデル・上限の設定が変更されています。対象モデルの「料金・能力を設定」で、表示された変更項目とAPI形式・最大出力のパラメーターを確認して保存してください。",
  ModelPricingChanged:
    "課金条件が変更されています。対象モデルの「料金・能力を設定」で「料金の確認」と、選んだ方式の料金を確認して保存してください。API形式を確認し直す必要はありません。",
  ModelContractMissing:
    "対象モデルの「料金・能力を設定」を開き、API形式・最大出力のパラメーター・料金の確認を設定して保存してください。",
  ModelSourceRequired:
    "「料金・仕様を確認した資料やメモ」に、仕様書のURLまたは確認したサーバー設定を、改行なし・1,000バイト以内で入力してください。",
  ModelApiFormatInvalid:
    "「料金・能力を設定」の「API形式」と「最大出力のパラメーター」を、接続先が対応する組み合わせにしてください。OpenAI Responsesの公式計数は公式OpenAI接続専用です。",
  ModelFixedSnapshotRequired:
    "「モデル情報を確認・変更」で日付付きの固定モデルIDを設定してください。OpenAI Responsesの公式計数では更新される別名を利用できません。",
  ModelPricingInvalid:
    "「料金・能力を設定」で選択した料金方式の金額を確認してください。固定料金は0より大きいUSD、従量料金は0以上のUSDで入力し、キャッシュ入力単価は通常の入力単価以下にしてください。全課金項目の確認にもチェックしてください。",
  ModelContractChanged:
    "開いた後にモデルまたは接続先が変更されました。この画面を閉じて「料金・能力を設定」を開き直してください。入力し直す必要がある変更項目を表示します。",
  ModelTariffRejected:
    "実応答で料金またはトークン上限の想定外を検出しました。対象モデルの「料金・能力を設定」に表示される項目を見直して保存してください。未確定の利用は利用明細で別途確認してください。",
  ModelSettingsUnavailable:
    "スリープまたは終了の処理中のため保存できません。復帰後に画面を開き直して保存してください。",
  ModelSettingsBusyOrChanged:
    "会話・接続確認が動作中、または設定が更新されています。会話を一時停止し、接続確認の終了後にこの画面を開き直して保存してください。入力内容はこの画面に保持しています。",
};
export const modelInformationIssueCodes = [
  "ModelVerificationRequired",
  "ModelBillingMismatch",
  "ModelFixedSnapshotRequired",
];
export const modelContractIssueCodes = Object.keys(
  modelContractMessages,
).filter((code) => !modelInformationIssueCodes.includes(code));
