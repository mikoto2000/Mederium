import { useState, useEffect } from "react";
import type { ReactNode } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type {
  BudgetOverview,
  MoneyPolicyChoice,
  Profile,
} from "./application.js";
export function MoneyPolicyPanel({
  policy,
  preferredProfileId,
  worldId,
  profiles,
  connections = [],
  contracts = [],
  busy,
  onSave,
  children,
}: {
  policy?: BudgetOverview["moneyPolicy"];
  worldId: string;
  preferredProfileId?: string | null;
  profiles: Profile[];
  connections?: import("./application.js").Connection[];
  contracts?: import("./application.js").ModelContractSetting[];
  busy: boolean;
  onSave?: (v: MoneyPolicyChoice) => void;
  children: ReactNode;
}) {
  const [protectedMode, setProtected] = useState(policy?.mode !== "Uncapped");
  const [profileId, setProfileId] = useState(profiles[0]?.id ?? "");
  useEffect(
    () => setProtected(policy?.mode !== "Uncapped"),
    [policy?.mode, policy?.revision],
  );
  useEffect(() => {
    if (!profiles.some((p) => p.id === profileId))
      setProfileId(profiles[0]?.id ?? "");
  }, [profiles, profileId]);
  useEffect(() => {
    if (preferredProfileId && profiles.some((p) => p.id === preferredProfileId))
      setProfileId(preferredProfileId);
  }, [preferredProfileId, profiles]);
  const selected = profiles.find((p) => p.id === profileId);
  const contract = contracts.find((c) => c.id === profileId);
  const conditionsReady =
    !selected ||
    (contract &&
      contract.profileRevision === selected.revision &&
      contract.connectionRevision ===
        connections.find((c) => c.id === selected.connectionId)?.revision);
  return (
    <section className="card">
      <h2>API利用料金</h2>
      <p>
        {policy?.mode === "Protected"
          ? "Mederiumの金額による利用制限が有効です。"
          : policy?.mode === "Uncapped"
            ? "Mederiumの金額による利用制限は適用されません。"
            : "利用料金の上限を設定するか、上限なしで利用するかを選んでください。"}
      </p>
      <ActionDialog title="API利用料金の設定" busy={busy}>
        <label className="checkbox-field">
          <input
            type="checkbox"
            checked={protectedMode}
            onChange={(e) => setProtected(e.target.checked)}
          />
          Mederiumで利用料金の上限を設定する
        </label>
        {protectedMode ? (
          children
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              onSave?.({
                worldId,
                profileId: profileId || null,
                profileRevision: selected?.revision ?? null,
                connectionRevision:
                  connections.find((c) => c.id === selected?.connectionId)
                    ?.revision ?? null,
                contractRevision: contract?.revision ?? null,
                mode: "Uncapped",
                revision: policy?.revision ?? 0,
                confirmed: true,
              });
            }}
          >
            <h3>API利用料金について</h3>
            <p>適用範囲：この箱庭</p>
            {selected && (
              <p>
                送信先：
                {connections.find((c) => c.id === selected.connectionId)?.url ??
                  "接続先画面で確認してください"}{" "}
                · モデル：{selected.modelId}
              </p>
            )}
            <p>
              利用料金や利用上限については、接続先のサービスをご確認ください。API利用料金が発生する場合があります。
            </p>
            <p>
              この接続先では、Mederiumの金額による利用制限は適用されません。
            </p>
            {profiles.length > 0 && (
              <label className="field">
                <span>確認するモデル</span>
                <select
                  value={profileId}
                  onChange={(e) => setProfileId(e.target.value)}
                  required
                >
                  {profiles.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.modelId}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {(!contract || contract.spec.pricing.kind === "Unknown") && (
              <p>この接続先のAPI利用料金は、Mederiumから確認できません。</p>
            )}
            {profileId && policy?.approvedProfiles.includes(profileId) && (
              <p role="status">
                このモデルの現在の接続・料金条件は確認済みです。
              </p>
            )}
            <p>
              接続先やモデルの料金条件が変わった場合は、もう一度確認が必要です。これまでの利用記録・保留は残ります。
            </p>
            {!conditionsReady && (
              <p role="status">
                先に接続先画面で、モデルの接続形式と料金の確認状況を保存してください。
              </p>
            )}
            <label className="checkbox-field">
              <input type="checkbox" required />
              確認しました
            </label>
            <button
              disabled={busy || !onSave || !conditionsReady}
              type="submit"
            >
              上限なしで利用する設定を保存する
            </button>
          </form>
        )}
      </ActionDialog>
    </section>
  );
}
