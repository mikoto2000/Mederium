import {
  createContext,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import type { FormEvent, HTMLAttributes } from "react";

export type CommandCompletion =
  | "delete-garden-target"
  | "save-connection"
  | "save-profile"
  | "save-model-format"
  | "save-resident"
  | "transfer-world-set";

export type CommandOrigin = {
  screen: symbol;
  dialog: HTMLDialogElement | null;
  opening: string | undefined;
  target: HTMLElement | null;
  revision: string | undefined;
};

export function commandOrigin(
  source: Element | null,
  screen: symbol,
): CommandOrigin {
  const dialog = source?.closest<HTMLDialogElement>("dialog[open]") ?? null;
  const target = source?.closest<HTMLElement>("[data-command-target]") ?? null;
  return {
    screen,
    dialog,
    opening: dialog?.dataset.commandOpening,
    target,
    revision: target?.dataset.commandTarget,
  };
}

export function beginCommandDialog(dialog: HTMLDialogElement | null) {
  if (dialog) {
    dialog.dataset.commandOpening = String(
      Number(dialog.dataset.commandOpening ?? 0) + 1,
    );
    dialog.showModal();
  }
}

export function currentCommandOrigin(
  origin: CommandOrigin,
  screen: symbol,
  checkRevision = true,
) {
  return (
    origin.screen === screen &&
    (!origin.dialog ||
      (origin.dialog.isConnected &&
        origin.dialog.open &&
        origin.opening === origin.dialog.dataset.commandOpening)) &&
    (!origin.target ||
      (origin.target.isConnected &&
        (!checkRevision ||
          origin.revision === origin.target.dataset.commandTarget)))
  );
}

export type CommandResult = {
  origin: CommandOrigin;
  error?: string;
  status?: string;
  success?: true;
  completion?: CommandCompletion;
  revisionConflict?: true;
};

export const CommandFeedbackContext = createContext<{
  version: number;
  result?: CommandResult;
  busy: boolean;
  interrupt?: (source: Element) => Promise<unknown>;
  capturePreviewScope?: (source: Element) => () => boolean;
  retrySnapshot?: () => Promise<void>;
  snapshotWarning?: string;
  beginSuccess?: () => (message: string) => void;
}>({ version: 0, busy: false });
export const DialogOpeningContext = createContext(0);
export const CommandTargetContext = createContext<string | undefined>(
  undefined,
);

export function SnapshotRefreshFeedback({
  className,
  disabled,
}: {
  className?: string;
  disabled?: boolean;
}) {
  const { busy, retrySnapshot, snapshotWarning } = useContext(
    CommandFeedbackContext,
  );
  if (!retrySnapshot) return null;
  return (
    <div className={className}>
      {snapshotWarning && (
        <p className="error" role="alert">
          {snapshotWarning}
        </p>
      )}
      <button
        type="button"
        disabled={busy || disabled}
        onClick={() => void retrySnapshot()}
      >
        状態を読み込み直す
      </button>
    </div>
  );
}

export function CommandTarget({
  as: Container,
  revision,
  children,
  ...props
}: HTMLAttributes<HTMLElement> & {
  as: "article" | "div" | "form" | "section";
  revision?: string;
}) {
  return (
    <Container {...props} data-command-target={revision}>
      <CommandTargetContext.Provider value={revision}>
        {children}
      </CommandTargetContext.Provider>
    </Container>
  );
}

export function InlineCommandFeedback() {
  const { result } = useContext(CommandFeedbackContext);
  const target = useContext(CommandTargetContext);
  const anchor = useRef<HTMLSpanElement>(null);
  const owner = anchor.current?.closest("[data-command-target]");
  const visible =
    result &&
    !result.origin.dialog &&
    (target === undefined
      ? !result.origin.target
      : result.origin.target === owner && result.origin.revision === target);
  return (
    <>
      <span ref={anchor} hidden />
      {visible && result.error && (
        <p className="error" role="alert">
          {result.error}
        </p>
      )}
      {visible && result.status && <p role="status">{result.status}</p>}
    </>
  );
}

export type SuccessNotice = {
  message: string;
  expiresAt: number;
  returnFocus?: HTMLElement;
};

export function SuccessToast({
  notice,
  dismiss,
}: {
  notice?: SuccessNotice;
  dismiss: (notice: SuccessNotice) => void;
}) {
  const close = useRef<HTMLButtonElement>(null);
  function returnFocus(issued: SuccessNotice) {
    if (document.activeElement !== close.current) return;
    const origin = issued.returnFocus;
    if (origin?.isConnected && !origin.closest("dialog:not([open])")) {
      origin.focus({ preventScroll: true });
    }
    if (document.activeElement === close.current) {
      close.current
        ?.closest(".layout")
        ?.querySelector<HTMLElement>('[aria-current="page"]')
        ?.focus({ preventScroll: true });
    }
  }
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(
      () => {
        returnFocus(notice);
        dismiss(notice);
      },
      Math.max(0, notice.expiresAt - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [notice, dismiss]);
  return (
    <div className="success-toast" data-visible={Boolean(notice)}>
      <p role="status" aria-atomic="true">
        {notice && (
          <>
            <span aria-hidden="true">✓ </span>
            {notice.message}
          </>
        )}
      </p>
      {notice && (
        <button
          type="button"
          ref={close}
          aria-label="成功通知を閉じる"
          onClick={() => {
            returnFocus(notice);
            dismiss(notice);
          }}
        >
          閉じる
        </button>
      )}
    </div>
  );
}

export function useInputFeedback() {
  const id = useId();
  const opening = useContext(DialogOpeningContext);
  const [feedback, setFeedback] = useState<{
    opening: number;
    errors: Record<string, string>;
  }>();
  const errors = feedback?.opening === opening ? feedback.errors : {};
  function setErrors(next: Record<string, string>) {
    setFeedback({ opening, errors: next });
  }
  function clear(field: string) {
    if (errors[field]) setErrors({ ...errors, [field]: "" });
  }
  return {
    clear,
    setErrors,
    invalid(event: FormEvent<HTMLInputElement>, message: string) {
      event.preventDefault();
      const input = event.currentTarget;
      setFeedback((previous) => ({
        opening,
        errors: {
          ...(previous?.opening === opening ? previous.errors : {}),
          [input.name]: message,
        },
      }));
      if (input.form?.querySelector("input:invalid") === input) input.focus();
    },
    props(field: string, hint?: string, derived?: string) {
      const error = derived || errors[field];
      return {
        "aria-invalid": error ? true : undefined,
        "aria-describedby":
          [error && `${id}-${field}`, hint].filter(Boolean).join(" ") ||
          undefined,
      };
    },
    message(field: string, derived?: string) {
      const error = derived || errors[field];
      return (
        error && (
          <p className="error input-error" id={`${id}-${field}`} role="alert">
            {error}
          </p>
        )
      );
    },
  };
}
