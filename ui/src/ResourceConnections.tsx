import { useContext, useId, useRef, useState } from "react";
import type {
  Connection,
  DiscoveredModel,
  ModelFormatCandidate,
  PlaintextConsent,
  Profile,
  PurposeReasoning,
  ReasoningMode,
  ResourceApplicationService,
  RouteReview,
  Snapshot,
  TokenModelSetting,
} from "./resourceApplication.js";
import { ActionDialog, GuidedDialogContext } from "./ActionDialog.js";
import {
  CommandFeedbackContext,
  CommandTarget,
  InlineCommandFeedback,
  useInputFeedback,
} from "./CommandFeedback.js";
import { residentModelLabel } from "./resourceResidentModel.js";
import { ModelFormatCheck } from "./ModelFormatCheck.js";
import { modelPreparation } from "./ResourcePreparation.js";
import { ModelResponseCheck } from "./ResourceRecovery.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import {
  discoveryScope,
  discoveryState,
  ModelDiscoveryContext,
} from "./resourceModelDiscovery.js";
type Props = {
  snapshot: Snapshot;
  snapshotStale?: boolean;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
};
const defaultGenerationTimeoutSeconds = 500;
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
  const validation = useInputFeedback();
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
          {...validation.props("name")}
          onInvalid={(event) =>
            validation.invalid(event, "接続名を入力してください。")
          }
          onChange={() => validation.clear("name")}
          defaultValue={value?.name ?? ""}
          required
          maxLength={100}
          disabled={busy}
        />
      </label>
      {validation.message("name")}
      <label>
        送信先のAPI URL
        <input
          name="url"
          {...validation.props("url")}
          onInvalid={(event) =>
            validation.invalid(
              event,
              "https:// などから始まる送信先のURLを入力してください。",
            )
          }
          onChange={() => validation.clear("url")}
          type="url"
          defaultValue={value?.url ?? "https://api.openai.com/v1"}
          required
          disabled={busy}
        />
      </label>
      {validation.message("url")}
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
  candidateScope,
  manualLink = false,
  busy,
  save,
}: {
  value?: Profile;
  connection: Connection;
  models: DiscoveredModel[];
  candidateScope?: string;
  manualLink?: boolean;
  busy: boolean;
  save: (value: Profile, scope?: string) => Promise<boolean>;
}) {
  const [id, setId] = useState(() => value?.id ?? crypto.randomUUID());
  const hintId = useId();
  const modelInput = useRef<HTMLInputElement>(null);
  const [modelId, setModelId] = useState(value?.modelId ?? "");
  const [choice, setChoice] = useState<{
    model: DiscoveredModel;
    scope: string;
    fromPicker: boolean;
  }>();
  const [contextInput, setContextInput] = useState<string>();
  const [outputInput, setOutputInput] = useState<string>();
  const [sourceInput, setSourceInput] = useState<string>();
  if (choice && choice.scope !== candidateScope) {
    setChoice(undefined);
    if (choice.fromPicker) setModelId("");
  }
  const discovered = choice?.model;
  function changeModel(id: string, fromPicker: boolean) {
    const model = models.find((entry) => entry.id === id.trim());
    setChoice(
      model && candidateScope
        ? { model, scope: candidateScope, fromPicker }
        : undefined,
    );
    if (id.trim() !== modelId.trim()) {
      setSourceInput(undefined);
      setContextInput(undefined);
      setOutputInput(undefined);
    }
    setModelId(id);
  }
  const saved = value?.modelId === modelId.trim() ? value : undefined;
  const context =
    contextInput ?? saved?.contextLimit ?? discovered?.contextLimit ?? "";
  const output = outputInput ?? saved?.maxOutput ?? discovered?.maxOutput ?? "";
  const missingContext =
    discovered && discovered.contextLimit == null && !context;
  const missingOutput = discovered && discovered.maxOutput == null && !output;
  const missing = [
    !modelId.trim() && "モデルID",
    !context && "コンテキスト容量",
    !output && "最大出力トークン数",
  ].filter(Boolean);
  const invalidLimits = Boolean(
    context && output && Number(output) >= Number(context),
  );
  const validation = useInputFeedback();
  const outputError = invalidLimits
    ? "最大出力トークン数はコンテキスト容量より小さくしてください。"
    : undefined;
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (busy || missing.length || invalidLimits) return;
        const element = event.currentTarget;
        const form = new FormData(element);
        void save(
          {
            id,
            connectionId: connection.id,
            modelId: modelId.trim(),
            contextLimit: Number(field(form, "context")),
            maxOutput: Number(field(form, "output")),
            countTowardsWorldBudget: form.has("countTowardsWorldBudget"),
            verification: "Manual",
            source: field(form, "source"),
            confirmedAt: "",
            revision: value?.revision ?? 0,
          },
          choice?.scope,
        ).then((ok) => {
          if (ok && !value) {
            element.reset();
            setModelId("");
            setChoice(undefined);
            setContextInput(undefined);
            setOutputInput(undefined);
            setSourceInput(undefined);
            setId(crypto.randomUUID());
          }
        });
      }}
    >
      {models.length > 0 && (
        <label>
          取得したモデル
          <select
            value={
              models.some((model) => model.id === modelId) && choice?.fromPicker
                ? modelId
                : ""
            }
            onChange={(event) => changeModel(event.currentTarget.value, true)}
            disabled={busy}
          >
            <option value="">候補を選ぶ</option>
            {models.map((model) => (
              <option key={model.id} value={model.id}>
                {model.id}
              </option>
            ))}
          </select>
        </label>
      )}
      {manualLink && (
        <button
          type="button"
          disabled={busy}
          onClick={() => modelInput.current?.focus()}
        >
          モデルIDを手入力する
        </button>
      )}
      <label>
        モデルID
        <input
          ref={modelInput}
          name="model"
          value={modelId}
          onChange={(event) => changeModel(event.currentTarget.value, false)}
          required
          disabled={busy}
        />
      </label>
      <label>
        文脈容量（入力と出力の合計・トークン）
        <input
          name="context"
          {...validation.props(
            "context",
            missingContext ? `${hintId}-context` : undefined,
          )}
          type="number"
          value={context}
          min={1}
          onChange={(event) => {
            validation.clear("context");
            setContextInput(event.currentTarget.value);
          }}
          onInvalid={(event) =>
            validation.invalid(
              event,
              "文脈容量を1以上の整数で入力してください。",
            )
          }
          required
          disabled={busy}
        />
      </label>
      {validation.message("context")}
      {missingContext && (
        <p id={`${hintId}-context`}>
          コンテキスト容量を取得できませんでした。モデルの仕様またはローカル接続先の設定で、入力と出力を合わせた上限を確認してください。
        </p>
      )}
      <label>
        最大出力トークン数（推論を含む）
        <input
          name="output"
          {...validation.props(
            "output",
            missingOutput ? `${hintId}-output` : undefined,
            outputError,
          )}
          type="number"
          value={output}
          min={1}
          onChange={(event) => {
            validation.clear("output");
            setOutputInput(event.currentTarget.value);
          }}
          onInvalid={(event) =>
            validation.invalid(
              event,
              "最大出力トークン数を1以上の整数で入力してください。",
            )
          }
          required
          disabled={busy}
        />
      </label>
      {validation.message("output", outputError)}
      {missingOutput && (
        <p id={`${hintId}-output`}>
          最大出力トークン数を取得できませんでした。モデルの仕様またはローカル接続先の設定で、推論トークンを含む総出力の上限を確認してください。
        </p>
      )}
      {discovered &&
        (discovered.contextLimit != null || discovered.maxOutput != null) && (
          <p>
            候補の出典は接続先のモデル一覧です。表示された値は手動で調整できます。
          </p>
        )}
      {missing.length > 0 && (
        <p>
          未設定の必須項目は{missing.join("、")}
          です。候補を選ぶか、空欄を入力してください。
        </p>
      )}
      <label className="checkbox-field">
        <input
          name="countTowardsWorldBudget"
          type="checkbox"
          defaultChecked={value?.countTowardsWorldBudget ?? true}
          disabled={busy}
        />
        世界のトークン予算に計上する
      </label>
      <p>
        無効でも利用量を記録します。住人の元気は公開された発話本文の長さに応じて減ります。世界の休眠中はどちらの設定でも新規推論を停止します。
      </p>
      <label>
        出典（任意）
        <input
          name="source"
          value={sourceInput ?? saved?.source ?? ""}
          onChange={(event) => setSourceInput(event.currentTarget.value)}
          maxLength={1000}
          disabled={busy}
        />
      </label>
      <p>
        総出力にはreasoning等も含みます。保存後、現在のモデルに適用できる安全条件を別に確認します。モデル変更でも世界の利用や保留、住人の確定済み元気はリセットしません。
      </p>
      <button disabled={busy || missing.length > 0 || invalidLimits}>
        モデル情報を保存
      </button>
    </form>
  );
}
function connectionFailure(
  operation: "送信先を承認" | "モデル一覧を取得",
  addressHint = "「接続先を編集」でURLを見直し、ネットワークの接続状態を確認してください。",
) {
  const routeHint = "「現在の経路を確認」から送信先を確認し直してください。";
  const messages: Record<string, string> = {
    ConnectionAddressUnresolved: `接続先のアドレスを解決できませんでした。${addressHint}`,
    ConnectionNetworkUnavailable:
      "使えるネットワーク経路を確認できませんでした。ネットワークの接続状態を確認してください。",
    ConnectionRouteChanged: `ネットワークまたは送信経路が変わりました。${
      operation === "送信先を承認"
        ? routeHint
        : "「送信先を承認」を開き、現在の経路を確認して承認し直してください。"
    }`,
    ConnectionRouteBlocked:
      "現在の送信経路が安全条件を満たしていません。接続先がHTTPSに対応しているか確認し、平文の経路では表示された送信許可の条件を確認してください。",
    ConnectionTimedOut:
      "確認が時間内に完了しませんでした。接続先URL、ネットワーク、サーバーの稼働状態を確認してください。",
    RouteReviewExpired: `経路の確認期限が切れました。${routeHint}`,
    RouteApprovalRequired:
      "現在の送信経路の承認を確認できませんでした。「送信先を承認」を開き、現在の経路を確認して承認してください。",
    CredentialUnavailable:
      "APIキーの操作を完了できませんでした。OSの資格情報ストアが利用できるか確認し、ロックやアクセス許可の案内があればOSの手順に従ってください。その後、この接続先の登録状態を確認してください。",
    ModelListAuthenticationRejected:
      "接続先が認証またはアクセスを拒否しました。APIキーの登録状態と、モデル一覧を読み取る権限を確認してください。",
    ModelListEndpointNotFound:
      "接続先にモデル一覧の取得先が見つかりませんでした。接続先URLと、サーバーが /models に対応しているかを確認してください。",
    ModelListHttpRejected:
      "接続先からモデル一覧の取得に失敗したことを示す応答がありました。接続先URL、サーバーの稼働状態、モデル一覧への対応を確認してください。",
    ModelListResponseInvalid:
      "接続先の応答からモデル一覧を読み取れませんでした。サーバーが対応するモデル一覧の形式を確認するか、「モデルを登録」で手入力してください。",
    ModelListCommunicationFailed:
      "接続先との通信が完了しませんでした。接続先URL、ネットワーク、サーバーの稼働状態を確認してください。",
    Conflict:
      "別の処理や設定の変更がありました。対象の接続先の設定を確認し、操作を開き直してください。",
    InvalidInput:
      "操作に必要な入力を確認できませんでした。対象の接続先URLと設定を確認し、操作を開き直してください。",
    AlreadySent:
      "この取得操作は送信済みです。「利用量」で対象の取得結果を確認してください。",
  };
  return (error: unknown) => {
    const detail =
      typeof error === "string" && Object.hasOwn(messages, error)
        ? messages[error]
        : "原因を特定できませんでした。会話を停止した状態で、対象の接続先URLと外部送信の設定を確認してください。";
    return `「${operation}」に失敗しました。${detail}`;
  };
}

