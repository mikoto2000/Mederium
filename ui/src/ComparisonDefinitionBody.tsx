import { useLayoutEffect, useRef, useState } from "react";

const definitionLimit = 1024 * 1024;
const utf8 = new TextEncoder();
const historyUnits = 4 * 1024 * 1024;
const historySteps = 100;

function displayText(markdown: string) {
  return markdown.replace(/\r\n?/g, "\n");
}

// A textarea represents CRLF with one code unit. The draft keeps both.
function draftOffset(text: string, offset: number) {
  let raw = 0;
  for (let display = 0; display < offset; display++, raw++) {
    if (text[raw] === "\r" && text[raw + 1] === "\n") raw++;
  }
  return raw;
}

function selection(field: HTMLTextAreaElement) {
  return {
    start: field.selectionStart,
    end: field.selectionEnd,
    direction: field.selectionDirection,
  };
}
type Selection = ReturnType<typeof selection>;

function difference(before: string, after: string) {
  let start = 0;
  const commonLength = Math.min(before.length, after.length);
  while (start < commonLength && before[start] === after[start]) start++;
  let oldEnd = before.length;
  let newEnd = after.length;
  while (
    oldEnd > start &&
    newEnd > start &&
    before[oldEnd - 1] === after[newEnd - 1]
  ) {
    oldEnd--;
    newEnd--;
  }
  return {
    start,
    removed: before.slice(start, oldEnd),
    inserted: after.slice(start, newEnd),
  };
}

function replaceSelection(markdown: string, range: Selection, text: string) {
  const start = draftOffset(markdown, range.start);
  const end = draftOffset(markdown, range.end);
  return markdown.slice(0, start) + text + markdown.slice(end);
}

function editDisplay(markdown: string, display: string, next: string) {
  const { start, removed, inserted } = difference(display, next);
  const rawStart = draftOffset(markdown, start);
  const rawEnd = draftOffset(markdown, start + removed.length);
  const edited =
    markdown.slice(0, rawStart) + inserted + markdown.slice(rawEnd);
  return displayText(edited) === next ? edited : next;
}

type Edit = ReturnType<typeof difference> & {
  before: Selection;
  after: Selection;
};
function emptyHistory(markdown: string) {
  return { markdown, edits: [] as Edit[], cursor: 0 };
}

