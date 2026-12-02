import { useRef, useState } from "react";
import type {
  Agent,
  Profile,
  Connection,
  World,
  WorldConfiguration,
  Vigor,
} from "./resourceApplication.js";
const text = (form: FormData, key: string) => String(form.get(key) ?? "");
export function ResourceRecipient({
  profileId,
  profiles,
  connections,
}: {
  profileId: string | null;
  profiles: Profile[];
  connections: Connection[];
}) {
  const profile = profiles.find((p) => p.id === profileId);
  const connection =
    profile && connections.find((c) => c.id === profile.connectionId);
  return profile && connection ? (
    <p>
      送信先: {connection.name} · {connection.url} / モデル: {profile.modelId}
    </p>
  ) : (
    <p>送信先とモデルは、接続設定から確認できます。</p>
  );
}

export function ResourceWorldEditor({
  value,
  busy,
  save,
}: {
  value?: World;
  busy: boolean;
  save: (value: World) => Promise<boolean>;
}) {
  const [id] = useState(() => value?.id ?? crypto.randomUUID());
  const submitting = useRef(false);
  const registered = !!value && value.revision > 0;
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const form = new FormData(event.currentTarget);
        const next: World = {
          id,
          name: text(form, "name"),
          markdown: registered ? value.markdown : text(form, "markdown"),
          revision: value?.revision ?? 0,
          intervalSeconds: Number(text(form, "interval")),
          memoryTurns: value?.memoryTurns ?? 100,
          compressionPercent: value?.compressionPercent ?? 20,
        };
        void save(next).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <label>
        世界の名前
        <input
          name="name"
          defaultValue={value?.name ?? ""}
          required
          maxLength={100}
          disabled={busy}
        />
      </label>
      <label>
        世界の背景
        <textarea
          name="markdown"
          defaultValue={value?.markdown ?? ""}
          readOnly={registered}
          disabled={busy}
          maxLength={65536}
        />
      </label>
      <p>
        {registered
          ? "登録確定した世界の背景は変更できません。名前と会話の間隔は変更できます。"
          : "背景は空欄でも登録できます。登録確定後は変更できません。"}
      </p>
      <label>
        会話の間隔（秒）
        <input
          name="interval"
          type="number"
          required
          defaultValue={value?.intervalSeconds ?? 180}
          disabled={busy}
        />
      </label>
      <button disabled={busy}>
        {registered ? "世界の設定を保存" : "世界を登録確定"}
      </button>
    </form>
  );
}

export function ResourceResidentEditor({
  value,
  worldId,
  profiles,
  connections,
  busy,
  save,
}: {
  value?: Agent;
  worldId: string;
  profiles: Profile[];
  connections: Connection[];
  busy: boolean;
  save: (value: Agent, assessWhenReady: boolean) => Promise<boolean>;
}) {
  const [id, setId] = useState(() => value?.id ?? crypto.randomUUID());
  const submitting = useRef(false);
  const registered = !!value && value.revision > 0;
  const [selectedProfile, setSelectedProfile] = useState(
    value?.modelProfileId ?? "",
  );
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const element = event.currentTarget;
        const form = new FormData(element);
        const agent: Agent = {
          id,
          worldId,
          name: text(form, "name"),
          markdown: registered ? value.markdown : text(form, "markdown"),
          revision: value?.revision ?? 0,
          modelProfileId: text(form, "profile") || null,
          iconDataUrl: value?.iconDataUrl ?? null,
        };
        void save(agent, !registered && form.get("assessWhenReady") === "on")
          .then((ok) => {
            if (ok && !registered) {
              element.reset();
              setId(crypto.randomUUID());
              setSelectedProfile("");
            }
          })
          .finally(() => {
            submitting.current = false;
          });
      }}
    >
      <label>
        住人の名前
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name ?? ""}
          disabled={busy}
        />
      </label>
      <label>
        住人の設定（SOUL）
        <textarea
          name="markdown"
          defaultValue={value?.markdown ?? ""}
          readOnly={registered}
          disabled={busy}
          maxLength={65536}
        />
      </label>
      <p>
        {registered
          ? "登録確定したSOULは変更できません。名前とモデルは変更できます。"
          : "SOULは空欄でも登録できます。登録確定後は変更できません。"}
      </p>
      <label>
        会話に使うモデル
        <select
          name="profile"
          value={selectedProfile}
          onChange={(event) => setSelectedProfile(event.target.value)}
          disabled={busy}
        >
          <option value="">あとで設定する</option>
          {profiles.map((profile) => (
            <option key={profile.id} value={profile.id}>
              {profile.modelId}
            </option>
          ))}
        </select>
      </label>
      <ResourceRecipient
        profileId={selectedProfile || null}
        profiles={profiles}
        connections={connections}
      />
      {!registered && (
        <>
          <label>
            <input name="assessWhenReady" type="checkbox" disabled={busy} />
            設定が揃っていれば、登録時に1回だけ持続力を評価する
          </label>
          <p>
            評価ではSOULを接続先へ外部送信し、世界トークンとAPI利用料金を消費します。未確認のまま登録した場合や設定が不足している場合は、準備待ちで保存します。設定をあとで揃えても自動評価しません。
          </p>
          <p>登録後、場への招待は別の操作で行えます。</p>
        </>
      )}
      <button disabled={busy}>
        {registered ? "住人の設定を保存" : "住人を登録確定"}
      </button>
    </form>
  );
}

