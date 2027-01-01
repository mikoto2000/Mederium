import { useCallback, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
import type {
  Agent,
  ResidentFileKind,
  ResidentFileRegistration,
  ResidentFiles,
  ResidentFileTarget,
  ResidentImportPreview,
} from "./resourceApplication.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import { useFilePreview } from "./useFilePreview.js";

const labels: Record<ResidentFileKind, string> = {
  definition: "定義のみ",
  copy: "記憶付き複製",
};

type Props = {
  service: ResidentFiles;
  target: ResidentFileTarget;
  busy: boolean;
  stopped: boolean;
  command: ResourceCommand;
};

export function ResidentFileExport({
  service,
  target,
  busy,
  stopped,
  command,
  resident,
  subject = resident.name,
}: Props & {
  resident: Pick<Agent, "id" | "name" | "revision">;
  subject?: string;
}) {
  const [kind, setKind] = useState<ResidentFileKind>("definition");
  return (
    <ActionDialog title="ファイルに書き出す" disabled={!stopped} busy={busy}>
      <p>書き出す住人　{subject}</p>
      <fieldset disabled={busy}>
        <legend>書き出す内容</legend>
        {Object.entries(labels)
          .filter(
            ([value]) => value === "definition" || service.memoryAvailable,
          )
          .map(([value, label]) => (
            <label key={value}>
              <input
                type="radio"
                name="resident-file-kind"
                checked={kind === value}
                onChange={() => setKind(value as ResidentFileKind)}
              />
              {label}
            </label>
          ))}
      </fieldset>
      {kind === "definition" ? (
        <p>
          名前、SOUL、アイコン、来歴を照合するためのIDをZIPに保存します。暗号化されません。自由記述の共有範囲を確認してください。
        </p>
      ) : (
        <>
          <p>
            記憶付きのZIPには、本人の非公開記憶や見聞きした発話が暗号化されずに入ります。受け取った人や保存先にアクセスできる人は本文を読めます。
          </p>
          <p>
            共有・同期フォルダへの保存や配布は、共有範囲を確認してから行ってください。必要なら、保存後にご自身で暗号化したファイルを使ってください。
          </p>
        </>
      )}
      <p>書出し後も元の住人はそのままです。</p>
      <button
        type="button"
        disabled={busy || !stopped}
        onClick={() => {
          let saved = false;
          void command(
            async () => {
              saved = await service.exportResident(
                target,
                resident.id,
                resident.revision,
                kind,
              );
            },
            () => (saved ? "住人ファイルを保存しました。" : ""),
            undefined,
            false,
          );
        }}
      >
        保存先を選ぶ
      </button>
    </ActionDialog>
  );
}

function RegistrationDetails({
  registration,
}: {
  registration: ResidentFileRegistration;
}) {
  return (
    <>
      <p>
        {registration.deleted
          ? "このファイルで登録した住人は削除済みです。"
          : "このファイルは取込済みです。"}
      </p>
      <p>
        初回登録先　
        {registration.worldName ?? registration.worldId ?? "世界未所属"} /{" "}
        {registration.placeName ?? registration.placeId ?? "場未配置"}
      </p>
      <p>初回の住人 ID　{registration.residentId}</p>
    </>
  );
}

export function ResidentImportDetails({
  preview,
}: {
  preview: ResidentImportPreview;
}) {
  return (
    <>
      <p>
        <AgentAvatar name={preview.name} iconDataUrl={preview.iconDataUrl} />
        {preview.name} · {labels[preview.kind]}
      </p>
      <p>
        {preview.existing ? "追加登録先" : "取込先"}　
        {preview.worldName ?? "世界未所属"} / {preview.placeName ?? "場未配置"}
      </p>
      {preview.kind === "copy" ? (
        <p>
          このファイルは暗号化されていません。本人の非公開記憶と、本人が見聞きした発話が含まれます。共有範囲を確認してから登録してください。
        </p>
      ) : (
        <p>
          このファイルは暗号化されていません。自由記述の共有範囲を確認してから登録してください。
        </p>
      )}
      <label>
        SOUL
        <textarea readOnly value={preview.soul} />
      </label>
      <p>
        未参加・モデル未設定で登録します。準備・招待・観察開始は、取込後にそれぞれ操作します。
      </p>
      {preview.sameName && (
        <p>同じ名前の住人がいます。追加登録すると別の住人になります。</p>
      )}
      <p>元の住人はそのままで、別の住人として登録します。</p>
      {preview.existing && (
        <RegistrationDetails registration={preview.existing} />
      )}
    </>
  );
}

export function ResidentFileImport({
  service,
  target,
  busy,
  stopped,
  command,
  destinationName,
  onWorldSetFile,
}: Omit<Props, "target"> & {
  target: ResidentFileTarget | Pick<ResidentFileTarget, "operationContext">;
  destinationName?: string;
  onWorldSetFile?: () => void;
}) {
  const cancel = useCallback(
    (id: string) => service.cancelImport(id),
    [service],
  );
  const { preview, update } = useFilePreview<ResidentImportPreview>(cancel);
  const [wrongFormat, setWrongFormat] = useState(false);

  const [confirmed, setConfirmed] = useState<ResidentFileRegistration | null>(
    null,
  );

  function submit(additionalCopy: boolean) {
    if (!preview) return;
    const viewingExisting = preview.existing !== null && !additionalCopy;
    void command(
      async () => {
        const result = await service.acceptImport(preview.id, additionalCopy);
        update(null, false);
        if (viewingExisting) setConfirmed(result);
      },
      viewingExisting ? "" : "住人を取り込みました。",
      undefined,
      false,
    );
  }

  return (
    <ActionDialog
      title="住人をファイルから取り込む"
      disabled={!stopped}
      busy={busy}
      onClosed={() => {
        update(null);
        setConfirmed(null);
        setWrongFormat(false);
      }}
    >
      {confirmed && <RegistrationDetails registration={confirmed} />}
      {!preview && (
        <>
          {destinationName && <p>取込先　{destinationName}</p>}
          <p>
            {service.memoryAvailable
              ? "端末のダイアログで住人ファイルを選びます。住人ファイルは暗号化されていません。記憶付きのファイルには、本人の非公開記憶と本人が見聞きした発話が含まれます。共有範囲を確認してから取り込んでください。"
              : "端末のダイアログで住人の定義ファイルを選びます。住人ファイルは暗号化されていません。自由記述の共有範囲を確認してください。"}
          </p>
          <button
            type="button"
            disabled={busy || !stopped}
            onClick={() => {
              setWrongFormat(false);
              void command(
                async () => {
                  try {
                    const opened = await service.previewImport(target);
                    update(opened);
                    if (opened) setConfirmed(null);
                  } catch (error) {
                    setWrongFormat(
                      error === "UnsupportedResidentFile" ||
                        error === "InvalidInput",
                    );
                    throw error;
                  }
                },
                "",
                undefined,
                false,
              );
            }}
          >
            ファイルを選ぶ
          </button>
          {wrongFormat && onWorldSetFile && (
            <button type="button" disabled={busy} onClick={onWorldSetFile}>
              ワールドセットの取り込みへ
            </button>
          )}
        </>
      )}
      {preview && (
        <>
          {destinationName && <p>選択した世界・場　{destinationName}</p>}
          <ResidentImportDetails preview={preview} />
          <button
            type="button"
            disabled={busy || !stopped}
            onClick={() => submit(false)}
          >
            {preview.existing ? "初回の登録結果を確認する" : "未参加で登録する"}
          </button>
          {preview.existing && (
            <button
              type="button"
              disabled={busy || !stopped}
              onClick={() => submit(true)}
            >
              別の住人として追加登録する
            </button>
          )}
        </>
      )}
    </ActionDialog>
  );
}