const routeFailure = connectionFailure("送信先を承認");
const guidedRouteFailure = connectionFailure(
  "送信先を承認",
  "この画面を閉じて準備画面に戻り、「接続先を編集」でURLを見直してください。ネットワークの接続状態も確認してください。",
);
const modelListFailure = connectionFailure("モデル一覧を取得");
const connectionSaved = "接続先の変更を受け付けました。";
const connectionEditConflict =
  "接続先の設定が変わりました。この画面を閉じ、最新の設定を開き直してください。";
const profileSaved = "モデル情報を受け付けました。";

type ReviewedConnectionFacts = {
  transport: "HTTPS" | "HTTP（暗号化なし）";
  authentication: "認証なし" | "APIキー認証";
  usesKey: boolean;
};

function reviewedConnectionFacts(
  route: RouteReview,
  connection: Connection,
): ReviewedConnectionFacts | undefined {
  if (
    route.connectionId !== connection.id ||
    route.connectionRevision !== connection.revision ||
    route.url !== connection.url ||
    route.authMode !== connection.authMode ||
    (route.authMode !== "none" && route.authMode !== "bearer")
  ) {
    return;
  }
  const https = route.plaintext === false && route.url.startsWith("https://");
  const http = route.plaintext === true && route.url.startsWith("http://");
  if (!https && !http) return;

  return {
    transport: https ? "HTTPS" : "HTTP（暗号化なし）",
    authentication: route.authMode === "none" ? "認証なし" : "APIキー認証",
    usesKey: route.authMode === "bearer",
  };
}

