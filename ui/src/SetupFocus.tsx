import { createContext, useContext, useEffect, useRef, useState } from "react";
import type { Dispatch, SetStateAction, ReactNode } from "react";
import type { PlaySetupIssue } from "./application.js";
export const SetupFocusContext = createContext<PlaySetupIssue | null>(null);
export const SetupFocusUpdateContext = createContext<
  Dispatch<SetStateAction<PlaySetupIssue | null>>
>(() => {});
export function SetupFocusProvider({ children }: { children: ReactNode }) {
  const [selected, setSelected] = useState<PlaySetupIssue | null>(null);
  return (
    <SetupFocusUpdateContext.Provider value={setSelected}>
      <SetupFocusContext.Provider value={selected}>
        {children}
      </SetupFocusContext.Provider>
    </SetupFocusUpdateContext.Provider>
  );
}
export function SetupAnchor({
  code,
  id,
  children,
}: {
  code: string | string[];
  id?: string | null;
  children: ReactNode;
}) {
  const selected = useContext(SetupFocusContext);
  const active =
    !!selected &&
    (Array.isArray(code)
      ? code.includes(selected.code)
      : code === selected.code) &&
    (id ?? null) === (selected.targetId ?? null);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!active || !ref.current) return;
    // Let the old modal finish restoring focus before moving to its destination.
    const frame = requestAnimationFrame(() => {
      const element = ref.current;
      if (!element) return;
      element.scrollIntoView({ block: "center" });
      const control = element.querySelector<HTMLElement>(
        "button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled)",
      );
      (control ?? element).focus({ preventScroll: true });
    });
    return () => cancelAnimationFrame(frame);
  }, [active, selected]);
  return (
    <div
      ref={ref}
      tabIndex={-1}
      className={`setup-anchor${active ? " setup-attention" : ""}`}
    >
      {active && (
        <p className="setup-attention-label" role="status">
          ここを確認してください
        </p>
      )}
      {children}
    </div>
  );
}

export function retainSetupFocus(
  selected: PlaySetupIssue | null,
  issues: PlaySetupIssue[],
) {
  return selected &&
    issues.some(
      (issue) =>
        issue.code === selected.code &&
        issue.target === selected.target &&
        (issue.targetId ?? null) === (selected.targetId ?? null),
    )
    ? selected
    : null;
}
