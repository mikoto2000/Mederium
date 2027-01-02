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
export const CommandFeedbackContext = createContext<{
  version: number;
  error: string;
  notice: string;
  busy: boolean;
  interrupt?: () => Promise<unknown>;
  retrySnapshot?: () => Promise<void>;
}>({
  version: 0,
  error: "",
  notice: "",
  busy: false,
});
export const GuidedDialogContext = createContext<{
  target: string;
  onReturn: () => void;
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
  onOpened?: () => void;
  onClosed?: () => void;
  closeOnSuccess?: boolean | string;
  allowWhileBusy?: boolean;
  guideTarget?: string;
  disclosure?: DialogDisclosure;
}) {
  const id = useId();
  const modal = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const feedbackAlert = useRef<HTMLParagraphElement>(null);
  const feedback = useContext(CommandFeedbackContext);
  const [openedAt, setOpenedAt] = useState(feedback.version);
  const [interrupting, setInterrupting] = useState(false);
  const interruptFlight = useRef(false);
  const locked = busy || (!allowWhileBusy && feedback.busy);
  const guide = useContext(GuidedDialogContext);
  const guided = guide !== null && guide.target === guideTarget;
  const guidedOpened = useRef(false);
  const returnFocus = disclosure?.returnFocus;

  function open() {
    setOpenedAt(feedback.version);
    const dialog = modal.current;
    dialog?.showModal();
    disclosure?.close();
    onOpened?.();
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
      feedback.version > openedAt &&
      feedback.notice &&
      (closeOnSuccess === true || feedback.notice === closeOnSuccess) &&
      !locked
    )
      modal.current.close();
  }, [feedback.version, feedback.notice, openedAt, locked, closeOnSuccess]);
  useEffect(() => {
    if (
      modal.current?.open &&
      feedback.version > openedAt &&
      feedback.error &&
      !locked
    )
      feedbackAlert.current?.focus();
  }, [feedback.version, feedback.error, openedAt, locked]);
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
          onClosed?.();
          if (guided) guide.onReturn();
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
            onClick={() => {
              if (interruptFlight.current) return;
              interruptFlight.current = true;
              setInterrupting(true);
              void feedback.interrupt!().finally(() => {
                interruptFlight.current = false;
                setInterrupting(false);
              });
            }}
          >
            処理の停止を要求
          </button>
        )}
        {feedback.version > openedAt && feedback.error && (
          <p className="error" role="alert" ref={feedbackAlert} tabIndex={-1}>
            {feedback.error}
          </p>
        )}
        {feedback.version > openedAt && feedback.notice && (
          <p role="status">{feedback.notice}</p>
        )}
        {feedback.retrySnapshot && (
          <button
            type="button"
            disabled={locked}
            onClick={() => void feedback.retrySnapshot?.()}
          >
            状態を読み込み直す
          </button>
        )}
        <div
          style={{ display: "contents" }}
          inert={feedback.retrySnapshot !== undefined}
        >
          {children}
        </div>
      </dialog>
    </>
  );
}