function routeApprovalConsent(
  facts: ReviewedConnectionFacts | undefined,
): PlaintextConsent {
  if (!facts || facts.transport === "HTTPS") return "Denied";
  return facts.usesKey ? "DedicatedKeyAndBody" : "BodyOnly";
}

function ConnectionCard({
  connection,
  snapshot,
  service,
  busy,
  command,
}: Props & { connection: Connection }) {
  const headingId = useId();
  const routeWarningId = useId();
  const feedbackTarget = JSON.stringify([connection.id, connection.revision]);
  const { capturePreviewScope } = useContext(CommandFeedbackContext);
  const [review, setReview] = useState<{
    revision: number;
    approvalRevision?: number | null;
    standalone: boolean;
    isCurrent?: () => boolean;
    route: RouteReview;
  } | null>(null);
  const [keyPlaintextConsent, setKeyPlaintextConsent] = useState(false);
  const [registrationPanel, setRegistrationPanel] = useState<
    "route" | "credential" | "settings"
  >();
  const discovery = useContext(ModelDiscoveryContext);
  const guide = useContext(GuidedDialogContext);
  const routeTarget = `ApproveRoute:${connection.id}`;
  const explainRouteFailure =
    guide?.target === routeTarget ? guidedRouteFailure : routeFailure;
  const [openConnection, setOpenConnection] = useState<Connection>();
  const editingConnection = openConnection ?? connection;
  const editingChanged = editingConnection.revision !== connection.revision;
  const state = discoveryState(snapshot, connection, discovery.results);
  const { credential, applied: connectionApplied, result } = state;
  const models = result && "models" in result ? result.models : [];
  const candidateScope = models.length ? state.key : undefined;
  const profileBusy = busy || !connectionApplied || discovery.stale;
  function saveProfile(
    value: Profile,
    scope: string | undefined,
    notice: string,
  ) {
    return command(
      () => {
        if (!discovery.isCurrent(connection, scope)) throw "Conflict";
        return service.saveProfile(value);
      },
      notice,
      undefined,
      true,
      { completion: "save-profile" },
    );
  }
  const metadataDisabled = busy || discovery.stale || !state.canFetch;
  const canReview =
    snapshot.realInferenceEnabled && connectionApplied && !discovery.stale;
  const canRegisterKey =
    snapshot.credentialStorageEnabled &&
    connectionApplied &&
    !discovery.stale &&
    credential;
  function clearRoute() {
    setReview(null);
    setKeyPlaintextConsent(false);
  }
  function fetchModels() {
    discovery.fetchModels(connection, modelListFailure);
  }
  const listingSummary =
    result && "models" in result
      ? models.length
        ? `モデル候補を${models.length}件取得しました。`
        : "モデル一覧は空でした。"
      : undefined;
  const route =
    review?.revision === connection.revision &&
    review.approvalRevision === state.projection?.approvalRevision &&
    review.isCurrent?.() !== false
      ? review.route
      : null;
  function reviewRoute(source: Element, standalone: boolean) {
    const isCurrent = capturePreviewScope?.(source);
    void command(
      async () => {
        clearRoute();
        const route = await service.reviewRoute(
          connection.id,
          connection.revision,
          null,
        );
        if (isCurrent?.() === false) return;
        setReview({
          revision: connection.revision,
          approvalRevision: state.projection?.approvalRevision,
          standalone,
          isCurrent,
          route,
        });
      },
      "",
      explainRouteFailure,
      false,
    );
  }
  const routeFacts =
    route && connectionApplied
      ? reviewedConnectionFacts(route, connection)
      : undefined;
  const needsKeyPlaintextConsent =
    routeFacts?.transport === "HTTP（暗号化なし）" && routeFacts.usesKey;
  const approvalConsent = routeApprovalConsent(routeFacts);
  const routeControls = (completesGuide: boolean) => (
    <>
      <p>現在の送信経路を確認します。この操作で推論は行いません。</p>
      <button
        disabled={busy}
        onClick={(event) => reviewRoute(event.currentTarget, completesGuide)}
      >
        現在の経路を確認
      </button>
      {route && review?.standalone === completesGuide && (
        <>
          <dl className="review-details route-review-details">
            <dt>送信先</dt>
            <dd>{route.url}</dd>
            <dt>通信方式</dt>
            <dd>{routeFacts?.transport ?? "未確認"}</dd>
            <dt>認証方式</dt>
            <dd>{routeFacts?.authentication ?? "未確認"}</dd>
            <dt>IPアドレス</dt>
            <dd>
              <ul>
                {route.addresses.map((address) => (
                  <li key={address}>{address}</li>
                ))}
              </ul>
            </dd>
            <dt>ネットワーク</dt>
            <dd>{route.network}</dd>
            <dt>インターフェース</dt>
            <dd>{route.interface ?? "確認できません"}</dd>
          </dl>
          {!routeFacts && (
            <p>
              通信方式または認証方式を確認できません。「現在の経路を確認」から確認し直してください。
            </p>
          )}
          {route.plaintext && (
            <p id={`${routeWarningId}-${completesGuide}`}>
              <strong>
                {routeFacts?.usesKey
                  ? "HTTPでは本文とAPIキーが暗号化されません。"
                  : "HTTPでは本文が暗号化されません。"}
              </strong>
              住人設定・記憶・会話などが平文で送られ、盗み見や改ざんのおそれがあります。
              {routeFacts?.usesKey === false
                ? "この接続先では認証にAPIキーを使いません。"
                : routeFacts?.usesKey === true
                  ? "HTTPSを推奨します。APIキーも平文で送られ、盗み見や悪用のおそれがあります。HTTPでキーを送るには、この接続専用の制限付きAPIキーが必要です。"
                  : "通信方式または認証方式を確認できないため、この経路は承認できません。"}
            </p>
          )}
          {needsKeyPlaintextConsent && (
            <label className="checkbox-field">
              <input
                type="checkbox"
                checked={keyPlaintextConsent}
                onChange={(event) =>
                  setKeyPlaintextConsent(event.currentTarget.checked)
                }
                disabled={busy}
                aria-describedby={`${routeWarningId}-${completesGuide}`}
              />
              この接続専用の制限付きAPIキーを平文で送信することに同意する
            </label>
          )}
          <button
            disabled={
              busy ||
              !routeFacts ||
              (needsKeyPlaintextConsent && !keyPlaintextConsent)
            }
            aria-describedby={
              route.plaintext
                ? `${routeWarningId}-${completesGuide}`
                : undefined
            }
            onClick={() => {
              if (
                !routeFacts ||
                (needsKeyPlaintextConsent && !keyPlaintextConsent)
              )
                return;
              void command(
                () => service.approveRoute(route.reviewId, approvalConsent),
                "送信先の承認を保存しました。",
                (error) => {
                  if (
                    error === "RouteReviewExpired" ||
                    error === "ConnectionRouteChanged"
                  )
                    clearRoute();
                  return explainRouteFailure(error);
                },
                completesGuide,
              ).then((ok) => {
                if (ok) clearRoute();
              });
            }}
          >
            {routeFacts?.transport === "HTTP（暗号化なし）"
              ? "平文送信を承認"
              : "表示した送信先を承認"}
          </button>
        </>
      )}
    </>
  );
  const credentialControls = (completesGuide: boolean) =>
    credential && (
      <>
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
              undefined,
              completesGuide,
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
      </>
    );
  const profiles = snapshot.editingCatalog.profiles.filter(
    (p) => p.connectionId === connection.id,
  );
  return (
    <CommandTarget
      as="article"
      className="connection-card"
      aria-labelledby={headingId}
      revision={feedbackTarget}
    >
      <h4 id={headingId}>{connection.name}</h4>
      <p>送信先: {connection.url}</p>
      <InlineCommandFeedback />
      {!connectionApplied && (
        <p role="status">
          接続先の変更を反映しています。画面が更新されたら、キー登録と送信先の承認を確認してください。
        </p>
      )}
      <ActionDialog
        title={`${editingConnection.name}の設定`}
        buttonLabel="接続先を編集"
        guideTarget={`EditConnection:${connection.id}`}
        busy={busy}
        closeOnSuccess="save-connection"
        onOpened={() => setOpenConnection(connection)}
        onClosed={() => setOpenConnection(undefined)}
      >
        {editingChanged && !busy && (
          <p role="status">{connectionEditConflict}</p>
        )}
        <ConnectionEditor
          key={editingConnection.revision}
          value={editingConnection}
          busy={busy || editingChanged || discovery.stale}
          save={(value) =>
            command(
              () => {
                if (!discovery.isEditingCurrent(editingConnection))
                  throw "Conflict";
                return service.saveConnection(value);
              },
              connectionSaved,
              undefined,
              true,
              { completion: "save-connection" },
            )
          }
        />
      </ActionDialog>
      <ActionDialog
        title="生成リクエストのタイムアウト"
        busy={busy}
        disabled={
          !connectionApplied ||
          snapshot.runIntent ||
          snapshot.busy ||
          !["Stopped", "Paused"].includes(snapshot.lifecycle)
        }
      >
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const seconds = Number(
              new FormData(event.currentTarget).get("seconds"),
            );
            void command(
              () =>
                service.saveGenerationTimeout(
                  connection.id,
                  connection.revision,
                  snapshot.generationTimeouts?.[connection.id] ??
                    defaultGenerationTimeoutSeconds,
                  seconds,
                ),
              "生成リクエストのタイムアウトを保存しました。",
            );
          }}
        >
          <p>
            次の生成から適用します。対象は発話判断、会話や行動の生成、記憶整理、持続力評価、記憶特性評価です。標準は
            {defaultGenerationTimeoutSeconds}秒です。
          </p>
          <label>
            生成リクエストのタイムアウト（秒）
            <input
              type="number"
              name="seconds"
              min={120}
              max={600}
              step={1}
              required
              defaultValue={
                snapshot.generationTimeouts?.[connection.id] ??
                defaultGenerationTimeoutSeconds
              }
            />
          </label>
          <button disabled={busy}>タイムアウトを保存</button>
        </form>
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
            guideTarget={`RegisterCredential:${connection.id}`}
            busy={busy}
            disabled={!snapshot.credentialStorageEnabled || !connectionApplied}
          >
            {credentialControls(true)}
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
        title="送信先を承認"
        guideTarget={routeTarget}
        closeOnSuccess={false}
        busy={busy}
        disabled={!snapshot.realInferenceEnabled || !connectionApplied}
        onClosed={clearRoute}
      >
        {routeControls(true)}
      </ActionDialog>
      <button disabled={metadataDisabled} onClick={fetchModels}>
        モデル一覧を取得
      </button>
      {result && "error" in result && (
        <p className="error model-list-error" role="alert">
          {result.error}
        </p>
      )}
      {listingSummary && <p role="status">{listingSummary}</p>}
      <ActionDialog
        title="モデルを登録"
        guideTarget={`profile:${connection.id}`}
        busy={busy}
        closeOnSuccess="save-profile"
        onClosed={() => {
          setRegistrationPanel(undefined);
          clearRoute();
        }}
      >
        <p>
          {connection.name} · 送信先 {connection.url}
        </p>
        {state.reason && <p role="status">{state.reason}</p>}
        {state.needsApproval && (
          <>
            <p>現在の送信先を確認して承認してください。</p>
            <button
              type="button"
              disabled={busy || !canReview}
              onClick={() => setRegistrationPanel("route")}
            >
              送信先を承認
            </button>
          </>
        )}
        {state.needsCredential && (
          <>
            <p>この接続先で使うAPIキーの登録が必要です。</p>
            <button
              type="button"
              disabled={busy || !canRegisterKey}
              onClick={() => setRegistrationPanel("credential")}
            >
              APIキーを登録
            </button>
          </>
        )}
        {registrationPanel === "route" &&
          canReview &&
          state.needsApproval &&
          routeControls(false)}
        {registrationPanel === "credential" &&
          canRegisterKey &&
          state.needsCredential &&
          credentialControls(false)}
        {result && "error" in result && (
          <>
            <p className="error" role="alert">
              {result.error}
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={() => setRegistrationPanel("settings")}
            >
              この接続先の設定を確認
            </button>
          </>
        )}
        {registrationPanel === "settings" && (
          <ConnectionEditor
            key={connection.revision}
            value={connection}
            busy={busy}
            save={(value) =>
              command(
                () => service.saveConnection(value),
                connectionSaved,
                undefined,
                false,
              )
            }
          />
        )}
        {listingSummary && <p role="status">{listingSummary}</p>}
        {(!result || !("models" in result) || !models.length) && (
          <>
            {state.canFetch && (
              <p>
                この接続先からモデル一覧を取得します。料金が発生する場合があります。
              </p>
            )}
            <button
              type="button"
              disabled={metadataDisabled}
              onClick={fetchModels}
            >
              {result ? "もう一度取得" : "モデル一覧を取得"}
            </button>
          </>
        )}
        <ProfileEditor
          connection={connection}
          models={models}
          candidateScope={candidateScope}
          manualLink={!models.length}
          busy={profileBusy}
          save={(value, scope) => saveProfile(value, scope, profileSaved)}
        />
      </ActionDialog>
      {profiles.map((profile) => {
        const setting = snapshot.settings.tokenModels.find(
          (m) => m.profileId === profile.id,
        );
        const initialResponses = setting
          ? undefined
          : responsesDefaults(snapshot, connection, profile);
        const assigned = snapshot.editingCatalog.agents.filter(
          (agent) => agent.modelProfileId === profile.id,
        );
        const applied = snapshot.catalog.profiles.some(
          (p) => p.id === profile.id && p.revision === profile.revision,
        );
        const idle =
          !snapshot.runIntent &&
          !snapshot.busy &&
          ["Paused", "Stopped"].includes(snapshot.lifecycle);
        return (
          <CommandTarget
            as="section"
            key={profile.id}
            revision={JSON.stringify([
              connection.id,
              connection.revision,
              profile.id,
              profile.revision,
              setting?.revision,
            ])}
          >
            <h5>{profile.modelId}</h5>
            <InlineCommandFeedback />
            <p>
              登録済み。
              {modelPreparation(snapshot, profile.id, discovery.stale)?.detail}
            </p>
            {connectionApplied && applied && (
              <ModelResponseCheck
                profile={profile}
                snapshot={snapshot}
                service={service}
                busy={busy}
                command={command}
                buttonLabel="モデルの応答を確認"
                guideTarget={`CheckResponse:${profile.id}`}
              />
            )}
            <ActionDialog title="モデル情報を編集" busy={busy}>
              <ProfileEditor
                key={profile.revision}
                value={profile}
                connection={connection}
                models={models}
                candidateScope={candidateScope}
                busy={profileBusy}
                save={(value, scope) =>
                  saveProfile(
                    value,
                    scope,
                    "モデル情報の変更を受け付けました。",
                  )
                }
              />
            </ActionDialog>
            <ModelContractDialog
              profile={profile}
              connection={connection}
              setting={setting}
              initialResponses={initialResponses}
              snapshot={snapshot}
              snapshotStale={discovery.stale}
              service={service}
              command={command}
              busy={busy}
              disabled={!connectionApplied || !applied}
              save={(value, formatCandidateId) =>
                command(
                  () => service.saveTokenModel(value, formatCandidateId),
                  "API形式とモデル情報を保存しました。",
                  undefined,
                  true,
                  { completion: "save-model-format" },
                )
              }
            />
            <ActionDialog
              title={`${profile.modelId}の登録を削除`}
              buttonLabel="モデルを削除"
              busy={busy}
            >
              <p>
                接続先　{connection.name}。過去の利用実績は保持します。
                観察仲間の未確定の利用が残るモデルは削除できません。
              </p>
              {profile.id ===
                snapshot.settings.defaultResidentModelProfileId && (
                <p>削除が完了すると、既定のモデルは「未設定」になります。</p>
              )}
              {assigned.length > 0 && (
                <p>
                  {assigned.map((agent) => agent.name).join("、")}{" "}
                  がこのモデルを使用しています。「住人」の「設定を見る」で、別のモデルか「既定のモデルを使う」を選び、保存してください。
                </p>
              )}
              {!idle && <p>会話を停止してから削除してください。</p>}
              {!applied && (
                <p>モデル情報の変更が反映されるまでお待ちください。</p>
              )}
              <button
                disabled={busy || !applied || !idle || assigned.length > 0}
                onClick={() =>
                  void command(
                    () => service.deleteProfile(profile.id, profile.revision),
                    "モデルの登録を削除しました。",
                  )
                }
              >
                このモデルの登録を削除する
              </button>
            </ActionDialog>
          </CommandTarget>
        );
      })}
    </CommandTarget>
  );
}
function reasoningEfforts(
  reasoning: PurposeReasoning,
  purpose?: (typeof reasoningPurposes)[number][0],
): Exclude<ReasoningMode, "default">[] {
  if (
    reasoning.confirmed?.source === "modelFormatCheck" &&
    purpose !== "summary"
  ) {
    return [];
  }
  return (
    reasoning.confirmed?.efforts ??
    (reasoning.support === "responsesNone" ? ["nonReasoning"] : [])
  );
}

