import { distinctName } from "./WorldSetFiles.js";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { SyntheticEvent } from "react";
import type {
  Connection,
  DiscoveredModel,
  GardenDeletionGuard,
  GardenTarget,
  ObservationDestination,
  ResourceApplicationService,
  SceneDraft,
  Snapshot,
  ObservationWorld,
  ObservationPlace,
  ObservationWindowMode,
} from "./resourceApplication.js";
import { GuidedDialogContext } from "./ActionDialog.js";
import {
  commandOrigin,
  CommandFeedbackContext,
  currentCommandOrigin,
  SnapshotRefreshFeedback,
  SuccessToast,
} from "./CommandFeedback.js";
import type {
  CommandOrigin,
  CommandResult,
  SuccessNotice,
} from "./CommandFeedback.js";
import { ResourceBudgetAlerts } from "./ResourceBudgetAlerts.js";
import { ObservationCompanion } from "./ObservationCompanion.js";
import { ObservationWorldTree } from "./ObservationWorldTree.js";
import { observationStopReason, ResourceObserver } from "./ResourceObserver.js";
import { CompactObservation } from "./CompactObservation.js";
import type { ObservationReadingSession } from "./useObservationReading.js";
import { useWorldTreeExpansion } from "./useWorldTreeExpansion.js";
import { ResourceManagement } from "./ResourceManagement.js";
import type {
  ResourceCommand,
  ManagementPage,
  SettingsSection,
} from "./ResourceManagement.js";
import {
  CompanionResponseCheck,
  evaluationUsageGuide,
  ModelResponseCheck,
} from "./ResourceRecovery.js";
import {
  observationTargetNotice,
  PlaceEvaluation,
  ResourcePreparation,
} from "./ResourcePreparation.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import type { PreparationAction } from "./ResourcePreparation.js";
import {
  PreparationLoading,
  readingPreparation,
  usePreparationLoading,
} from "./PreparationLoading.js";
import { ResourceCommandGate } from "./resourceCommandGate.js";
import {
  discoveryScope,
  discoveryState,
  ModelDiscoveryContext,
  relevantDiscovery,
} from "./resourceModelDiscovery.js";
import type {
  DiscoveryResult,
  DiscoveryResults,
} from "./resourceModelDiscovery.js";

export function resourceErrorMessage(error: unknown): string {
  const messages: Record<string, string> = {
    Conflict:
      "別の処理や設定の変更がありました。開いている確認画面を閉じ、現在の状態を確認してから、必要な操作を開き直してください。",
    InvalidInput: "入力内容を確認してください。",
    BudgetInsufficient:
      "利用の上限で処理を停止しました。接続先の利用制限と利用量を確認してください。",
    AccountingReviewRequired:
      "利用実績や期間の確認が必要です。「設定」の「復旧」で、「期間と時計を確認」や「確認が必要な利用」の「保存済み実績で精算」に進んでください。未確定の実績は「利用量」から開き、接続先の明細で確認した値を入力してください。",
    ConnectionResponseCheckRequired:
      "接続が保留されているため、記憶整理を進められません。この画面を閉じ、「設定」の「復旧」で対象モデルの「モデルの応答を確認」を実行してください。成功したら、記憶整理の復旧を開き直してください。",
    StaleBudgetSnapshot:
      "確認を開いてから設定や利用状況が変わりました。画面を閉じ、今回の内容と上限を確認し直してください。",
    GateClosed: "会話を止めて、接続・モデルと住人の準備を確認してください。",
    CredentialUnavailable:
      "OSの資格情報ストアのロックとアクセス許可、および接続先のAPIキー登録を確認してください。",
    ConnectionTimedOut:
      "モデルからの応答を待つ間に通信がタイムアウトしました。",
    TurnCommunicationFailed: "接続先との通信を正常に完了できませんでした。",
    TurnResponseIncomplete:
      "接続先の応答が途中で終了したため、ターンを確定できませんでした。",
    TurnResponseInvalid:
      "接続先の応答が必要な形式を満たさず、ターンを確定できませんでした。",
    TurnRetriesExhausted:
      "生成が再試行の上限に達したため、ターンを確定できませんでした。",
    TurnRetryEndUnconfirmed:
      "前の要求の終了を確認できなかったため、観察を停止しました。",
    TurnInterrupted: "ターンの処理が中断されました。",
    ModelVerificationRequired:
      "接続とモデルの設定で、入力計数と総出力上限を確認してください。",
    ModelFixedSnapshotRequired:
      "モデルIDを日付入りの固定版に変更し、上限を確認してください。",
    ModelCapabilitiesChanged:
      "モデルの能力や上限が変わりました。接続とモデルの設定で再確認してください。",
    ModelSourceRequired:
      "入力計数と総出力上限の根拠を、接続とモデルの設定で確認してください。",
    CompanionModelInUse:
      "このモデルに観察仲間の利用保留があります。「利用量」の「観察仲間の利用量」で確認してから削除してください。",
    ModelInUse:
      "このモデルを選んでいる住人がいます。「住人」の「設定を見る」で会話に使うモデルを変更し、保存してから削除してください。",
    SendingDisabled:
      "外部送信が無効です。「接続とモデル」で「外部送信を有効にする」を確認してください。",
    RouteApprovalRequired:
      "現在の送信経路が承認されていません。「接続とモデル」で対象の接続先を開き、「送信先を承認」から承認してください。",
    WorldDeletionPending:
      "処理中のターン、設定変更、記憶整理、またはお手入れが残っています。停止状態と「設定」の「復旧」を確認してください。",
    WorldDeletionMetadataUnknown:
      "モデル一覧取得または入力計数の送信結果が未確定です。「利用量」で記録を確認してください。この状態から削除に進む操作はありません。",
    WorldBudgetUnconfigured:
      "外部送信の準備が未完了です。接続とモデル、送信先の承認を確認してください。",
    ModelApiFormatInvalid:
      "この接続先では OpenAI 公式の入力計数を使えません。「API形式とモデル情報を確認」で、接続先に対応する形式を選んで再保存してください。",
    ModelReasoningUnavailable:
      "選んだAPI形式またはモデルでは、指定した推論強度への対応を確認できません。「API形式とモデル情報を確認」で対応状況を見直すか、対象の用途を「既定」に戻してください。",
    ModelContractMissing: "モデルのトークン上限と安全条件を確認してください。",
    ModelContractChanged:
      "「接続とモデルの設定」で対象モデルの「API形式とモデル情報を確認」を開き、現在の設定を保存してください。",
    RequestBodyTooLarge:
      "設定や文脈を含む送信データ全体が通信上限（1 MiB）を超えたため、このリクエストは送信していません。原文は保存されています。設定や文脈の量を見直してください。",
    ModelContextExceeded:
      "入力と最大出力の合計がモデルのコンテキスト上限を超えるため、このリクエストは送信していません。「接続とモデル」で出力上限を見直すか、容量の大きいモデルを選んでください。",
    ProviderContextExceeded:
      "接続先がモデルのコンテキスト上限超過を返しました。登録した原文は保持しています。「接続とモデル」で実際の容量と出力上限を確認してください。未確定の利用は接続先の明細と照合してください。",
    ProbeContextLimitRequired:
      "モデルの応答確認には、対象モデルに設定したコンテキスト容量以上のトークン上限が必要です。",
    AlreadySent:
      "この実行は送信済みです。「設定」の「復旧」で実行の状態を確認してください。利用が未確定の場合は、接続先の明細で実績を確認してください。",
    MemoryProviderFailed:
      "接続先との通信が完了せず、要約を確定できませんでした。確定済みの記憶は保持しています。この画面を閉じ、「設定」の「復旧」で対象モデルの「モデルの応答を確認」に進んでください。利用実績が未確定なら、接続先の明細を確認してください。",
    MemoryResultMissing:
      "今回の要約を確定できませんでした。確定済みの記憶は保持しています。この画面を閉じ、対象の住人の復旧を開き直してください。利用実績が未確定なら、接続先の明細を確認してください。",
    MemoryBudgetWaiting:
      "記憶整理に必要な予算を確保できませんでした。確定済みの記憶は保持しています。「利用量」で世界の残量と上限を確認し、予算が確保できてから復旧を開き直してください。",
    MemoryNoProgress:
      "今回の整理で記憶をまとめきれませんでした。確定済みの記憶は保持しています。この画面を閉じ、「現在の設定で整理方針を確認」から方針を確認し直してください。",
    MemorySummaryValidationFailed:
      "モデルの結果が記憶整理の形式を満たさず、要約を確定できませんでした。確定済みの記憶は保持しています。対象の住人が使うモデルを確認してください。非推論を選んでいる場合は接続先の対応を確認するか「既定」に戻し、「現在の設定で整理方針を確認」を開いてください。",
    MemoryBackgroundExceedsContext:
      "設定や掲載待ちの情報など、記憶整理で減らせない判断入力と出力枠が、モデルのコンテキスト上限を超えています。確定済みの記憶は保持しています。会話を止め、「接続とモデル」で文脈容量や出力上限を確認してください。",
    MemoryContextStillTooLarge:
      "発話判断の入力がモデルのコンテキスト上限に収まりません。会話を停止し、設定のモデル情報でコンテキスト上限と最大出力を確認してください。",
    MemoryLongCapacityExceeded:
      "要約が住人の長期記憶容量に収まりませんでした。確定済みの記憶は保持しています。会話を止め、「設定」の「復旧」から対象の住人の整理方針を確認してください。",
    MemoryLegacyCapacityJob:
      "以前の方式で中断した記憶整理です。確定済みの記憶と利用実績は保持しています。「現在の設定で整理方針を確認」から新しい方式で計画してください。",
    MemoryLimitReached:
      "承認した処理上限までに記憶整理が終わりませんでした。確定済みの記憶は保持しています。この画面を閉じ、「記憶整理を上限内で続ける」で残りの処理を確認してください。",
    MemoryConfigurationBlocked:
      "現在のモデル設定では記憶整理を進められませんでした。確定済みの記憶は保持しています。「接続とモデル」で対象モデルのコンテキスト容量と出力上限を確認し、「現在の設定で整理方針を確認」を開いてください。",
    MemoryInterrupted:
      "記憶整理が途中で停止しました。確定済みの記憶は保持しています。会話を停止した状態で、対象の住人の復旧を開き直してください。",
    MemoryInputCountUnavailable:
      "記憶整理に必要な入力計数を確認できませんでした。確定済みの記憶は保持しています。「API形式とモデル情報を確認」で接続先の入力計数方式を確認し、「現在の設定で整理方針を確認」を開いてください。",
  };
  return typeof error === "string" && Object.hasOwn(messages, error)
    ? messages[error]
    : "状態を確認できませんでした。自動再送はしていません。確認画面を閉じ、「設定」の「復旧」に案内が出ているか確認してください。";
}

