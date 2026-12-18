import {
  createContext,
  useContext,
  useEffect,
  useId,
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
}>({
  version: 0,
  error: "",
  notice: "",
  busy: false,
});
export function ActionDialog({
  title,
  buttonLabel,
  children,
  busy = false,
  disabled = false,
  onOpened,
  onClosed,
  closeOnSuccess = true,
  allowWhileBusy = false,
}: {
  title: string;
  buttonLabel?: string;
  children: ReactNode;
  busy?: boolean;
  disabled?: boolean;
  onOpened?: () => void;
  onClosed?: () => void;
  closeOnSuccess?: boolean;
  allowWhileBusy?: boolean;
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
  useEffect(() => {
    if (
      modal.current?.open &&
      feedback.version > openedAt &&
      feedback.notice &&
      closeOnSuccess &&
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
        disabled={disabled || locked}
        onClick={() => {
          setOpenedAt(feedback.version);
          const dialog = modal.current;
          dialog?.showModal();
          onOpened?.();
          const field = dialog?.querySelector<HTMLElement>(
            'form input:not([disabled], [type="hidden"], [type="file"]), form select:not([disabled]), form textarea:not([disabled], [readonly])',
          );
          field?.focus();
        }}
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
          opener.current?.focus();
        }}
      >
        <div className="dialog-heading">
          <h2 id={`${id}-title`}>{title}</h2>
          <button
            type="button"
            aria-label={`${title}を閉じる`}
            disabled={locked}
            onClick={() => modal.current?.close()}
          >
            閉じる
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
        {children}
      </dialog>
    </>
  );
}