const defaultReasoning: PurposeReasoning = {
  support: "unknown",
  decision: "default",
  utterance: "default",
  summary: "default",
};
function responsesDefaults(
  snapshot: Snapshot,
  connection: Connection,
  profile: Profile,
): PurposeReasoning | undefined {
  // Only current saved declarations on the same endpoint and exact model ID
  // are reusable. A model list or endpoint URL alone does not prove support.
  const sourceRevisions = new Map(
    snapshot.catalog.profiles
      .filter(
        (source) =>
          source.id !== profile.id &&
          source.connectionId === connection.id &&
          source.modelId === profile.modelId,
      )
      .map((source) => [source.id, source.revision]),
  );
  const matching = snapshot.settings.tokenModels.filter(
    (setting) =>
      setting.connectionRevision === connection.revision &&
      sourceRevisions.has(setting.profileId) &&
      sourceRevisions.get(setting.profileId) === setting.profileRevision,
  );
  if (
    !matching.length ||
    matching.some(({ adapter }) => adapter !== "OpenAIResponses")
  )
    return undefined;
  if (
    !matching.every(
      ({ reasoning }) =>
        reasoning &&
        reasoning.confirmed?.source !== "modelFormatCheck" &&
        reasoningEfforts(reasoning).includes("nonReasoning"),
    )
  )
    return defaultReasoning;
  const source = matching[0].reasoning?.confirmed?.source ?? "userConfirmed";
  return {
    ...defaultReasoning,
    summary: "nonReasoning",
    confirmed: { source, efforts: ["nonReasoning"] },
  };
}

