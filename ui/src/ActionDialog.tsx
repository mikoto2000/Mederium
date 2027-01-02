import {
  createContext,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { ReactNode } from "react";
import {
  beginCommandDialog,
  CommandFeedbackContext,
  CommandTargetContext,
  DialogOpeningContext,
  SnapshotRefreshFeedback,
} from "./CommandFeedback.js";
import type { CommandCompletion } from "./CommandFeedback.js";
export { CommandFeedbackContext } from "./CommandFeedback.js";
export const GuidedDialogContext = createContext<{
  target: string;
  onReturn?: () => void;
} | null>(null);

export type DialogDisclosure = {
  expanded: boolean;
  close: () => void;
  returnFocus: () => void;
};

export function ActionDialog({
  title,
  buttonLabel,
  cancelLabel,
  children,
  busy = false,
  disabled = false,
  onOpened,
  onClosed,
  closeOnSuccess = true,
  allowWhileBusy = false,
  guideTarget,
  disclosure,
}: {
  title: string;
  buttonLabel?: string;
  cancelLabel?: string;
  children: ReactNode;
  busy?: boolean;
  disabled?: boolean;
  onOpened?: (dialog: HTMLDialogElement) => void;
  onClosed?: () => void;
  closeOnSuccess?: boolean | CommandCompletion;
  allowWhileBusy?: boolean;
  guideTarget?: string;
  disclosure?: DialogDisclosure;
}) {
  const id = useId();
  const modal = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const feedbackAlert = useRef<HTMLParagraphElement>(null);
  const feedback = useContext(CommandFeedbackContext);
  const revision = useContext(CommandTargetContext);
  const [opening, setOpening] = useState(0);
  const result = feedback.result;
  const owned =
    result &&
    modal.current &&
    result.origin.dialog === modal.current &&
    result.origin.opening === modal.current.dataset.commandOpening;
  const error =
    owned && (result.revisionConflict || result.origin.revision === revision)
      ? result.error
      : undefined;
  const status =
    owned && result.origin.revision === revision ? result.status : undefined;
  const [interrupting, setInterrupting] = useState(false);
  const interruptFlight = useRef(false);
  const locked = busy || (!allowWhileBusy && feedback.busy);
  const guide = useContext(GuidedDialogContext);
  const guided = guide !== null && guide.target === guideTarget;
  const guidedOpened = useRef(false);
  const returnToGuide = useRef<(() => void) | undefined>(undefined);
  const returnFocus = disclosure?.returnFocus;

  function open() {
    returnToGuide.current = guided ? guide.onReturn : undefined;
    const dialog = modal.current;
    beginCommandDialog(dialog);
    setOpening((current) => current + 1);
    disclosure?.close();
    if (dialog) onOpened?.(dialog);
    dialog
      ?.querySelector<HTMLElement>(
        'form input:not([disabled], [type="hidden"], [type="file"]), form select:not([disabled]), form textarea:not([disabled], [readonly])',
      )
      ?.focus();
  }

  useLayoutEffect(() => {
    const dialog = modal.current;
    return () => {
      if (dialog?.open && returnFocus) queueMicrotask(returnFocus);
    };
  }, [returnFocus]);

  useLayoutEffect(() => {
    if (guided && !guidedOpened.current && !disabled && !locked) {
      guidedOpened.current = true;
      open();
    }
    if (!guided) guidedOpened.current = false;
  });
  useEffect(() => {
    if (
      modal.current?.open &&
      owned &&
      result.success &&
      (closeOnSuccess === true || result.completion === closeOnSuccess) &&
      !locked
    )
      modal.current.close();
  }, [owned, result, locked, closeOnSuccess]);
  useEffect(() => {
    if (modal.current?.open && error && !locked) feedbackAlert.current?.focus();
  }, [result, error, locked]);
  return (
    <>
      <button
        type="button"
        ref={opener}
        aria-haspopup="dialog"
        aria-controls={id}
        hidden={disclosure?.expanded === false}
        disabled={disabled || locked}
        onClick={open}
      >
        {buttonLabel ?? title}
      </button>
      <dialog
        id={id}
        ref={modal}
        className="action-dialog"
        aria-labelledby={`${id}-title`}
        onCancel={(event) => {
          if (locked) event.preventDefault();
        }}
        onClose={() => {
          if (modal.current?.open) return;
          const returnFromDialog = returnToGuide.current;
          returnToGuide.current = undefined;
          onClosed?.();
          if (returnFromDialog) returnFromDialog();
          else if (returnFocus) returnFocus();
          else opener.current?.focus();
        }}
      >
        <div className="dialog-heading">
          <h2 id={`${id}-title`}>{title}</h2>
          <button
            type="button"
            aria-label={cancelLabel ?? `${title}を閉じる`}
            disabled={locked}
            onClick={() => modal.current?.close()}
          >
            {cancelLabel ?? "閉じる"}
          </button>
        </div>
        {locked && !allowWhileBusy && feedback.interrupt && (
          <button
            type="button"
            disabled={interrupting}
            onClick={(event) => {
              if (interruptFlight.current) return;
              interruptFlight.current = true;
              setInterrupting(true);
              void feedback.interrupt!(event.currentTarget).finally(() => {
                interruptFlight.current = false;
                setInterrupting(false);
              });
            }}
          >
            処理の停止を要求
          </button>
        )}
        {error && (
          <p className="error" role="alert" ref={feedbackAlert} tabIndex={-1}>
            {error}
          </p>
        )}
        {status && <p role="status">{status}</p>}
        <SnapshotRefreshFeedback disabled={locked} />
        <div
          style={{ display: "contents" }}
          inert={feedback.retrySnapshot !== undefined}
        >
          <DialogOpeningContext.Provider value={opening}>
            {children}
          </DialogOpeningContext.Provider>
        </div>
      </dialog>
    </>
  );
}