export function ResourceTokenSettings({
  value,
  busy,
  save,
}: {
  value?: WorldConfiguration;
  busy: boolean;
  save: (value: WorldConfiguration) => Promise<boolean>;
}) {
  const [mode, setMode] = useState(value?.mode ?? "Capped");
  const submitting = useRef(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const form = new FormData(event.currentTarget);
        const cycle = text(form, "cycle") as WorldConfiguration["cycle"];
        void save({
          mode,
          limit: mode === "Capped" ? text(form, "limit") : null,
          cycle,
          timezone: text(form, "timezone"),
          alertEnabled: value?.alertEnabled ?? true,
          alertThreshold: value?.alertThreshold ?? 20,
        }).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <p>
        世界トークンの上限は、全住人の会話・持続力評価・記憶整理に共通です。API利用料金そのものの上限ではありません。
      </p>
      <label>
        世界の上限
        <select
          name="mode"
          value={mode}
          onChange={(event) =>
            setMode(event.target.value as WorldConfiguration["mode"])
          }
          disabled={busy}
        >
          <option value="Capped">トークン上限を設定</option>
          <option value="Uncapped">上限なし</option>
        </select>
      </label>
      {mode === "Capped" ? (
        <label>
          期間ごとのトークン上限
          <input
            name="limit"
            inputMode="numeric"
            pattern="[1-9][0-9]*"
            defaultValue={value?.limit ?? ""}
            required
            disabled={busy}
          />
        </label>
      ) : (
        <label>
          <input
            name="uncappedConsent"
            type="checkbox"
            required
            disabled={busy}
          />
          API利用料金が継続して発生し得ることを確認しました
        </label>
      )}
      <label>
        更新周期
        <select
          name="cycle"
          defaultValue={value?.cycle ?? "Manual"}
          disabled={busy}
        >
          <option value="Manual">手動</option>
          <option value="Daily">毎日</option>
          <option value="Monthly">毎月</option>
        </select>
      </label>
      <label>
        期間のタイムゾーン
        <input
          name="timezone"
          defaultValue={value?.timezone ?? "UTC"}
          required
          disabled={busy}
        />
      </label>
      <p>
        設定を変更しても、確定済みの利用や未確定の保留は消えません。保存だけで会話を開始しません。
      </p>
      <button disabled={busy}>世界の上限を保存</button>
    </form>
  );
}

export function ResourceVigorSettings({
  value,
  busy,
  save,
}: {
  value: Vigor;
  busy: boolean;
  save: (value: Vigor) => Promise<boolean>;
}) {
  const submitting = useRef(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const next = String(
          new FormData(event.currentTarget).get("vigor"),
        ) as Vigor;
        void save(next).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <label>
        世界の活気
        <select name="vigor" defaultValue={value} disabled={busy}>
          <option value="Calm">のんびり</option>
          <option value="Moderate">ほどほど</option>
          <option value="Lively">にぎやか</option>
        </select>
      </label>
      <p>これからの日常の過ごし方に反映します。</p>
      <button disabled={busy}>活気を保存</button>
    </form>
  );
}