const reasoningPurposes = [
  ["decision", "発話判断", "話すかどうかや次の行動を判断します。"],
  ["utterance", "会話・行動生成", "会話本文と行動の表現を生成します。"],
  ["summary", "記憶整理", "これまでの記憶と新しい経験を要約します。"],
] as const;

const explicitReasoning = [
  ["nonReasoning", "非推論"],
  ["minimal", "最小"],
  ["low", "低"],
  ["medium", "中"],
  ["high", "高"],
  ["xhigh", "非常に高い"],
  ["max", "最大"],
] as const;

function ModelContractDialog({
  disabled,
  ...editor
}: Omit<
  Parameters<typeof ModelTransportEditor>[0],
  "available" | "conflict" | "onReconfirm" | "open"
> & { disabled: boolean }) {
  const { profile, connection, setting, initialResponses, busy } = editor;
  const currentRevision = `${profile.revision}:${connection.revision}:${setting?.revision ?? initialResponses?.confirmed?.source ?? "new"}`;
  const [draft, setDraft] = useState<{
    opened: string;
    acknowledged: string;
  }>();
  const conflict =
    draft !== undefined && draft.acknowledged !== currentRevision;
  return (
    <ActionDialog
      closeOnSuccess="save-model-format"
      title="API形式とモデル情報を確認"
      guideTarget={`ModelContract:${profile.id}`}
      busy={busy}
      disabled={disabled}
      onOpened={() =>
        setDraft({ opened: currentRevision, acknowledged: currentRevision })
      }
      onClosed={() => setDraft(undefined)}
    >
      <ModelTransportEditor
        key={draft?.opened ?? currentRevision}
        {...editor}
        available={!disabled}
        conflict={conflict}
        open={draft !== undefined}
        onReconfirm={() =>
          setDraft(
            (value) => value && { ...value, acknowledged: currentRevision },
          )
        }
      />
    </ActionDialog>
  );
}

