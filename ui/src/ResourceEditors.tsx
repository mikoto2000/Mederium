import { useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type { DialogDisclosure } from "./ActionDialog.js";
import { AvatarPicker } from "./AgentAvatar.js";
import type {
  Agent,
  Profile,
  Connection,
  World,
  WorldConfiguration,
  Vigor,
  SampleDraft,
  Snapshot,
  ResidentRegistration,
  ResidentRegistrationReview,
} from "./resourceApplication.js";

export function ResourceSampleEditor({
  value,
  busy,
  save,
}: {
  value: SampleDraft;
  busy: boolean;
  save: (value: SampleDraft) => Promise<boolean>;
}) {
  const submitting = useRef(false);
  const definitions = [
    ["world", "世界（WORLD）", value.world],
    ["place", "場（PLACE）", value.place],
    ...value.agents.map(
      (a, i) => [`agent${i}`, `住人${i + 1}（SOUL）`, a] as const,
    ),
  ] as const;
  return (
    <form
      className="sample-review"
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current || busy) return;
        submitting.current = true;
        const data = new FormData(event.currentTarget);
        const read = (prefix: string) => ({
          name: String(data.get(`${prefix}Name`) ?? ""),
          markdown: String(data.get(`${prefix}Markdown`) ?? ""),
        });
        void save({
          world: read("world"),
          place: read("place"),
          agents: [read("agent0"), read("agent1"), read("agent2")],
        }).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <p>
        登録後は会話を停止して世界の背景と住人設定の誤記を訂正できます。持続力評価と場への招待は登録後に行えます。
      </p>
      {definitions.map(([prefix, label, definition]) => (
        <fieldset key={prefix} disabled={busy}>
          <legend>{label}</legend>
          <label>
            名前
            <input
              name={`${prefix}Name`}
              required
              maxLength={100}
              defaultValue={definition.name}
            />
          </label>
          <label>
            本文
            <textarea
              name={`${prefix}Markdown`}
              defaultValue={definition.markdown}
            />
          </label>
        </fieldset>
      ))}
      <button disabled={busy}>この内容で登録確定</button>
    </form>
  );
}
const text = (form: FormData, key: string) => String(form.get(key) ?? "");
export function residentModelLabel(
  profile: Profile,
  connections: Connection[],
) {
  const connection = connections.find(
    (item) => item.id === profile.connectionId,
  );
  if (!connection) return profile.modelId;
  const sameName = connections.some(
    (item) => item.id !== connection.id && item.name === connection.name,
  );
  const destination = sameName
    ? `${connection.name}（${connection.url}）`
    : connection.name;
  return `${destination} · ${profile.modelId}`;
}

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
        />
      </label>
      <p>
        {registered
          ? "登録後の背景は閲覧専用です。誤記は管理画面の訂正操作から修正できます。名前と会話の間隔は変更できます。"
          : "背景は空欄でも登録できます。登録後の誤記は、世界を停止してから訂正できます。"}
      </p>
      <label>
        会話の間隔（秒）
        <input
          name="interval"
          type="number"
          min={1}
          max={86400}
          aria-describedby="world-interval-range"
          required
          defaultValue={value?.intervalSeconds ?? 180}
          disabled={busy}
        />
      </label>
      <small id="world-interval-range">1〜86,400秒で入力してください。</small>
      <button disabled={busy}>
        {registered ? "世界の設定を保存" : "世界を登録確定"}
      </button>
    </form>
  );
}