function preparationScope(snapshot: Snapshot | null) {
  return JSON.stringify([
    snapshot?.catalog.world?.id,
    snapshot?.catalog.place?.id,
    snapshot?.editingCatalog.world?.id,
    snapshot?.editingCatalog.place?.id,
  ]);
}

/** One public native source. Polling reads state; commands never retry work. */
export function ResourceApp({
  service,
}: {
  service: ResourceApplicationService;
}) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const latestSnapshot = useRef<Snapshot>(null);
  const [discoveryResults, setDiscoveryResults] = useState<DiscoveryResults>(
    () => new Map(),
  );
  const [page, setPage] = useState<
    "observe" | ManagementPage | "recovery" | "preparation" | "companion"
  >();
  const [guide, setGuide] = useState<{
    target?: string;
    returnPage?: "observe" | "preparation";
  }>();
  const guideTarget = guide?.target;
  const [missingEditedConnection, setMissingEditedConnection] = useState(false);
  const [preparationRead, setPreparationRead] = useState<
    "loading" | "ready" | "failed"
  >("ready");
  const [settingsSection, setSettingsSection] = useState<SettingsSection>();
  const [fileTransferDestination, setFileTransferDestination] =
    useState<FileTransferDestination>();
  const [companionMounted, setCompanionMounted] = useState(false);
  const [gardenTarget, setGardenTarget] = useState<GardenTarget>();
  const gardenDeletion = useRef<{
    target: GardenTarget;
    acknowledged: boolean;
  }>(undefined);
  const [residentEntryRevision, setResidentEntryRevision] = useState(0);
  const [gardenResidentTarget, setGardenResidentTarget] =
    useState<GardenTarget>();
  const [gardenUsageWorldId, setGardenUsageWorldId] = useState<string>();
  const [companionUsageWorldId, setCompanionUsageWorldId] = useState<string>();
  const [companionRevision, setCompanionRevision] = useState(0);
  const guidance = useRef<typeof guide>(undefined);
  const navigation = useRef(0);
  const [navigationRevision, setNavigationRevision] = useState(0);
  const {
    current: preparationWait,
    visible: preparationLoading,
    begin: beginPreparationWait,
    changeReason: changePreparationWait,
    finish: finishPreparationWait,
  } = usePreparationLoading();
  const entryWait = useRef<symbol>(undefined);
  const [preparationEntry, setPreparationEntry] = useState<symbol>();
  const main = useRef<HTMLElement>(null);
  const loadingFrom = useRef<typeof page>(undefined);
  useLayoutEffect(() => {
    if (preparationLoading) {
      loadingFrom.current ??= page;
      return;
    }
    const from = loadingFrom.current;
    loadingFrom.current = undefined;
    if (from && page === "preparation")
      main.current
        ?.querySelector<HTMLHeadingElement>("h2[tabindex='-1']")
        ?.focus();
    else if (
      from &&
      from !== page &&
      !main.current?.contains(document.activeElement)
    )
      main.current?.focus();
  }, [page, preparationLoading]);
  const cancelPreparationWait = useCallback(() => {
    entryWait.current = undefined;
    setPreparationEntry(undefined);
    finishPreparationWait();
  }, [finishPreparationWait]);
  const commitNavigation = useCallback(
    (
      destination: NonNullable<typeof page>,
      target?: string,
      section?: SettingsSection | FileTransferDestination,
      returnPage?: NonNullable<typeof guide>["returnPage"],
    ) => {
      navigation.current++;
      setNavigationRevision(navigation.current);
      if (destination !== "preparation") setMissingEditedConnection(false);
      cancelPreparationWait();
      const nextGuide =
        target || returnPage ? { target, returnPage } : undefined;
      guidance.current = nextGuide;
      setGuide(nextGuide);
      setFileTransferDestination(
        typeof section === "object" ? section : undefined,
      );
      setSettingsSection(
        destination === "recovery"
          ? "usage-recovery"
          : typeof section === "object"
            ? "settings-file-transfer"
            : section,
      );
      if (destination === "companion") setCompanionMounted(true);
      if (destination === "residents")
        setResidentEntryRevision((value) => value + 1);
      setCompanionUsageWorldId(undefined);
      setGardenResidentTarget(undefined);
      setGardenUsageWorldId(undefined);
      setPage(destination);
    },
    [cancelPreparationWait],
  );
  const navigate = useCallback(
    (...destination: Parameters<typeof commitNavigation>) => {
      if (destination[0] !== "preparation") {
        commitNavigation(...destination);
        return;
      }
      const currentWait = preparationWait.current?.id;
      if (currentWait && entryWait.current === currentWait) return;
      setMissingEditedConnection(false);
      if (awaitingRefresh.current) {
        // A previously accepted write still needs the explicit retry control.
        setPreparationRead("loading");
        commitNavigation("preparation");
        return;
      }
      const wait = currentWait ?? beginPreparationWait(readingPreparation);
      entryWait.current = wait;
      setPreparationEntry(wait);
    },
    [beginPreparationWait, commitNavigation, preparationWait],
  );
  const continuePreparation = useCallback(
    (destination: () => void, originScope: string) => {
      if (preparationWait.current) return;
      const pending = fetching.current;
      if (!pending) {
        destination();
        return;
      }
      const wait = beginPreparationWait(readingPreparation);
      void pending
        .then(
          () => {
            if (
              preparationWait.current?.id === wait &&
              originScope === preparationScope(latestSnapshot.current)
            )
              destination();
          },
          () => {},
        )
        .finally(() => finishPreparationWait(wait));
    },
    [beginPreparationWait, finishPreparationWait, preparationWait],
  );
  const returnToPreparation = useCallback(
    () => navigate("preparation"),
    [navigate],
  );
  const returnFromGuide = useCallback(() => {
    if (guidance.current !== guide) return;
    if (guide?.returnPage === "preparation") returnToPreparation();
    if (guide?.returnPage === "observe") navigate("observe");
  }, [guide, navigate, returnToPreparation]);
  function prepareAction(
    action: PreparationAction,
    returnPage: "observe" | "preparation" = "preparation",
  ) {
    const open = () => openPreparationAction(action, returnPage);
    if (returnPage === "preparation")
      continuePreparation(open, preparationScope(latestSnapshot.current));
    else open();
  }
  function openPreparationAction(
    action: PreparationAction,
    returnPage: "observe" | "preparation",
  ) {
    if (action.fileTransfer) {
      navigate(
        "settings",
        undefined,
        { operation: action.fileTransfer },
        returnPage,
      );
      return;
    }
    const catalog = latestSnapshot.current?.editingCatalog;
    if (
      action.page === "garden" &&
      catalog?.world &&
      (action.target === "world" || action.target === "place")
    ) {
      setGardenTarget({
        worldId: catalog.world.id,
        placeId: action.target === "place" ? catalog.place?.id : undefined,
      });
    }
    navigate(
      action.page,
      action.target,
      action.page === "settings" ? "settings-connections" : undefined,
      action.page !== "observe" ? returnPage : undefined,
    );
  }
  const [busy, setBusy] = useState(false);
  const [pollError, setPollError] = useState("");
  const [switchingWindow, setSwitchingWindow] = useState(false);
  const [windowModeError, setWindowModeError] = useState("");
  const windowModeFlight = useRef(false);
  const windowModeButton = useRef<HTMLButtonElement>(null);
  const compact = snapshot?.observationWindowMode === "Compact";
  const previousCompact = useRef(compact);
  useLayoutEffect(() => {
    if (switchingWindow || previousCompact.current === compact) return;
    previousCompact.current = compact;
    windowModeButton.current?.focus();
  }, [compact, switchingWindow]);
  const [feedback, setFeedback] = useState<{
    version: number;
    result?: CommandResult;
  }>({ version: 0 });
  const [toast, setToast] = useState<SuccessNotice>();
  const [snapshotWarning, setSnapshotWarning] = useState("");
  const awaitingRefresh = useRef<(() => void) | null>(null);
  const [snapshotPending, setSnapshotPending] = useState(false);
  const gardenWorldAdd = useRef<HTMLButtonElement>(null);
  const snapshotReceivedAt = useRef(0);
  const scopeKey = JSON.stringify([
    snapshot?.catalog.world?.id,
    snapshot?.catalog.place?.id,
  ]);
  const screenKey = JSON.stringify([
    page,
    settingsSection,
    guideTarget,
    scopeKey,
    compact,
    gardenTarget?.worldId,
    gardenTarget?.placeId,
    gardenResidentTarget?.worldId,
    gardenResidentTarget?.placeId,
    gardenUsageWorldId,
    companionUsageWorldId,
    navigationRevision,
  ]);
  const screen = useMemo(() => Symbol(), [screenKey]);
  const currentScreen = useRef(screen);
  useLayoutEffect(() => {
    currentScreen.current = screen;
  }, [screen]);
  const eventOrigin = useRef<CommandOrigin>(undefined);
  function captureCommandOrigin(event: SyntheticEvent) {
    if (!(event.target instanceof Element)) return;
    const origin = commandOrigin(event.target, screen);
    eventOrigin.current = origin;
    // React dispatches capture and bubble from separate native listeners.
    setTimeout(() => {
      if (eventOrigin.current === origin) eventOrigin.current = undefined;
    });
  }
  const captureOrigin = useCallback(
    () => eventOrigin.current ?? commandOrigin(null, currentScreen.current),
    [],
  );
  const observationReading = useRef<ObservationReadingSession>({
    reading: null,
    anchor: null,
    pending: null,
  });
  const unconfirmedScenes = useRef(new Map<string, string>());
  const observationScope = useRef("");
  const observationScopeRevision = useRef(0);
  const loadObservationHistory = useCallback(
    (worldId: string, placeId: string, beforeSequence: string) =>
      service.observationHistory(worldId, placeId, beforeSequence),
    [service],
  );
  const alive = useRef(false);
  const gate = useRef(new ResourceCommandGate());
  const stopFlight = useRef(false);
  const discoveryInterruption = useRef(0);
  const capturePreviewScope = useCallback((source: Element) => {
    const origin = commandOrigin(source, currentScreen.current);
    const generation = discoveryInterruption.current;
    const context = latestSnapshot.current?.operationContext;
    return () => {
      const latest = latestSnapshot.current?.operationContext;
      return (
        alive.current &&
        generation === discoveryInterruption.current &&
        context?.sessionId === latest?.sessionId &&
        context?.epoch === latest?.epoch &&
        currentCommandOrigin(origin, currentScreen.current)
      );
    };
  }, []);
  const [interrupting, setInterrupting] = useState(false);
  const fetching = useRef<Promise<void> | null>(null);
  const snapshotEpoch = useRef(0);
  const lastObservationOpenRequest = useRef("0");
  const refresh = useCallback((): Promise<void> => {
    if (fetching.current) return fetching.current;
    const epoch = snapshotEpoch.current;
    const task = (async () => {
      const value = await service.snapshot();
      if (alive.current && snapshotEpoch.current === epoch) {
        const deletion = gardenDeletion.current;
        const listedWorlds = value.observationWorlds;
        const deleted = deletion?.target;
        const parent =
          deleted && listedWorlds?.find(({ id }) => id === deleted.worldId);
        const targetPresent =
          parent &&
          (!deleted?.placeId ||
            parent.places.some(({ id }) => id === deleted.placeId));
        if (
          deletion &&
          (!listedWorlds || (deletion.acknowledged && targetPresent))
        ) {
          throw new Error("箱庭の最新一覧を読み込めませんでした。");
        }
        const scope = JSON.stringify([
          value.catalog.world?.id,
          value.catalog.place?.id,
        ]);
        if (observationScope.current !== scope) {
          observationScope.current = scope;
          observationScopeRevision.current++;
          observationReading.current = {
            reading: null,
            anchor: null,
            pending: null,
          };
        }
        const request = value.observationOpenRequest;
        if (request && request !== lastObservationOpenRequest.current) {
          lastObservationOpenRequest.current = request;
          const target = value.observationOpenTarget;
          const current =
            target?.worldId === value.catalog.world?.id &&
            target?.placeId === value.catalog.place?.id &&
            target?.runGeneration === value.observationGeneration;
          navigate(!target || current ? "observe" : "garden");
        } else {
          setPage(
            (current) =>
              current ?? (value.catalog.world ? "observe" : "garden"),
          );
        }
        snapshotReceivedAt.current = performance.now();
        latestSnapshot.current = value;
        if (deleted && listedWorlds) {
          gardenDeletion.current = undefined;
          if (!targetPresent) {
            const fallback = (
              parent ??
              listedWorlds.find(({ id }) => id === value.catalog.world?.id) ??
              listedWorlds[0]
            )?.id;
            setGardenTarget((current) =>
              current?.worldId === deleted.worldId &&
              (!deleted.placeId || current.placeId === deleted.placeId)
                ? fallback
                  ? { worldId: fallback }
                  : undefined
                : current,
            );
            setGardenResidentTarget((current) =>
              current?.worldId === deleted.worldId &&
              (!deleted.placeId || current.placeId === deleted.placeId)
                ? undefined
                : current,
            );
          }
        }
        setDiscoveryResults((previous) => {
          const current = new Map<string, DiscoveryResult>();
          for (const connection of value.editingCatalog.connections) {
            const result = relevantDiscovery(
              discoveryScope(value, connection),
              previous.get(connection.id),
            );
            if (result) current.set(connection.id, result);
          }
          return current.size === previous.size ? previous : current;
        });
        setSnapshot(value);
      }
    })().finally(() => {
      if (fetching.current === task) fetching.current = null;
    });
    fetching.current = task;
    return task;
  }, [service, navigate]);
  useEffect(() => {
    if (
      (!preparationEntry &&
        (page !== "preparation" || preparationRead !== "loading")) ||
      busy ||
      interrupting ||
      snapshotPending
    )
      return;
    let cancelled = false;
    const current = () =>
      !cancelled &&
      alive.current &&
      navigation.current === navigationRevision &&
      (!preparationEntry || preparationWait.current?.id === preparationEntry);
    async function read() {
      // A read started before entry may have captured older saved state.
      await fetching.current?.catch(() => {});
      if (!current()) return;
      let status: "ready" | "failed" = "ready";
      try {
        await refresh();
      } catch {
        status = "failed";
      }
      if (!current()) return;
      if (status === "ready") setPollError("");
      setPreparationRead(status);
      if (preparationEntry) commitNavigation("preparation");
    }
    void read();
    return () => {
      cancelled = true;
    };
  }, [
    page,
    preparationEntry,
    preparationRead,
    navigationRevision,
    busy,
    interrupting,
    snapshotPending,
    refresh,
    commitNavigation,
    preparationWait,
  ]);
  async function switchObservationWindow(mode: ObservationWindowMode) {
    if (!service.setObservationWindowMode || windowModeFlight.current) return;
    windowModeFlight.current = true;
    setSwitchingWindow(true);
    setWindowModeError("");
    try {
      await service.setObservationWindowMode(mode);
      // Wait for any snapshot requested before the resize to finish.
      await fetching.current?.catch(() => {});
      await refresh();
      if (alive.current) setPollError("");
    } catch {
      if (alive.current)
        setWindowModeError(
          "ウィンドウの切替を確認できませんでした。もう一度お試しください。",
        );
    } finally {
      windowModeFlight.current = false;
      if (alive.current) setSwitchingWindow(false);
    }
  }
  useEffect(
    () =>
      service.onObservationOpened?.(() => {
        // A read already in progress may have captured the previous request.
        const pending = fetching.current ?? Promise.resolve();
        void pending
          .catch(() => {})
          .then(() => refresh())
          .catch(() => {});
      }),
    [service, refresh],
  );
  useEffect(() => {
    alive.current = true;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = async () => {
      if (
        !gate.current.busy &&
        !stopFlight.current &&
        !awaitingRefresh.current &&
        document.visibilityState !== "hidden"
      ) {
        try {
          await refresh();
          if (!disposed) setPollError("");
        } catch (error) {
          if (!disposed) {
            setPollError(resourceErrorMessage(error));
          }
        }
      }
    };
    const loop = async () => {
      await read();
      if (!disposed) timer = setTimeout(() => void loop(), 2000);
    };
    const visibility = () => {
      if (document.visibilityState !== "hidden") void read();
    };
    document.addEventListener("visibilitychange", visibility);
    void loop();
    return () => {
      disposed = true;
      alive.current = false;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [refresh]);
  const dismissToast = useCallback((issued: SuccessNotice) => {
    setToast((current) => (current === issued ? undefined : current));
  }, []);
  const beginSuccess = useCallback(
    (source?: CommandOrigin) => {
      const origin = source ?? captureOrigin();
      const returnFocus =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : undefined;
      return (message: string) => {
        if (
          message &&
          alive.current &&
          currentCommandOrigin(origin, currentScreen.current, false)
        )
          setToast({ message, expiresAt: Date.now() + 4000, returnFocus });
      };
    },
    [captureOrigin],
  );
  const publish = useCallback((result?: CommandResult) => {
    if (!alive.current) return;
    setFeedback((previous) => ({ version: previous.version + 1, result }));
  }, []);
  useEffect(() => {
    if (
      !busy &&
      snapshot &&
      guideTarget?.startsWith("EditConnection:") &&
      guide?.returnPage === "preparation" &&
      guidance.current === guide &&
      !snapshot.editingCatalog.connections.some(
        ({ id }) => `EditConnection:${id}` === guideTarget,
      )
    ) {
      navigate("preparation");
      setMissingEditedConnection(true);
    }
  }, [busy, guide, guideTarget, navigate, snapshot]);
  const retrySnapshot = useCallback(async () => {
    const complete = awaitingRefresh.current;
    if (!complete || gate.current.busy || stopFlight.current) return;
    if (entryWait.current) cancelPreparationWait();
    const wait =
      guidance.current?.returnPage === "preparation"
        ? beginPreparationWait(
            readingPreparation,
            document.querySelector<HTMLDialogElement>(
              "dialog.action-dialog[open]",
            ) ?? undefined,
          )
        : undefined;
    setBusy(true);
    try {
      const outcome = await gate.current.run(
        () => fetching.current ?? Promise.resolve(),
        () => Promise.resolve(),
        refresh,
      );
      if (outcome === "completed" && alive.current) {
        awaitingRefresh.current = null;
        setSnapshotPending(false);
        setSnapshotWarning("");
        complete();
      }
    } catch {
      setSnapshotWarning(
        "状態を確認できませんでした。操作は再実行せず、状態の読み込みをやり直してください。",
      );
    } finally {
      if (wait && entryWait.current !== wait) finishPreparationWait(wait);
      if (alive.current) setBusy(false);
    }
  }, [
    beginPreparationWait,
    cancelPreparationWait,
    finishPreparationWait,
    refresh,
  ]);
  const command: ResourceCommand = useCallback(
    async (work, notice, failureContext, completesGuide = true, options) => {
      if (gate.current.busy || stopFlight.current || awaitingRefresh.current)
        return false;
      if (entryWait.current) cancelPreparationWait();
      const target = guidance.current;
      const navigationAtStart = navigation.current;
      const stoppedAtStart = discoveryInterruption.current;
      const origin = options?.source
        ? commandOrigin(options.source, currentScreen.current)
        : captureOrigin();
      const wait =
        completesGuide &&
        target?.returnPage === "preparation" &&
        target.target &&
        target.target !== evaluationUsageGuide
          ? beginPreparationWait(
              "準備に戻るため、操作の結果を待っています…",
              origin.dialog?.matches(".action-dialog")
                ? origin.dialog
                : undefined,
            )
          : undefined;
      const noticeInDialog = options?.noticeInDialog && origin.dialog !== null;
      const notifySuccess = beginSuccess(origin);
      let refreshing = false;
      const complete = (interrupted = false) => {
        if (
          !alive.current ||
          interrupted ||
          stoppedAtStart !== discoveryInterruption.current ||
          (target?.returnPage && navigationAtStart !== navigation.current)
        )
          return;
        const message = typeof notice === "function" ? notice() : notice;
        const current = currentCommandOrigin(
          origin,
          currentScreen.current,
          false,
        );
        publish(
          current
            ? {
                origin,
                success: message ? true : undefined,
                status: noticeInDialog && message ? message : undefined,
                completion: options?.completion,
              }
            : undefined,
        );
        if (!noticeInDialog) notifySuccess(message);
        if (
          target?.returnPage &&
          target.target &&
          target.target !== evaluationUsageGuide &&
          target === guidance.current &&
          navigationAtStart === navigation.current &&
          completesGuide
        )
          navigate(target.returnPage);
      };
      setFeedback((previous) => ({ ...previous, result: undefined }));
      setBusy(true);
      try {
        // Wait out older reads. After a successful command, only the read can be retried.
        const outcome = await gate.current.run(
          () => fetching.current ?? Promise.resolve(),
          work,
          () => {
            refreshing = true;
            if (wait) changePreparationWait(wait, readingPreparation);
            return refresh();
          },
        );
        if (outcome === "busy") return false;
        complete(outcome === "interrupted");
        return outcome === "completed";
      } catch (error) {
        if (refreshing && alive.current) {
          awaitingRefresh.current = complete;
          setSnapshotPending(true);
          setSnapshotWarning(
            "操作は受け付けました。最新の状態を読み込めませんでした。状態を更新して続けてください。",
          );
        } else {
          const message =
            typeof failureContext === "function"
              ? failureContext(error)
              : failureContext
                ? `${failureContext} ${resourceErrorMessage(error)}`
                : resourceErrorMessage(error);
          // The same open confirmation can explain why a version change rejected its input.
          const revisionConflict =
            error === "Conflict" && origin.dialog !== null;
          if (
            stoppedAtStart === discoveryInterruption.current &&
            currentCommandOrigin(
              origin,
              currentScreen.current,
              !revisionConflict,
            )
          ) {
            if (awaitingRefresh.current) setSnapshotWarning(message);
            publish(
              message && !awaitingRefresh.current
                ? {
                    origin,
                    error: message,
                    revisionConflict: revisionConflict ? true : undefined,
                  }
                : undefined,
            );
          }
        }
        return false;
      } finally {
        if (wait && entryWait.current !== wait) finishPreparationWait(wait);
        if (alive.current) setBusy(false);
      }
    },
    [
      beginPreparationWait,
      beginSuccess,
      cancelPreparationWait,
      captureOrigin,
      changePreparationWait,
      finishPreparationWait,
      navigate,
      publish,
      refresh,
    ],
  );
  function introduceScene(draft: SceneDraft) {
    return command(async () => {
      const key = JSON.stringify([draft.worldId, draft.placeId, draft.text]);
      const attempts = unconfirmedScenes.current;
      const commandId = attempts.get(key) ?? crypto.randomUUID();
      // A lost response can outlive the observation screen. Keep the ID until acknowledged.
      attempts.set(key, commandId);
      await service.introduceScene({ ...draft, commandId });
      attempts.delete(key);
    }, "情景を預かりました。");
  }
  function deleteGardenTarget(
    guard: GardenDeletionGuard,
    context: NonNullable<Snapshot["operationContext"]>,
  ) {
    const target = { worldId: guard.world.id, placeId: guard.place?.id };
    const kind = guard.place ? "場" : "世界";
    return command(
      async () => {
        const deletion = { target, acknowledged: false };
        gardenDeletion.current = deletion;
        try {
          await service.deleteGardenTarget(guard, context);
        } catch (error) {
          // A write response can be lost. Read the original ID before offering another confirmation.
          const current = await service
            .gardenDetail(target)
            .catch(() => undefined);
          if (current === undefined) {
            awaitingRefresh.current = () => undefined;
            setSnapshotPending(true);
            throw "GardenDeletionResultUnavailable";
          }
          if (current !== null) {
            gardenDeletion.current = undefined;
            try {
              await refresh();
            } catch {
              awaitingRefresh.current = () => undefined;
              setSnapshotPending(true);
            }
            throw error;
          }
        }
        deletion.acknowledged = true;
      },
      `${kind}を削除しました。`,
      (error) => {
        if (error === "GardenDeletionResultUnavailable")
          return "削除結果を確認できませんでした。「状態を読み込み直す」で対象を確認してください。";
        if (error === "Conflict")
          return "対象や設定が変わったか、別の処理が進行中です。最新の状態を確認してください。";
        if (error === "GateClosed")
          return "観察画面で「停止」を選び、最新の削除対象を確認してください。";
        if (error === "InvariantViolation")
          return "履歴の帰属を確認できません。対象のデータを保全するため削除を停止しました。";
        return resourceErrorMessage(error);
      },
      false,
      { completion: "delete-garden-target" },
    );
  }
  function isEditingCurrent(connection: Connection) {
    const editing = latestSnapshot.current?.editingCatalog.connections.find(
      (item) => item.id === connection.id,
    );
    return (
      editing?.revision === connection.revision &&
      editing.url === connection.url &&
      editing.authMode === connection.authMode
    );
  }
  function isCurrent(connection: Connection, candidateScope?: string) {
    const current = latestSnapshot.current;
    if (!current || !isEditingCurrent(connection)) return false;
    const scope = discoveryScope(current, connection);
    return (
      scope.applied &&
      (candidateScope === undefined || scope.key === candidateScope)
    );
  }
  function fetchModels(
    connection: Connection,
    failure: (error: unknown) => string,
  ) {
    if (!snapshot || pollError) return;
    const scope = discoveryState(snapshot, connection, discoveryResults);
    if (!scope.canFetch || !scope.key) return;
    const key = scope.key;
    const issued = discoveryInterruption.current;
    let models: DiscoveredModel[];
    const remember = (result: DiscoveryResult) => {
      if (issued !== discoveryInterruption.current) return false;
      const current = latestSnapshot.current;
      const editing = current?.editingCatalog.connections.find(
        (item) => item.id === connection.id,
      );
      if (
        !current ||
        !editing ||
        !relevantDiscovery(discoveryScope(current, editing), result)
      )
        return false;
      setDiscoveryResults((previous) =>
        new Map(previous).set(connection.id, result),
      );
      return true;
    };
    void command(
      async () => {
        if (!isCurrent(connection, key)) throw "Conflict";
        models = await service.listConnectionModels(
          connection.id,
          connection.revision,
        );
      },
      () => {
        remember({ key, models });
        return "";
      },
      (error) => {
        const needsApproval =
          error === "ConnectionRouteChanged" ||
          error === "RouteApprovalRequired";
        const message = failure(error);
        remember({
          key: needsApproval ? scope.routeKey! : key,
          error: message,
          needsApproval,
        });
        return "";
      },
      false,
    );
  }
  const interrupt = useCallback(
    async (source?: Element) => {
      if (stopFlight.current) return false;
      const origin = source
        ? commandOrigin(source, currentScreen.current)
        : captureOrigin();
      const receiptOrigin = source
        ? origin
        : commandOrigin(null, origin.screen);
      stopFlight.current = true;
      const wait = preparationWait.current?.id;
      setToast(undefined);
      snapshotEpoch.current++;
      discoveryInterruption.current++;
      gate.current.interrupt();
      setInterrupting(true);
      try {
        await service.control("Stop");
        await fetching.current?.catch(() => {});
        await refresh();
        if (currentCommandOrigin(receiptOrigin, currentScreen.current))
          publish({
            origin: receiptOrigin,
            status:
              "停止を要求しました。確定済みの結果と保留は維持しています。",
          });
        return true;
      } catch (error) {
        if (currentCommandOrigin(origin, currentScreen.current))
          publish({ origin, error: resourceErrorMessage(error) });
        return false;
      } finally {
        if (wait && entryWait.current === wait) cancelPreparationWait();
        else if (wait) finishPreparationWait(wait);
        stopFlight.current = false;
        if (alive.current) setInterrupting(false);
      }
    },
    [
      cancelPreparationWait,
      captureOrigin,
      finishPreparationWait,
      preparationWait,
      publish,
      service,
      refresh,
    ],
  );
  const activePage =
    page === "recovery"
      ? "settings"
      : page === "observe" && !snapshot?.catalog.world
        ? "garden"
        : (page ?? "garden");
  const companionVisible = activePage === "companion";
  const management = activePage !== "observe";
  const managementKey =
    activePage === "garden"
      ? scopeKey
      : activePage === "residents"
        ? "residents:" + residentEntryRevision
        : activePage;
  const showGardenPreparation = activePage === "garden" && !!snapshot;
  const worlds = snapshot?.observationWorlds ?? [];
  const observationExpansion = useWorldTreeExpansion({
    worlds: snapshot?.observationWorlds,
    currentWorldId: snapshot?.catalog.world?.id,
    visible: activePage === "observe" && !compact && worlds.length > 0,
    collapseOnNarrowScreen: true,
  });
  const initialGardenWorldId =
    snapshot?.editingCatalog.world?.id ?? worlds[0]?.id;
  const selectedGardenTarget =
    gardenTarget ??
    (initialGardenWorldId ? { worldId: initialGardenWorldId } : undefined);
  function selectGardenTarget(target: GardenTarget) {
    if (
      target.worldId !== selectedGardenTarget?.worldId ||
      target.placeId !== selectedGardenTarget?.placeId
    ) {
      navigation.current++;
      setNavigationRevision(navigation.current);
      cancelPreparationWait();
    }
    setGardenTarget(target);
  }
  const gardenVisible =
    activePage === "garden" &&
    !compact &&
    !!snapshot &&
    (!!initialGardenWorldId || !guideTarget);
  useEffect(() => {
    if (
      gardenVisible &&
      !guideTarget &&
      !gardenTarget &&
      initialGardenWorldId
    ) {
      setGardenTarget({ worldId: initialGardenWorldId });
    }
  }, [gardenVisible, guideTarget, gardenTarget, initialGardenWorldId]);
  const gardenExpansion = useWorldTreeExpansion({
    worlds: snapshot?.observationWorlds,
    currentWorldId: selectedGardenTarget?.worldId,
    visible: gardenVisible,
  });
  const [membershipWorldId, setMembershipWorldId] = useState<string | null>();
  const membershipExpansion = useWorldTreeExpansion({
    worlds: snapshot?.observationWorlds,
    currentWorldId: membershipWorldId ?? worlds[0]?.id,
    visible: activePage === "residents" && membershipWorldId !== undefined,
  });
  const currentWorldIndex = worlds.findIndex(
    (world) => world.id === snapshot?.catalog.world?.id,
  );
  const currentWorld = worlds[currentWorldIndex];
  const currentPlaceIndex =
    currentWorld?.places.findIndex(
      (place) => place.id === snapshot?.catalog.place?.id,
    ) ?? -1;
  const snapshotStale = snapshotPending || !!pollError;
  const observationUnavailable = !snapshot
    ? pollError
      ? "箱庭を読み込めませんでした。"
      : "箱庭を読み込んでいます…"
    : !snapshot.catalog.world
      ? observationTargetNotice(snapshot, snapshotStale)
      : undefined;
  const scopeLocked =
    !snapshot ||
    busy ||
    interrupting ||
    snapshot.busy ||
    snapshot.runIntent ||
    snapshot.lifecycle !== "Stopped";
  function switchScope(
    destination: ObservationDestination,
    after: NonNullable<typeof page>,
  ) {
    if (scopeLocked || snapshotPending || pollError) return;
    cancelPreparationWait();
    const origin = navigation.current;
    void command(
      () => service.selectObservationScope(destination),
      "観察する場を切り替えました。",
      "切替先の場を開けませんでした。",
      false,
    ).then((selected) => {
      if (selected && navigation.current === origin) navigate(after);
    });
  }
  function selectScope(world: ObservationWorld, place: ObservationPlace) {
    switchScope(
      {
        worldId: world.id,
        worldRevision: world.revision,
        placeId: place.id,
        placeRevision: place.revision,
      },
      page ?? "observe",
    );
  }
  function tab(id: ManagementPage | "observe" | "companion", label: string) {
    const unavailable = id === "observe" && !!observationUnavailable;
    return (
      <button
        type="button"
        aria-current={activePage === id ? "page" : undefined}
        aria-disabled={unavailable || undefined}
        aria-describedby={unavailable ? "observe-unavailable" : undefined}
        onClick={() => {
          if (!unavailable) navigate(id);
        }}
      >
        {label}
      </button>
    );
  }
  const preparation = snapshot && (
    <ResourcePreparation
      snapshot={snapshot}
      snapshotStale={snapshotStale}
      discoveryResults={discoveryResults}
      busy={busy || interrupting || snapshotPending || !!pollError}
      onAction={prepareAction}
      missingEditedConnection={missingEditedConnection}
      readState={snapshotPending ? "pending" : preparationRead}
      onRetryRead={() => setPreparationRead("loading")}
    />
  );
  if (compact && snapshot) {
    const reason = observationStopReason(snapshot);
    return (
      <CompactObservation
        snapshot={snapshot}
        onReturn={() => void switchObservationWindow("Normal")}
        returnButton={windowModeButton}
        switching={switchingWindow}
        stale={!!pollError}
        windowError={windowModeError}
        stopMessage={
          reason === "GateClosed"
            ? "詳しい停止理由は不明です。"
            : reason
              ? resourceErrorMessage(reason)
              : undefined
        }
      />
    );
  }
  return (
    <CommandFeedbackContext.Provider
      value={{
        ...feedback,
        result:
          feedback.result &&
          currentCommandOrigin(
            feedback.result.origin,
            screen,
            !feedback.result.success && !feedback.result.revisionConflict,
          )
            ? feedback.result
            : undefined,
        busy: busy || interrupting,
        interrupt,
        capturePreviewScope,
        retrySnapshot: snapshotPending ? retrySnapshot : undefined,
        snapshotWarning,
        beginSuccess,
      }}
    >
      <PreparationLoading
        wait={preparationLoading}
        stopping={interrupting}
        onStop={
          entryWait.current === preparationLoading?.id ? undefined : interrupt
        }
      />
      <div
        className={management ? "layout" : "layout observing"}
        onClickCapture={captureCommandOrigin}
        onSubmitCapture={captureCommandOrigin}
        onChangeCapture={captureCommandOrigin}
      >
        <nav className="primary-navigation" aria-label="画面の切り替え">
          <div className="nav-group">
            {tab("observe", "観察")}
            {tab("garden", "箱庭")}
            {tab("residents", "住人")}
            {service.companion && tab("companion", "観察仲間")}
          </div>
          <div className="nav-group nav-admin">
            {tab("usage", "利用量")}
            {tab("settings", "設定")}
          </div>
        </nav>
        {observationUnavailable && (
          <small
            id="observe-unavailable"
            className="garden-observation-notice"
            hidden={
              !snapshot ||
              (activePage !== "garden" && activePage !== "preparation")
            }
          >
            {observationUnavailable}
          </small>
        )}
        <main
          ref={main}
          tabIndex={-1}
          aria-busy={busy || interrupting || !snapshot || !!preparationLoading}
        >
          {showGardenPreparation && (
            <div className="management-actions">
              <button type="button" onClick={returnToPreparation}>
                観察をはじめる準備
              </button>
            </div>
          )}
          {pollError && (
            <p role="alert" className="error">
              {pollError}
            </p>
          )}
          {snapshot && (
            <ResourceBudgetAlerts
              alerts={snapshot.settings.budgetAlerts}
              busy={busy || interrupting}
              onSettings={() => navigate("usage")}
              onDismiss={(alert) => {
                void command(
                  () =>
                    service.dismissBudgetAlert(
                      alert.worldId,
                      alert.periodId,
                      alert.alertRevision,
                    ),
                  "残量の通知を確認済みにしました。",
                );
              }}
            />
          )}
          <SnapshotRefreshFeedback className="snapshot-retry" />
          {guide?.returnPage && (
            <button
              type="button"
              disabled={busy || interrupting}
              onClick={returnFromGuide}
            >
              {guide.returnPage === "observe" ? "観察に戻る" : "準備に戻る"}
            </button>
          )}
          {snapshot && service.companion && companionMounted && (
            <div hidden={!companionVisible}>
              <ObservationCompanion
                service={service.companion}
                profiles={snapshot.editingCatalog.profiles}
                canSend={snapshot.realInferenceEnabled}
                visible={companionVisible}
                revision={companionRevision}
                onExecutionFinished={() =>
                  setCompanionRevision((value) => value + 1)
                }
                onSettings={() =>
                  navigate("settings", undefined, "settings-companion")
                }
                onConnectionSettings={() =>
                  navigate("settings", undefined, "settings-connections")
                }
                renderResponseCheck={(
                  hold,
                  savedModelId,
                  visible,
                  onCompleted,
                ) => (
                  <CompanionResponseCheck
                    hold={hold}
                    savedModelId={savedModelId}
                    visible={visible}
                    snapshot={snapshot}
                    snapshotStale={snapshotStale}
                    busy={busy || interrupting || snapshot.busy}
                    service={service}
                    command={command}
                    onCompleted={onCompleted}
                  />
                )}
                onUsage={(worldId) => {
                  navigate("usage");
                  setCompanionUsageWorldId(worldId);
                }}
              />
            </div>
          )}
          {!snapshot ? (
            <p>箱庭を読み込んでいます…</p>
          ) : page === "preparation" ? (
            preparation
          ) : companionVisible ? null : management ? (
            <GuidedDialogContext.Provider
              value={
                guideTarget
                  ? {
                      target: guideTarget,
                      onReturn: guide?.returnPage ? returnFromGuide : undefined,
                    }
                  : null
              }
            >
              <ModelDiscoveryContext.Provider
                value={{
                  results: discoveryResults,
                  stale: snapshotStale,
                  fetchModels,
                  isEditingCurrent,
                  isCurrent,
                }}
              >
                <ResourceManagement
                  key={managementKey}
                  settingsSection={settingsSection}
                  fileTransferDestination={fileTransferDestination}
                  companionUsageWorldId={companionUsageWorldId}
                  page={activePage === "preparation" ? "garden" : activePage}
                  onNavigate={navigate}
                  onRecoveryUsage={() =>
                    navigate(
                      "usage",
                      undefined,
                      undefined,
                      page === "recovery" ? guide?.returnPage : undefined,
                    )
                  }
                  gardenTarget={selectedGardenTarget}
                  onGardenTarget={selectGardenTarget}
                  residentTarget={gardenResidentTarget}
                  usageWorldId={gardenUsageWorldId}
                  onGardenResidents={(target) => {
                    navigate("residents");
                    setGardenResidentTarget(target);
                  }}
                  onGardenUsage={(target) => {
                    navigate("usage");
                    setGardenUsageWorldId(target.worldId);
                  }}
                  onObserveTarget={(target) => {
                    if (
                      target.worldId === snapshot.catalog.world?.id &&
                      target.placeId === snapshot.catalog.place?.id
                    )
                      navigate("observe");
                    else switchScope(target, "observe");
                  }}
                  onDeleteGardenTarget={deleteGardenTarget}
                  guideTarget={guideTarget}
                  onReturnFromPreparation={
                    guide?.returnPage === "preparation"
                      ? returnFromGuide
                      : undefined
                  }
                  snapshot={snapshot}
                  gardenWorldAdd={gardenWorldAdd}
                  gardenExpansion={gardenExpansion}
                  membershipExpansion={membershipExpansion}
                  onMembershipOpened={setMembershipWorldId}
                  snapshotPending={snapshotPending}
                  snapshotStale={snapshotStale}
                  service={service}
                  busy={busy || interrupting}
                  command={command}
                />
              </ModelDiscoveryContext.Provider>
            </GuidedDialogContext.Provider>
          ) : (
            <ResourceObserver
              key={observationScopeRevision.current}
              snapshot={snapshot}
              evaluationStatus={
                <PlaceEvaluation
                  snapshot={snapshot}
                  snapshotStale={snapshotPending || !!pollError}
                  busy={busy || interrupting}
                  onAction={(action) => prepareAction(action, "observe")}
                />
              }
              worldTree={
                worlds.length > 0 && (
                  <ObservationWorldTree
                    worlds={worlds}
                    catalog={snapshot.catalog}
                    expansion={observationExpansion}
                    locked={scopeLocked || snapshotPending || !!pollError}
                    onSelect={selectScope}
                  />
                )
              }
              worldName={
                currentWorld && distinctName(worlds, currentWorldIndex)
              }
              placeName={
                currentWorld && currentPlaceIndex >= 0
                  ? distinctName(currentWorld.places, currentPlaceIndex)
                  : undefined
              }
              windowModeControl={
                snapshot.observationWindowMode === "Normal" &&
                service.setObservationWindowMode && (
                  <button
                    type="button"
                    ref={windowModeButton}
                    disabled={
                      switchingWindow || busy || interrupting || snapshotPending
                    }
                    onClick={() => void switchObservationWindow("Compact")}
                  >
                    コンパクト表示
                  </button>
                )
              }
              loadHistory={loadObservationHistory}
              timingObservedAt={pollError ? null : snapshotReceivedAt.current}
              readingSession={observationReading}
              busy={busy || interrupting}
              stopping={interrupting}
              onStop={interrupt}
              onManage={() => navigate("garden")}
              onPreparation={returnToPreparation}
              onRecovery={() => navigate("recovery")}
              onConnectionSettings={() =>
                navigate("settings", undefined, "settings-connections")
              }
              stopMessage={
                snapshot.lastError
                  ? resourceErrorMessage(snapshot.lastError)
                  : undefined
              }
              renderResponseCheck={(profile) => (
                <ModelResponseCheck
                  profile={profile}
                  snapshot={snapshot}
                  busy={busy || interrupting || snapshot.busy}
                  service={service}
                  command={command}
                  buttonLabel="モデルの応答確認へ"
                />
              )}
              onCare={() => {
                const world = snapshot.catalog.world;
                return world
                  ? command(
                      () => service.care(world.id),
                      "お手入れを受け付けました。",
                    )
                  : Promise.resolve(false);
              }}
              onControl={(action) =>
                command(
                  () => service.control(action),
                  action === "Start"
                    ? "会話の開始を受け付けました。"
                    : "会話の操作を受け付けました。",
                )
              }
              onTheme={(text) =>
                command(
                  () => service.introduceTheme(text),
                  "話題の種を受け付けました。住人には次の会話から届きます。",
                )
              }
              onScene={introduceScene}
              notice={<SuccessToast notice={toast} dismiss={dismissToast} />}
              windowError={windowModeError}
            />
          )}
        </main>
        {management && <SuccessToast notice={toast} dismiss={dismissToast} />}
      </div>
    </CommandFeedbackContext.Provider>
  );
}
