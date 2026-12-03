import { useId, useState } from "react";
import type {
  Connection,
  DiscoveredModel,
  PlaintextConsent,
  Profile,
  ResourceApplicationService,
  RouteReview,
  Snapshot,
  TokenModelSetting,
} from "./resourceApplication.js";
import { ActionDialog } from "./ActionDialog.js";
import type { ResourceCommand } from "./ResourceManagement.js";
type Props = {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
};
const field = (form: FormData, name: string) => String(form.get(name) ?? "");
function ConnectionEditor({
  value,
  busy,
  save,
}: {
  value?: Connection;
  busy: boolean;
  save: (value: Connection) => Promise<boolean>;
}) {
  const [id, setId] = useState(() => value?.id ?? crypto.randomUUID());
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const element = event.currentTarget;
        const form = new FormData(element);
        void save({
          id,
          revision: value?.revision ?? 0,
          name: field(form, "name"),
          url: field(form, "url"),
          authMode: field(form, "auth"),
        }).then((ok) => {
          if (ok && !value) {
            element.reset();
            setId(crypto.randomUUID());
          }
        });
      }}
    >
      <label>
        接続名
        <input
          name="name"
          defaultValue={value?.name ?? ""}
          required
          maxLength={100}
          disabled={busy}
        />
      </label>
      <label>
        送信先のAPI URL
        <input
          name="url"
          type="url"
          defaultValue={value?.url ?? "https://api.openai.com/v1"}
          required
          disabled={busy}
        />
      </label>
      <label>
        認証
        <select
          name="auth"
          defaultValue={value?.authMode ?? "bearer"}
          disabled={busy}
        >
          <option value="bearer">APIキーを使う</option>
          <option value="none">認証なし</option>
        </select>
      </label>
      <button disabled={busy}>接続先を保存</button>
    </form>
  );
}
function ProfileEditor({
  value,
  connection,
  models,
  busy,
  save,
}: {
  value?: Profile;
  connection: Connection;
  models: DiscoveredModel[];
  busy: boolean;
  save: (value: Profile) => Promise<boolean>;
}) {
  const [id, setId] = useState(() => value?.id ?? crypto.randomUUID());
  const list = useId();
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const element = event.currentTarget;
        const form = new FormData(element);
        void save({
          id,
          connectionId: connection.id,
          modelId: field(form, "model"),
          contextLimit: Number(field(form, "context")),
          maxOutput: Number(field(form, "output")),
          countTowardsWorldBudget: form.has("countTowardsWorldBudget"),
          verification: "Manual",
          source: field(form, "source"),
          confirmedAt: "",
          revision: value?.revision ?? 0,
        }).then((ok) => {
          if (ok && !value) {
            element.reset();
            setId(crypto.randomUUID());
          }
        });
      }}
    >
      <p>
        モデルIDと上限を手入力します。一覧の取得だけでは能力や安全条件を確定しません。
      </p>
      <label>
        モデルID
        <input
          name="model"
          list={list}
          defaultValue={value?.modelId ?? ""}
          required
          disabled={busy}
        />
      </label>
      <datalist id={list}>
        {models.map((model) => (
          <option key={model.id} value={model.id} />
        ))}
      </datalist>
      <label>
        コンテキスト上限
        <input
          name="context"
          type="number"
          defaultValue={value?.contextLimit ?? ""}
          required
          disabled={busy}
        />
      </label>
      <label>
        総出力上限
        <input
          name="output"
          type="number"
          defaultValue={value?.maxOutput ?? ""}
          required
          disabled={busy}
        />
      </label>
      <label>
        <input
          name="countTowardsWorldBudget"
          type="checkbox"
          defaultChecked={value?.countTowardsWorldBudget ?? true}
          disabled={busy}
        />
        世界のトークン予算に計上する
      </label>
      <p>
        無効でも利用量を記録し、住人の元気を消費します。世界の休眠中はどちらの設定でも新規推論を停止します。
      </p>
      <label>
        確認した公式情報の参照先
        <input
          name="source"
          defaultValue={value?.source ?? ""}
          required
          disabled={busy}
        />
      </label>
      <p>
        総出力にはreasoning等も含みます。保存後、現在のモデルに適用できる安全条件を別に確認します。モデル変更でも世界の利用や保留、住人の確定済み元気はリセットしません。
      </p>
      <button disabled={busy}>モデル情報を保存</button>
    </form>
  );
}
function ConnectionCard({
  connection,
  snapshot,
  service,
  busy,
  command,
}: Props & { connection: Connection }) {
  const [route, setRoute] = useState<RouteReview | null>(null);
  const [plaintext, setPlaintext] = useState<PlaintextConsent>("Denied");
  const [models, setModels] = useState<DiscoveredModel[]>([]);
  const credential = snapshot.credentialStates.find(
    (c) => c.connectionId === connection.id,
  )?.metadata;
  const connectionApplied = snapshot.catalog.connections.some(
    (c) => c.id === connection.id && c.revision === connection.revision,
  );
  const profiles = snapshot.editingCatalog.profiles.filter(
    (p) => p.connectionId === connection.id,
  );
  return (
    <article className="settings-card">
      <h4>{connection.name}</h4>
      <p>送信先: {connection.url}</p>
      {!connectionApplied && (
        <p role="status">
          接続先の変更は反映待ちです。反映後にキー登録と送信経路を確認できます。
        </p>
      )}
      <ActionDialog
        title={`${connection.name}の設定`}
        buttonLabel="接続先を編集"
        busy={busy}
      >
        <ConnectionEditor
          value={connection}
          busy={busy}
          save={(value) =>
            command(
              () => service.saveConnection(value),
              "接続先の変更を受け付けました。",
            )
          }
        />
      </ActionDialog>
      {credential ? (
        <>
          <p>
            APIキー:{" "}
            {credential.state === "Stored"
              ? "登録済み"
              : credential.state === "RequiresRebind"
                ? "再登録が必要"
                : "未登録"}
            {credential.cleanupPending ? "（以前の登録の削除を確認中）" : ""}
          </p>
          <ActionDialog
            title="APIキーを登録"
            busy={busy}
            disabled={!snapshot.credentialStorageEnabled || !connectionApplied}
          >
            <p>
              キーはOSの保護された保存領域に保存します。この画面から読み出す機能はありません。
            </p>
            <form
              onSubmit={(event) => {
                event.preventDefault();
                const input = event.currentTarget.elements.namedItem(
                  "key",
                ) as HTMLInputElement;
                const secret = input.value;
                input.value = "";
                void command(
                  () =>
                    service.setCredential(
                      {
                        connectionId: connection.id,
                        connectionRevision: connection.revision,
                        credentialRevision: credential.revision,
                      },
                      secret,
                    ),
                  "APIキーを登録しました。",
                );
              }}
            >
              <label>
                APIキー
                <input
                  name="key"
                  type="password"
                  autoComplete="off"
                  spellCheck={false}
                  required
                  disabled={busy}
                />
              </label>
              <button disabled={busy}>OSの保存領域へ登録</button>
            </form>
          </ActionDialog>
          <ActionDialog
            title="APIキーを削除"
            busy={busy}
            disabled={!snapshot.credentialStorageEnabled || !connectionApplied}
          >
            <p>
              この接続先のキー登録を削除します。過去の利用や未確定の保留は残ります。
            </p>
            <button
              disabled={busy}
              onClick={() =>
                void command(
                  () =>
                    service.deleteCredential({
                      connectionId: connection.id,
                      connectionRevision: connection.revision,
                      credentialRevision: credential.revision,
                    }),
                  "APIキーの削除結果を確認しました。",
                )
              }
            >
              この接続先のキーを削除
            </button>
          </ActionDialog>
        </>
      ) : (
        <p>キーの登録状態を確認できません。</p>
      )}
      <ActionDialog
        title="送信経路を確認"
        closeOnSuccess={false}
        busy={busy}
        disabled={!snapshot.realInferenceEnabled || !connectionApplied}
        onClosed={() => {
          setRoute(null);
          setPlaintext("Denied");
        }}
      >
        <p>
          送信先・IPアドレス・現在のネットワークをアプリで確認します。この操作では推論しません。
        </p>
        <button
          disabled={busy}
          onClick={() =>
            void command(async () => {
              setRoute(
                await service.reviewRoute(
                  connection.id,
                  connection.revision,
                  null,
                ),
              );
              setPlaintext("Denied");
            }, "送信経路を確認しました。")
          }
        >
          現在の経路を確認
        </button>
        {route && (
          <>
            <p>送信先: {route.url}</p>
            <ul>
              {route.addresses.map((address) => (
                <li key={address}>{address}</li>
              ))}
            </ul>
            <p>
              ネットワーク: {route.network} / インターフェース:{" "}
              {route.interface ?? "確認できません"}
            </p>
            {route.plaintext && (
              <>
                <p>
                  暗号化されていない経路です。本文とキーの送信許可を区別します。
                </p>
                <label>
                  平文送信
                  <select
                    value={plaintext}
                    onChange={(event) =>
                      setPlaintext(event.target.value as PlaintextConsent)
                    }
                  >
                    <option value="Denied">許可しない</option>
                    <option value="BodyOnly">本文だけ許可</option>
                    <option value="DedicatedKeyAndBody">
                      この接続専用キーと本文を許可
                    </option>
                  </select>
                </label>
              </>
            )}
            <button
              disabled={busy}
              onClick={() =>
                void command(
                  () => service.approveRoute(route.reviewId, plaintext),
                  "送信経路の確認を保存しました。",
                ).then((ok) => {
                  if (ok) setRoute(null);
                })
              }
            >
              表示した経路を承認
            </button>
          </>
        )}
      </ActionDialog>
      <button
        disabled={busy || !snapshot.realInferenceEnabled || !connectionApplied}
        onClick={() =>
          void command(async () => {
            setModels(
              await service.listConnectionModels(
                connection.id,
                connection.revision,
              ),
            );
          }, "モデル一覧を取得しました。安全条件は別に確認してください。")
        }
      >
        モデル一覧を取得
      </button>
      <ActionDialog title="モデルを手入力で登録" busy={busy}>
        <ProfileEditor
          connection={connection}
          models={models}
          busy={busy}
          save={(value) =>
            command(
              () => service.saveProfile(value),
              "モデル情報を受け付けました。",
            )
          }
        />
      </ActionDialog>
      {profiles.map((profile) => {
        const setting = snapshot.settings.tokenModels.find(
          (m) => m.profileId === profile.id,
        );
        return (
          <section key={`${profile.id}:${profile.revision}`}>
            <h5>{profile.modelId}</h5>
            <ActionDialog title="モデル情報を編集" busy={busy}>
              <ProfileEditor
                value={profile}
                connection={connection}
                models={models}
                busy={busy}
                save={(value) =>
                  command(
                    () => service.saveProfile(value),
                    "モデル情報の変更を受け付けました。",
                  )
                }
              />
            </ActionDialog>
            <ActionDialog
              title="API形式とモデル情報を確認"
              busy={busy}
              disabled={
                !connectionApplied ||
                !snapshot.catalog.profiles.some(
                  (p) => p.id === profile.id && p.revision === profile.revision,
                )
              }
            >
              <ModelTransportEditor
                profile={profile}
                connection={connection}
                setting={setting}
                busy={busy}
                save={(value) =>
                  command(
                    () => service.saveTokenModel(value),
                    "API形式とモデル情報を保存しました。",
                  )
                }
              />
            </ActionDialog>
          </section>
        );
      })}
    </article>
  );
}
function ModelTransportEditor({
  profile,
  connection,
  setting,
  busy,
  save,
}: {
  profile: Profile;
  connection: Connection;
  setting?: TokenModelSetting;
  busy: boolean;
  save: (value: TokenModelSetting) => Promise<boolean>;
}) {
  const [adapter, setAdapter] = useState(setting?.adapter ?? "OpenAIResponses");
  const chat = adapter === "OpenAIChatCompletions";
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        void save({
          profileId: profile.id,
          profileRevision: profile.revision,
          connectionRevision: connection.revision,
          revision: setting?.revision ?? 0,
          modelName: field(form, "modelName"),
          adapter,
          inputMethod: chat ? "Unavailable" : "OpenAIExactInputTokens",
          totalOutputConfirmed: !chat && form.has("totalOutput"),
          evidenceSource: field(form, "evidence"),
        });
      }}
    >
      <label>
        API形式
        <select
          value={adapter}
          onChange={(event) => setAdapter(event.currentTarget.value)}
          disabled={busy}
        >
          <option value="OpenAIResponses">OpenAI Responses</option>
          <option value="OpenAIChatCompletions">
            OpenAI互換 Chat Completions
          </option>
        </select>
      </label>
      <label>
        モデルの表示名
        <input
          name="modelName"
          defaultValue={setting?.modelName ?? profile.modelId}
          required
          disabled={busy}
        />
      </label>
      <label>
        確認した情報の出典
        <input
          name="evidence"
          defaultValue={setting?.evidenceSource ?? profile.source}
          required
          disabled={busy}
        />
      </label>
      {!chat && (
        <label>
          <input
            name="totalOutput"
            type="checkbox"
            defaultChecked={setting?.totalOutputConfirmed ?? false}
            required
            disabled={busy}
          />
          総出力上限に全ての出力成分が含まれることを確認しました
        </label>
      )}
      <button disabled={busy}>API形式とモデル情報を保存</button>
    </form>
  );
}
export function ResourceConnections(props: Props) {
  const { snapshot, service, busy, command } = props;
  return (
    <section aria-label="接続とモデル">
      <h3>接続とモデル</h3>
      <p>
        外部送信にはAPI利用料金がかかる場合があります。料金や料金上限は接続先で管理してください。外部送信には接続経路の承認が必要です。
      </p>

      <ActionDialog title="接続先を追加" busy={busy}>
        <ConnectionEditor
          busy={busy}
          save={(value) =>
            command(
              () => service.saveConnection(value),
              "接続先を受け付けました。",
            )
          }
        />
      </ActionDialog>
      {snapshot.editingCatalog.connections.map((connection) => (
        <ConnectionCard
          key={`${connection.id}:${connection.revision}`}
          {...props}
          connection={connection}
        />
      ))}
      {!snapshot.realInferenceEnabled && (
        <p className="notice">
          外部送信の準備を確認できていません。ローカルの準備を続けられます。
        </p>
      )}
      {!snapshot.settings.nativeMode && (
        <ActionDialog
          title="外部送信を有効にする"
          busy={busy}
          disabled={!snapshot.realInferenceEnabled}
        >
          <p>
            選んだ住人のSOUL、世界と場の背景、会話や記憶を設定した接続先へ送信します。API利用料金が発生します。世界の上限と各モデルの安全条件の確認が必要です。有効化だけで会話や評価を自動開始しません。
          </p>
          <button
            disabled={busy}
            onClick={() =>
              void command(
                () => service.enableNativeMode(snapshot.settings.modeRevision),
                "外部送信の設定を保存しました。会話は明示的に開始してください。",
              )
            }
          >
            内容を確認して有効にする
          </button>
        </ActionDialog>
      )}
    </section>
  );
}