export function ResourceResidentEditor({
  value,
  defaultModelProfileId,
  worldId,
  profiles,
  connections,
  busy,
  save,
  reviewRegistration,
  register,
  saveDefinition,
}: {
  value?: Agent;
  defaultModelProfileId?: string | null;
  worldId: string;
  profiles: Profile[];
  connections: Connection[];
  busy: boolean;
  save?: (value: Agent) => Promise<boolean>;
  saveDefinition?: (
    operationId: string,
    value: Omit<Agent, "worldId">,
  ) => Promise<boolean>;
  reviewRegistration?: (
    value: ResidentRegistration,
  ) => Promise<ResidentRegistrationReview | null>;
  register?: (
    value: ResidentRegistration,
    review: ResidentRegistrationReview | null,
  ) => Promise<boolean>;
}) {
  const [identity, setIdentity] = useState(() => ({
    id: value?.id ?? crypto.randomUUID(),
    commandId: crypto.randomUUID(),
  }));
  const [assessWhenReady, setAssessWhenReady] = useState(false);
  const [assessMemoryTraits, setAssessMemoryTraits] = useState(false);
  const [review, setReview] = useState<{
    request: ResidentRegistration;
    result: ResidentRegistrationReview;
  } | null>(null);
  const [icon, setIcon] = useState(value?.iconDataUrl ?? null);
  const [iconLoading, setIconLoading] = useState(false);
  const iconBusy = useRef(false);
  const submitting = useRef(false);
  const registered = !!value && value.revision > 0;
  const [profileOverride, setProfileOverride] = useState<string>();
  const initialProfile = registered
    ? value.modelProfileId
    : defaultModelProfileId;
  const selectedProfile = profileOverride ?? initialProfile ?? "";
  const unavailableProfile =
    selectedProfile !== "" &&
    !profiles.some(({ id }) => id === selectedProfile);
  const evaluationCount = Number(assessWhenReady) + Number(assessMemoryTraits);
  function clearRegistration() {
    setIdentity({ id: crypto.randomUUID(), commandId: crypto.randomUUID() });
    setAssessWhenReady(false);
    setAssessMemoryTraits(false);
    setProfileOverride(undefined);
    setIcon(null);
    setReview(null);
  }
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (
          submitting.current ||
          busy ||
          iconBusy.current ||
          unavailableProfile
        )
          return;
        submitting.current = true;
        const element = event.currentTarget;
        const form = new FormData(element);
        const agent: Agent = {
          id: identity.id,
          worldId,
          name: text(form, "name"),
          markdown: registered ? value.markdown : text(form, "markdown"),
          revision: value?.revision ?? 0,
          modelProfileId: selectedProfile || null,
          iconDataUrl: icon,
        };
        const request = {
          commandId: identity.commandId,
          value: agent,
          assessWhenReady,
          assessMemoryTraits,
        };
        const submit = async () => {
          if (saveDefinition) {
            const { worldId: _, ...definition } = agent;
            if (
              (await saveDefinition(identity.commandId, definition)) &&
              !registered
            ) {
              element.reset();
              clearRegistration();
            }
          } else if (registered) {
            await save?.(agent);
          } else if (evaluationCount > 0 && !review) {
            const result = await reviewRegistration?.(request);
            if (result) {
              setProfileOverride(selectedProfile);
              setReview({ request, result });
            }
          } else if (
            await register?.(review?.request ?? request, review?.result ?? null)
          ) {
            element.reset();
            clearRegistration();
          }
        };
        void submit().finally(() => {
          submitting.current = false;
        });
      }}
    >
      <fieldset disabled={busy || review !== null} hidden={review !== null}>
        <fieldset disabled={busy} className="avatar-fieldset">
          <AvatarPicker
            name={value?.name ?? "新しい住人"}
            value={icon}
            disabled={busy || review !== null}
            onChange={setIcon}
            onCancel={() => {
              const savedIcon = value?.iconDataUrl ?? null;
              setIcon(savedIcon);
              setReview((current) =>
                current?.request.value.iconDataUrl === savedIcon
                  ? current
                  : null,
              );
            }}
            onBusy={(loading) => {
              iconBusy.current = loading;
              setIconLoading(loading);
            }}
          />
        </fieldset>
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
          />
        </label>
        <p>
          {registered
            ? "登録後のSOULは閲覧専用です。誤記は住人カードの訂正操作から修正できます。名前・アイコン・モデルは変更できます。"
            : "SOULは空欄でも登録できます。登録後の誤記は、世界を停止してから訂正できます。"}
        </p>
        <label>
          会話に使うモデル
          <select
            name="profile"
            value={selectedProfile}
            onChange={(event) => setProfileOverride(event.target.value)}
            disabled={busy}
          >
            <option value="">あとで設定する</option>
            {unavailableProfile && (
              <option value={selectedProfile} disabled>
                利用できなくなったモデル
              </option>
            )}
            {profiles.map((profile) => (
              <option key={profile.id} value={profile.id}>
                {residentModelLabel(profile, connections)}
                {profile.id === defaultModelProfileId && "（登録時の既定）"}
              </option>
            ))}
          </select>
        </label>
        <ResourceRecipient
          profileId={selectedProfile || null}
          profiles={profiles}
          connections={connections}
        />
        {!registered && !saveDefinition && (
          <>
            <label className="checkbox-field">
              <input
                name="assessWhenReady"
                type="checkbox"
                checked={assessWhenReady}
                onChange={(event) => setAssessWhenReady(event.target.checked)}
                disabled={busy}
              />
              設定が揃っていれば、登録時に1回だけ持続力を評価する
            </label>
            <label className="checkbox-field">
              <input
                name="assessMemoryTraits"
                type="checkbox"
                checked={assessMemoryTraits}
                onChange={(event) =>
                  setAssessMemoryTraits(event.target.checked)
                }
                disabled={busy}
              />
              設定が揃っていれば、登録時に1回だけ記憶特性を評価する
            </label>
            <p>
              送信回数は最大{evaluationCount}
              回です。記憶特性は短期・長期をまとめて評価します。
            </p>
            <p>
              評価では本人の設定を外部送信します。送信先と料金は登録前の確認欄に表示します。設定が足りない場合は準備待ちで登録します。設定をあとで揃えても自動評価しません。
            </p>
            <p>登録後、場への招待は別の操作で行えます。</p>
          </>
        )}
      </fieldset>
      {unavailableProfile && (
        <p role="alert">
          選んだモデルは利用できなくなりました。
          {review && "入力に戻り、"}
          別のモデルか「あとで設定する」を選んでください。
        </p>
      )}
      {review && (
        <section aria-label="登録時の評価を確認">
          <p>{review.request.value.name}を登録します。</p>
          {review.result.recipient ? (
            <dl>
              <dt>接続先</dt>
              <dd>
                {review.result.recipient.connection}（
                {review.result.recipient.url}）
              </dd>
              <dt>モデル</dt>
              <dd>{review.result.recipient.model}</dd>
            </dl>
          ) : (
            <p>送信先を確認できません。選んだ評価は準備待ちで登録します。</p>
          )}
          <p>
            {assessWhenReady && "持続力 最大1回。"}
            {assessMemoryTraits && "記憶特性（短期・長期） 最大1回。"}
            合計最大{evaluationCount}回。
          </p>
          <p>
            評価では本人の設定（SOUL）を外部送信します。世界のトークン予算を使用し、接続先で料金が発生する場合があります。
          </p>
          {!review.result.confirmation && review.result.recipient && (
            <p>
              現在の設定では評価は準備待ちです。登録後に住人カードから確認できます。
            </p>
          )}
          <button type="button" disabled={busy} onClick={() => setReview(null)}>
            入力に戻る
          </button>
        </section>
      )}
      <button
        key={review ? "confirm" : "prepare"}
        disabled={busy || iconLoading || unavailableProfile}
      >
        {registered
          ? "住人の設定を保存"
          : evaluationCount > 0 && !review
            ? "評価内容を確認"
            : "住人を登録確定"}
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
          alertEnabled: form.get("alertEnabled") === "on",
          alertThreshold: Number(text(form, "alertThreshold")),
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
        <label className="checkbox-field">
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
          defaultValue={
            value?.timezone ??
            Intl.DateTimeFormat().resolvedOptions().timeZone ??
            "UTC"
          }
          list="world-timezones"
          required
          disabled={busy}
        />
      </label>
      <datalist id="world-timezones">
        <option value="UTC" />
        <option value="Asia/Tokyo" />
        <option value="America/New_York" />
        <option value="America/Los_Angeles" />
        <option value="Europe/London" />
        <option value="Europe/Paris" />
      </datalist>
      <p>
        設定を変更しても、確定済みの利用や未確定の保留は消えません。保存だけで会話を開始しません。
      </p>
      <label className="checkbox-field">
        <input
          type="checkbox"
          name="alertEnabled"
          defaultChecked={value?.alertEnabled ?? true}
          disabled={busy}
        />
        残量通知を有効にする（有限の上限で通知）
      </label>
      <p>
        世界への計上量が上限に達すると、新規推論を停止して休眠します。
        送信済みの要求により上限を超える場合があります。
      </p>
      <label>
        通知する残量の割合（%）
        <input
          type="number"
          name="alertThreshold"
          min={0}
          max={100}
          step={1}
          required
          defaultValue={value?.alertThreshold ?? 20}
          disabled={busy}
        />
      </label>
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

