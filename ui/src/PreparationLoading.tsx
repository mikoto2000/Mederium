import { useCallback, useLayoutEffect, useRef, useState } from "react";

export const readingPreparation = "最新の準備状況を確認しています…";

type Wait = {
  id: symbol;
  reason: string;
  stopSource?: HTMLDialogElement;
};

export function usePreparationLoading() {
  const current = useRef<Wait>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [visible, setVisible] = useState<Wait | null>(null);

  const finish = useCallback((id = current.current?.id) => {
    if (!id || current.current?.id !== id) return;
    current.current = null;
    clearTimeout(timer.current);
    setVisible(null);
  }, []);

  const begin = useCallback(
    (reason: string, stopSource?: HTMLDialogElement) => {
      finish();
      const id = Symbol();
      current.current = { id, reason, stopSource };
      timer.current = setTimeout(() => {
        if (current.current?.id === id) setVisible(current.current);
      }, 150);
      return id;
    },
    [finish],
  );

  const changeReason = useCallback((id: symbol, reason: string) => {
    if (current.current?.id !== id) return;
    const wait = { ...current.current, reason };
    current.current = wait;
    setVisible((previous) => (previous?.id === id ? wait : previous));
  }, []);

  useLayoutEffect(
    () => () => {
      current.current = null;
      clearTimeout(timer.current);
    },
    [],
  );

  return { current, visible, begin, changeReason, finish };
}

export function PreparationLoading({
  wait,
  stopping,
  onStop,
}: {
  wait: Wait | null;
  stopping: boolean;
  onStop?: (source: HTMLDialogElement) => Promise<boolean>;
}) {
  const modal = useRef<HTMLDialogElement>(null);
  const status = useRef<HTMLParagraphElement>(null);

  useLayoutEffect(() => {
    const dialog = modal.current;
    if (!dialog) return;
    if (wait && !dialog.open) {
      dialog.showModal();
      status.current?.focus();
    } else if (!wait && dialog.open) {
      dialog.close();
    }
  }, [wait]);

  return (
    <dialog
      ref={modal}
      className="preparation-loading"
      aria-label="準備の処理中"
      onCancel={(event) => event.preventDefault()}
    >
      <span className="preparation-loading-spinner" aria-hidden="true" />
      <p role="status" tabIndex={-1} ref={status}>
        {wait?.reason}
      </p>
      {onStop && wait?.stopSource && (
        <button
          type="button"
          disabled={stopping}
          onClick={() => {
            if (wait.stopSource?.open) void onStop(wait.stopSource);
          }}
        >
          処理の停止を要求
        </button>
      )}
    </dialog>
  );
}
