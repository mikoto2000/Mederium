import type { Snapshot } from "./application.js";
import { EnergyBadge } from "./EnergyBadge.js";
import type { ReactNode } from "react";
import type { SetupTarget } from "./PlaySetupPanel.js";
export function ManagementHub({
  snapshot,
  busy,
  onNavigate,
  onMember,
  editWorld,
  editPlace,
  editResident,
  newResident,
}: {
  snapshot: Snapshot;
  busy: boolean;
  onNavigate: (target: SetupTarget) => void;
  onMember: (id: string, present: boolean) => void;
  editWorld?: ReactNode;
  editPlace?: ReactNode;
  editResident?: (id: string) => ReactNode;
  newResident?: ReactNode;
}) {
  const catalog = snapshot.catalog;
  return (
    <section className="management-hub">
      <h1>箱庭の管理</h1>
      <div className="world-cards">
        <article className="card">
          <small>世界</small>
          <h2>{catalog.world?.name ?? "まだ世界がありません"}</h2>
          {editWorld ?? (
            <button onClick={() => onNavigate("world")}>世界を設定</button>
          )}
        </article>
        <article className="card">
          <small>場所</small>
          <h2>{catalog.place?.name ?? "まだ場所がありません"}</h2>
          {editPlace ?? (
            <button onClick={() => onNavigate("world")}>場所を設定</button>
          )}
        </article>
      </div>
      <div className="section-heading">
        <h2>この世界の住人</h2>
        {newResident ?? (
          <button onClick={() => onNavigate("residents")}>
            住人を迎える・編集
          </button>
        )}
      </div>
      <div className="resident-grid">
        {catalog.agents.map((agent) => {
          const present =
            snapshot.memberships?.some(
              (m) => m.agentId === agent.id && m.present,
            ) ?? false;
          const planned =
            snapshot.editingMemberships?.find((m) => m.agentId === agent.id)
              ?.present ?? present;
          const model = catalog.profiles.find(
            (p) => p.id === agent.modelProfileId,
          );
          return (
            <article key={agent.id} className="card resident-card">
              <span className="resident-avatar" aria-hidden="true">
                {Array.from(agent.name)[0]}
              </span>
              <h3>{agent.name}</h3>
              <EnergyBadge
                name={agent.name}
                value={
                  snapshot.budgets?.accounts.find(
                    (account) =>
                      account.active &&
                      account.agentId === agent.id &&
                      account.scope === "activity",
                  )?.energy
                }
              />
              <p>
                {present ? "参加中" : "未参加"}
                {planned !== present ? "（変更を適用中）" : ""}
              </p>
              <p>モデル：{model?.modelId ?? "未設定"}</p>
              <button
                disabled={busy}
                onClick={() => onMember(agent.id, !planned)}
              >
                {planned ? "場から退出" : "場へ招く"}
              </button>
              {editResident?.(agent.id) ?? (
                <button onClick={() => onNavigate("residents")}>
                  住人を設定
                </button>
              )}
            </article>
          );
        })}
      </div>
      <div className="management-links">
        <button onClick={() => onNavigate("connections")}>
          接続先・モデル
        </button>
        <button onClick={() => onNavigate("budget")}>予算・利用明細</button>
      </div>
    </section>
  );
}