function changedLines(before: string, after: string) {
  const oldLines = before.split("\n");
  const newLines = after.split("\n");
  let start = 0;
  while (
    start < oldLines.length &&
    start < newLines.length &&
    oldLines[start] === newLines[start]
  )
    start++;
  let end = 0;
  while (
    end < oldLines.length - start &&
    end < newLines.length - start &&
    oldLines[oldLines.length - end - 1] === newLines[newLines.length - end - 1]
  )
    end++;
  return {
    before: oldLines
      .slice(start, oldLines.length - end)
      .map((line) => `− ${line}`)
      .join("\n"),
    after: newLines
      .slice(start, newLines.length - end)
      .map((line) => `＋ ${line}`)
      .join("\n"),
  };
}

export function ResourceWorldDeletion({
  world,
  operationContext,
  stopped,
  busy,
  save,
}: {
  world: World;
  operationContext: Snapshot["operationContext"];
  stopped: boolean;
  busy: boolean;
  save: (
    world: World,
    context: Snapshot["operationContext"],
  ) => Promise<boolean>;
}) {
  const [original, setOriginal] = useState<{
    world: World;
    context: Snapshot["operationContext"];
  }>();
  const [confirmation, setConfirmation] = useState("");
  const current =
    original &&
    world.id === original.world.id &&
    world.revision === original.world.revision &&
    operationContext?.sessionId === original.context?.sessionId &&
    operationContext?.epoch === original.context?.epoch;
  const canDelete = Boolean(
    stopped &&
    !busy &&
    current &&
    original?.context &&
    confirmation === original.world.name,
  );
  return (
    <ActionDialog
      title="世界を削除する"
      busy={busy}
      onOpened={() => {
        setOriginal({ world, context: operationContext });
        setConfirmation("");
      }}
      onClosed={() => {
        setOriginal(undefined);
        setConfirmation("");
      }}
    >
      <p>対象の世界は「{original?.world.name ?? world.name}」です。</p>
      <p>
        世界と場の定義、公開された会話・行動の履歴を削除します。削除した世界は元に戻せません。住人は世界未所属に戻り、本人の記憶・経験は残ります。
      </p>
      <p>
        接続先、登録モデル、APIキー、アプリ共通設定と、確定済みの利用実績は保持します。
      </p>
      {!stopped && <p>観察画面で「停止」を選び、操作を開き直してください。</p>}
      {original && !current && (
        <p>世界または状態が変わりました。閉じてから開き直してください。</p>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (canDelete && original)
            void save(original.world, original.context);
        }}
      >
        <label>
          確認のため世界名を入力
          <input
            autoComplete="off"
            disabled={!current || !stopped || busy}
            value={confirmation}
            onChange={(event) => setConfirmation(event.currentTarget.value)}
          />
        </label>
        <button type="submit" disabled={!canDelete}>
          この世界を削除する
        </button>
      </form>
    </ActionDialog>
  );
}