function ModelTransportEditor({
  profile,
  connection,
  setting,
  initialResponses,
  snapshot,
  snapshotStale,
  service,
  command,
  busy,
  open,
  available,
  conflict,
  onReconfirm,
  save,
}: {
  initialResponses?: PurposeReasoning;
  profile: Profile;
  connection: Connection;
  setting?: TokenModelSetting;
  snapshot: Snapshot;
  snapshotStale: boolean;
  service: ResourceApplicationService;
  command: ResourceCommand;
  busy: boolean;
  open: boolean;
  available: boolean;
  conflict: boolean;
  onReconfirm: () => void;
  save: (
    value: TokenModelSetting,
    formatCandidateId?: string,
  ) => Promise<boolean>;
}) {
  const sameBinding =
    setting?.profileRevision === profile.revision &&
    setting.connectionRevision === connection.revision;
  const [adapter, setAdapter] = useState(
    setting?.adapter ??
      (initialResponses ? "OpenAIResponses" : "OpenAIChatCompletions"),
  );
  const [evidence, setEvidence] = useState(
    sameBinding ? setting.evidenceSource : "",
  );
  const summaryEdited = useRef(false);
  const formatEdited = useRef(false);
  const [appliedCandidate, setAppliedCandidate] = useState<{
    id: string;
    binding: string;
  }>();
  const route = discoveryScope(snapshot, connection);
  const binding = JSON.stringify([
    profile.id,
    profile.revision,
    profile.modelId,
    connection.id,
    connection.revision,
    connection.url,
    setting?.revision,
    route.key,
    snapshot.settings.modeRevision,
  ]);
  const candidateStale =
    appliedCandidate !== undefined && appliedCandidate.binding !== binding;
  const unavailable =
    !available || conflict
      ? "最新の接続先とモデルを確認してください。"
      : !snapshot.realInferenceEnabled || !snapshot.settings.nativeMode
        ? "送信を有効にするとAPI形式を確認できます。"
        : snapshot.runIntent ||
            !["Stopped", "Paused"].includes(snapshot.lifecycle)
          ? "観察を停止または一時停止してから確認してください。"
          : !route.routeKey
            ? "接続先の「送信先を承認」を開いて現在の経路を確認してください。"
            : !route.credentialReady
              ? "接続先のAPIキーを登録してください。"
              : undefined;
  const [reasoning, setReasoning] = useState<PurposeReasoning>(() => {
    if (!setting) return initialResponses ?? defaultReasoning;
    const previous = setting.reasoning ?? defaultReasoning;
    return sameBinding
      ? previous
      : {
          ...defaultReasoning,
          decision: previous.decision,
          utterance: previous.utterance,
          summary: previous.summary,
        };
  });
  const responses = adapter === "OpenAIResponses";
  const confirmedEfforts = reasoningEfforts(reasoning);
  const supports = (
    key: (typeof reasoningPurposes)[number][0],
    mode: ReasoningMode,
  ) =>
    mode === "default" ||
    (responses && reasoningEfforts(reasoning, key).includes(mode));
  const invalidSelection = reasoningPurposes.some(
    ([key]) => !supports(key, reasoning[key]),
  );
  const sameTransport = sameBinding && setting?.adapter === adapter;
  function useCandidate(candidate: ModelFormatCandidate) {
    if (
      setting ||
      formatEdited.current ||
      summaryEdited.current ||
      candidateStale
    )
      return;
    setAdapter(candidate.adapter);
    setReasoning(
      candidate.summaryNonReasoning
        ? {
            ...defaultReasoning,
            summary: "nonReasoning",
            confirmed: {
              source: "modelFormatCheck",
              efforts: ["nonReasoning"],
            },
          }
        : defaultReasoning,
    );
    setAppliedCandidate({ id: candidate.id, binding });
  }

  return (
    <>
      <ModelFormatCheck
        service={service}
        command={command}
        target={{
          profileId: profile.id,
          profileRevision: profile.revision,
          connectionRevision: connection.revision,
        }}
        binding={binding}
        unavailable={unavailable}
        busy={busy || snapshot.busy}
        open={open}
        onCandidate={useCandidate}
      />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (
            busy ||
            !available ||
            conflict ||
            candidateStale ||
            invalidSelection
          )
            return;
          const form = new FormData(event.currentTarget);
          void save(
            {
              profileId: profile.id,
              profileRevision: profile.revision,
              connectionRevision: connection.revision,
              revision: setting?.revision ?? 0,
              modelName: field(form, "modelName"),
              adapter,
              inputMethod: sameTransport ? setting.inputMethod : "Unavailable",
              totalOutputConfirmed:
                sameTransport && setting.totalOutputConfirmed,
              evidenceSource: field(form, "evidence"),
              reasoning: responses
                ? reasoning
                : sameTransport
                  ? (setting.reasoning ?? defaultReasoning)
                  : defaultReasoning,
            },
            appliedCandidate?.id,
          );
        }}
      >
        {(conflict || candidateStale) && (
          <div>
            <p role="alert">
              編集中にモデル、接続先、または確認済みの設定が更新されました。保存前に現在の接続先とモデルを確認してください。
            </p>
            <p>
              {connection.name} / {connection.url} / {profile.modelId}
              （入力・出力上限 {profile.contextLimit} / {profile.maxOutput}）
            </p>
            <button
              type="button"
              disabled={busy || !available}
              onClick={() => {
                setReasoning((value) => ({
                  ...value,
                  support: "unknown",
                  confirmed: undefined,
                }));
                setAppliedCandidate(undefined);
                formatEdited.current = true;
                onReconfirm();
              }}
            >
              最新の設定を確認して入力を引き継ぐ
            </button>
          </div>
        )}
        {setting && !sameBinding && (
          <p>
            モデル情報または接続先が変わりました。API形式と推論強度への対応を確認し、用途の設定を選び直してください。
          </p>
        )}
        <label>
          API形式
          <select
            value={adapter}
            onChange={(event) => {
              formatEdited.current = true;
              setAppliedCandidate(undefined);
              setAdapter(event.currentTarget.value);
              setReasoning((current) => ({
                ...current,
                support: "unknown",
                confirmed: undefined,
                summary:
                  !setting && !summaryEdited.current
                    ? "default"
                    : current.summary,
              }));
              setEvidence("");
            }}
            disabled={busy}
          >
            <option value="OpenAIResponses">OpenAI互換 Responses</option>
            <option value="OpenAIChatCompletions">
              OpenAI互換 Chat Completions
            </option>
          </select>
        </label>
        <p>
          接続先が対応するAPI形式を選んでください。Responsesを選ぶと、登録したAPI
          URLの末尾に /responses を付けて送信します。
        </p>
        {appliedCandidate && !candidateStale && (
          <p>
            今回のAPI形式確認を初期値に反映しました。設定は保存すると適用されます。
          </p>
        )}
        {!appliedCandidate && !setting && (
          <p>
            {initialResponses && !formatEdited.current
              ? "同じ接続先・モデルの保存済み設定をもとに初期値を選びました。今回の送信形式は未確認です。"
              : "今回の送信形式は未確認です。手動で形式を選べます。"}
          </p>
        )}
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
          出典（任意）
          <input
            name="evidence"
            value={evidence}
            onChange={(event) => setEvidence(event.currentTarget.value)}
            maxLength={1000}
            disabled={busy}
          />
        </label>
        <fieldset className="purpose-reasoning">
          <legend>用途別の推論設定</legend>
          <p>「既定」では接続先の通常の推論設定を使います。</p>
          {!responses && <p>Chat Completions で使える設定は「既定」です。</p>}
          {responses && (
            <fieldset disabled={busy}>
              <legend>接続先の仕様で確認した推論強度</legend>
              <p>
                対応する値にチェックを入れてください。この操作による通信はありません。
                {reasoning.confirmed &&
                  (reasoning.confirmed.source === "approvedObservation"
                    ? "保存済みの根拠は承認済みの観測です。"
                    : reasoning.confirmed.source === "modelFormatCheck"
                      ? "API形式確認で得た非推論の根拠は記憶整理に適用します。"
                      : reasoning.confirmed.source === "officialSpecification"
                        ? "保存済みの根拠は公式仕様です。"
                        : "保存済みの根拠は利用者による確認です。")}
              </p>
              {explicitReasoning.map(([mode, label]) => (
                <label key={mode} className="checkbox-field">
                  <input
                    type="checkbox"
                    name={`confirm-reasoning-${mode}`}
                    checked={confirmedEfforts.includes(mode)}
                    onChange={(event) => {
                      formatEdited.current = true;
                      const checked = event.currentTarget.checked;
                      const useSummaryDefault =
                        !setting &&
                        !summaryEdited.current &&
                        mode === "nonReasoning";
                      setReasoning((current) => {
                        const efforts = new Set(reasoningEfforts(current));
                        if (checked) efforts.add(mode);
                        else efforts.delete(mode);
                        return {
                          ...current,
                          support: "unknown",
                          summary: useSummaryDefault
                            ? checked
                              ? "nonReasoning"
                              : "default"
                            : current.summary,
                          confirmed: efforts.size
                            ? { source: "userConfirmed", efforts: [...efforts] }
                            : undefined,
                        };
                      });
                    }}
                  />
                  {label}に対応
                </label>
              ))}
            </fieldset>
          )}
          {reasoningPurposes.map(([key, label, detail]) => (
            <label key={key}>
              {label}
              <select
                name={`reasoning-${key}`}
                aria-label={label}
                value={reasoning[key]}
                disabled={
                  busy ||
                  (!explicitReasoning.some(([mode]) => supports(key, mode)) &&
                    reasoning[key] === "default")
                }
                onChange={(event) => {
                  const value = event.currentTarget.value as ReasoningMode;
                  formatEdited.current = true;
                  if (key === "summary") summaryEdited.current = true;
                  setReasoning((current) => ({ ...current, [key]: value }));
                }}
              >
                <option value="default">既定</option>
                {explicitReasoning
                  .filter(
                    ([mode]) => supports(key, mode) || reasoning[key] === mode,
                  )
                  .map(([mode, name]) => (
                    <option
                      key={mode}
                      value={mode}
                      disabled={!supports(key, mode)}
                    >
                      {supports(key, mode) ? name : `${name}（対応未確認）`}
                    </option>
                  ))}
              </select>
              <small>{detail}</small>
            </label>
          ))}
          <p>
            選択した強度が使えない場合は、接続先の対応を確認するか、対象の用途を「既定」に戻してください。
          </p>
        </fieldset>
        <button
          disabled={
            busy || !available || conflict || candidateStale || invalidSelection
          }
        >
          API形式とモデル情報を保存
        </button>
      </form>
    </>
  );
}
function DefaultResidentModel({
  snapshot,
  snapshotStale,
  service,
  busy,
  command,
}: Props) {
  const { profiles, connections } = snapshot.catalog;
  const { defaultResidentModelProfileId, defaultResidentModelRevision } =
    snapshot.settings;
  const current = profiles.find(
    ({ id }) => id === defaultResidentModelProfileId,
  );
  const [draft, setDraft] = useState({
    profileId: defaultResidentModelProfileId ?? "",
    revision: defaultResidentModelRevision,
  });
  const selected = profiles.find(({ id }) => id === draft.profileId);
  const stopped =
    (snapshot.lifecycle === "Stopped" || snapshot.lifecycle === "Paused") &&
    !snapshot.runIntent;
  const stale = draft.revision !== defaultResidentModelRevision;
  const unavailable = draft.profileId !== "" && !selected;
  const currentLabel = snapshotStale
    ? "最新の状態を取得できません"
    : current
      ? residentModelLabel(current, profiles, connections)
      : defaultResidentModelProfileId
        ? "参照先なし"
        : "未設定";
  const selectedLabel = selected
    ? residentModelLabel(selected, profiles, connections)
    : unavailable
      ? "参照先なし"
      : "未設定";
  const changing = draft.profileId !== (defaultResidentModelProfileId ?? "");
  const canSave = !busy && stopped && !stale && !unavailable && changing;
  const residents = snapshot.managedResidents
    ? snapshot.managedResidents.map(({ definition }) => ({
        name: definition.name,
        modelProfileId: definition.modelProfileId ?? null,
      }))
    : (snapshot.editingCatalog.agents ?? []).map(
        ({ name, modelProfileId }) => ({
          name,
          modelProfileId: modelProfileId ?? null,
        }),
      );
  const inheriting = residents.filter(({ modelProfileId }) => !modelProfileId);
  const explicit = residents.filter(({ modelProfileId }) => modelProfileId);

  return (
    <>
      <h4>既定のモデル</h4>
      <p>現在の既定：{currentLabel}</p>
      <ActionDialog
        title="既定のモデルを変更"
        buttonLabel="既定のモデルを変更"
        busy={busy}
        onOpened={() =>
          setDraft({
            profileId: defaultResidentModelProfileId ?? "",
            revision: defaultResidentModelRevision,
          })
        }
      >
        <p>
          アプリ共通の既定モデルとして、「既定のモデルを使う」住人と新規住人に適用します。個別に選んだモデルは変更しません。
        </p>
        <p>現在の既定：{currentLabel}</p>
        <p>変更後の既定：{selectedLabel}</p>
        <p>
          既定のモデルを使う住人：{inheriting.length}名
          {inheriting.length > 0 &&
            `（${inheriting.map(({ name }) => name).join("、")}）`}
        </p>
        <p>個別指定の住人：{explicit.length}名（変更しません）</p>
        {changing && inheriting.length > 0 && (
          <p>
            変更すると、既定のモデルを使う住人の送信先・モデルが次の実行から切り替わります。準備済みの内容は古いものとして無効になり、新しい既定での再準備が必要です。進行中の実行は当時のモデルのままです。
          </p>
        )}
        {changing && (
          <p>
            新しい接続先・モデルでは、経路の承認や応答確認がまだの場合は準備待ちになります。住人の持続力・記憶特性の評価は引き継ぎます。送信先と費用は保存前に確認してください。
          </p>
        )}
        {!stopped && <p>会話を停止してから設定を保存してください。</p>}
        {stale && (
          <p role="alert">
            設定が更新されました。画面を開き直して選んでください。
          </p>
        )}
        {!stale && unavailable && (
          <p role="alert">
            選んだモデルは利用できなくなりました。別のモデルか「未設定」を選んでください。
          </p>
        )}
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (!canSave) return;
            void command(
              () =>
                service.saveDefaultResidentModel(
                  draft.profileId || null,
                  draft.revision,
                ),
              "既定のモデルを保存しました。",
            );
          }}
        >
          <label>
            既定のモデル
            <select
              value={draft.profileId}
              disabled={busy || stale}
              onChange={(event) =>
                setDraft({ ...draft, profileId: event.target.value })
              }
            >
              <option value="">未設定</option>
              {unavailable && (
                <option value={draft.profileId} disabled>
                  利用できなくなったモデル
                </option>
              )}
              {profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {residentModelLabel(profile, profiles, connections)}
                </option>
              ))}
            </select>
          </label>
          <p>選択中：{selectedLabel}</p>
          <button disabled={!canSave}>既定モデルを保存</button>
        </form>
      </ActionDialog>
    </>
  );
}

export function ResourceConnections(props: Props) {
  const { snapshot, service, busy, command } = props;
  return (
    <section aria-label="接続とモデル">
      <h3 tabIndex={-1}>接続とモデル</h3>
      <p>
        外部送信にはAPI利用料金がかかる場合があります。外部送信には接続経路の承認が必要です。
      </p>
      <p>
        APIの料金と請求明細は接続先で確認してください。通知や利用を止める上限の有無、適用範囲、反映までの時間は接続先によって異なります。通知だけの設定では利用は停止しません。自己管理の接続先はサーバーの設定や運用者の案内を確認してください。
      </p>

      <DefaultResidentModel {...props} />
      <ActionDialog title="接続先を追加" guideTarget="connection" busy={busy}>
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
          key={connection.id}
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
          guideTarget="EnableSending"
          busy={busy}
          disabled={!snapshot.realInferenceEnabled}
        >
          <p>送る資料は、選んだ住人のSOUL、世界と場の背景、会話や記憶です。</p>
          <p>
            設定した接続先へ送信します。接続先で料金が発生する場合があります。
            世界の上限と各モデルの安全条件を確認してください。
          </p>
          <p>有効化のあと、会話の開始や評価は個別に操作します。</p>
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