export function ComparisonDefinitionBody({
  title,
  markdown,
  change,
}: {
  title: string;
  markdown: string;
  change(markdown: string): void;
}) {
  const editor = useRef<HTMLTextAreaElement>(null);
  const history = useRef(emptyHistory(markdown));
  const compositionSelection = useRef<Selection | null>(null);
  const [preedit, setPreedit] = useState<string | null>(null);
  const beforeInput = useRef<Selection | null>(null);
  const restoreSelection = useRef<Selection | null>(null);
  const display = displayText(markdown);
  const valid = !/[\ud800-\udfff]/u.test(markdown);
  const bytes = valid ? utf8.encode(markdown).byteLength : null;

  function update(next: string, target?: Selection) {
    history.current.markdown = next;
    restoreSelection.current = target ?? null;
    change(next);
  }

  function record(
    next: string,
    before: Selection,
    after: Selection,
    restore = false,
  ) {
    const draft = history.current;
    if (next === draft.markdown) return;
    draft.edits.splice(draft.cursor);
    draft.edits.push({ ...difference(draft.markdown, next), before, after });

    // Keep deltas instead of a megabyte-sized snapshot for each keystroke.
    let units = draft.edits.reduce(
      (sum, edit) => sum + edit.removed.length + edit.inserted.length,
      0,
    );
    while (
      draft.edits.length > 1 &&
      (draft.edits.length > historySteps || units > historyUnits)
    ) {
      const oldest = draft.edits.shift()!;
      units -= oldest.removed.length + oldest.inserted.length;
    }
    draft.cursor = draft.edits.length;
    update(next, restore ? after : undefined);
  }

  function replay(redo: boolean) {
    const draft = history.current;
    const edit = draft.edits[redo ? draft.cursor : draft.cursor - 1];
    if (!edit) return;
    const [remove, insert] = redo
      ? [edit.removed, edit.inserted]
      : [edit.inserted, edit.removed];
    const next =
      draft.markdown.slice(0, edit.start) +
      insert +
      draft.markdown.slice(edit.start + remove.length);
    draft.cursor += redo ? 1 : -1;
    update(next, redo ? edit.after : edit.before);
  }

  useLayoutEffect(() => {
    const field = editor.current;
    if (!field) return;
    // A bulk catalog copy supplies a new draft outside this editor.
    if (history.current.markdown !== markdown) {
      history.current = emptyHistory(markdown);
      if (compositionSelection.current) {
        compositionSelection.current = null;
        setPreedit(null);
      }
      beforeInput.current = null;
      restoreSelection.current = null;
    }
    const target = restoreSelection.current;
    if (target) {
      field.setSelectionRange(target.start, target.end, target.direction);
      restoreSelection.current = null;
    }
    function beforeNativeInput(event: InputEvent) {
      if (compositionSelection.current) return;
      if (
        event.inputType === "historyUndo" ||
        event.inputType === "historyRedo"
      ) {
        event.preventDefault();
        if (event.defaultPrevented) replay(event.inputType === "historyRedo");
      } else if (editor.current) {
        beforeInput.current = selection(editor.current);
      }
    }
    field.addEventListener("beforeinput", beforeNativeInput);
    return () => field.removeEventListener("beforeinput", beforeNativeInput);
  });

  return (
    <label>
      {title} の本文
      <textarea
        value={preedit ?? display}
        ref={editor}
        aria-invalid={bytes === null || bytes > definitionLimit}
        onKeyDown={(event) => {
          if (
            !(event.ctrlKey || event.metaKey) ||
            event.altKey ||
            event.nativeEvent.isComposing ||
            compositionSelection.current
          )
            return;
          const key = event.key.toLowerCase();
          if (key !== "z" && key !== "y") return;
          event.preventDefault();
          replay(key === "y" || event.shiftKey);
        }}
        onCompositionStart={(event) => {
          compositionSelection.current = selection(event.currentTarget);
          setPreedit(event.currentTarget.value);
        }}
        onCompositionEnd={(event) => {
          const before = compositionSelection.current;
          if (!before) return;
          compositionSelection.current = null;
          beforeInput.current = null;
          setPreedit(null);

          // Intermediate IME candidates only belong to the textarea. Commit once.
          if (!event.data) {
            restoreSelection.current = before;
            return;
          }
          const field = event.currentTarget;
          const inserted = replaceSelection(markdown, before, event.data);
          const next =
            displayText(inserted) === field.value
              ? inserted
              : editDisplay(markdown, display, field.value);
          record(next, before, selection(field), true);
        }}
        onChange={(event) => {
          const field = event.currentTarget;
          if (compositionSelection.current) {
            setPreedit(field.value);
            return;
          }
          const after = selection(field);
          const before = beforeInput.current ?? after;
          beforeInput.current = null;
          const input = event.nativeEvent as InputEvent;
          if (
            input.inputType === "historyUndo" ||
            input.inputType === "historyRedo"
          ) {
            replay(input.inputType === "historyRedo");
          } else if (field.value !== display) {
            record(editDisplay(markdown, display, field.value), before, after);
          }
        }}
        onPaste={(event) => {
          if (!event.clipboardData.types.includes("text/plain")) return;
          event.preventDefault();
          beforeInput.current = null;
          const field = event.currentTarget;
          const before = selection(field);
          const pasted = event.clipboardData.getData("text/plain");
          const start = draftOffset(markdown, before.start);
          const end = draftOffset(markdown, before.end);
          const next = markdown.slice(0, start) + pasted + markdown.slice(end);
          const cursor = displayText(
            next.slice(0, start + pasted.length),
          ).length;
          if (next === markdown) {
            field.setSelectionRange(cursor, cursor);
          } else {
            record(
              next,
              before,
              { start: cursor, end: cursor, direction: "none" },
              true,
            );
          }
        }}
      />
      <small>
        {bytes === null
          ? "本文に無効な Unicode が含まれています。"
          : `${bytes.toLocaleString()} / ${definitionLimit.toLocaleString()} UTF-8 バイト`}
        {bytes !== null && bytes > definitionLimit && "（上限超過）"}
      </small>
    </label>
  );
}