export function DefinitionCorrection({
  definition,
  definitionName,
  operationContext,
  revisionGuard,
  stopped,
  busy,
  save,
  disclosure,
}: {
  definition: World | Agent;
  definitionName: "WORLD" | "SOUL";
  operationContext: { sessionId: string; epoch: string };
  revisionGuard?: number;
  stopped: boolean;
  busy: boolean;
  disclosure?: DialogDisclosure;
  save: (
    definition: World | Agent,
    markdown: string,
    context: typeof operationContext,
  ) => Promise<boolean>;
}) {
  const [original, setOriginal] = useState<{
    definition: World | Agent;
    context: typeof operationContext;
    revisionGuard?: number;
  }>();
  const [markdown, setMarkdown] = useState("");
  const [reviewed, setReviewed] = useState(false);
  const [agreed, setAgreed] = useState(false);
  const current = Boolean(
    stopped &&
    original &&
    original.definition.id === definition.id &&
    original.definition.revision === definition.revision &&
    original.revisionGuard === revisionGuard &&
    original.context.sessionId === operationContext.sessionId &&
    original.context.epoch === operationContext.epoch,
  );
  const changed =
    original !== undefined && original.definition.markdown !== markdown;
  const diff =
    reviewed && original
      ? changedLines(original.definition.markdown, markdown)
      : null;
  return (
    <>
      <ActionDialog
        title={
          definitionName === "WORLD"
            ? "世界の背景の誤記訂正"
            : "住人設定の誤記訂正"
        }
        buttonLabel="誤記を訂正する"
        busy={busy}
        disabled={!stopped}
        disclosure={disclosure}
        onOpened={() => {
          setOriginal({
            definition,
            context: { ...operationContext },
            revisionGuard,
          });
          setMarkdown(definition.markdown);
          setReviewed(false);
          setAgreed(false);
        }}
      >
        {original && (
          <>
            <p>
              登録確定後は原則として本文を変更しないことを推奨します。誤記訂正の範囲を超える変更は、設定と過去の経験・記憶の間に矛盾を生む可能性があります。訂正しても記憶や持続力は変化しません。
            </p>
            <label>
              {definitionName}
              <textarea
                aria-label="訂正後の本文"
                value={markdown}
                disabled={busy || !current}
                onChange={(event) => {
                  setMarkdown(event.currentTarget.value);
                  setReviewed(false);
                  setAgreed(false);
                }}
              />
            </label>
            {!current && (
              <p>
                世界か設定の状態が変わりました。閉じてから開き直してください。
              </p>
            )}
            <button
              type="button"
              disabled={busy || !current || !changed}
              onClick={() => setReviewed(true)}
            >
              差分を確認する
            </button>
            {diff && (
              <>
                <h3>変更前（−）</h3>
                <pre className="definition-diff">
                  {diff.before || "削除なし"}
                </pre>
                <h3>変更後（＋）</h3>
                <pre className="definition-diff">
                  {diff.after || "追加なし"}
                </pre>
                <label className="checkbox-field">
                  <input
                    type="checkbox"
                    checked={agreed}
                    onChange={(event) => setAgreed(event.currentTarget.checked)}
                  />
                  注意事項を理解しました。
                </label>
                <button
                  type="button"
                  disabled={busy || !current || !agreed || !changed}
                  onClick={() =>
                    void save(original.definition, markdown, original.context)
                  }
                >
                  訂正を確定する
                </button>
              </>
            )}
          </>
        )}
      </ActionDialog>
      {!stopped && !disclosure && (
        <small>
          {definitionName === "WORLD" ? "世界の背景" : "住人設定"}
          の誤記訂正は会話を停止してから行えます。
        </small>
      )}
    </>
  );
}
