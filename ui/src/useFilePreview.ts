import { useEffect, useRef, useState } from "react";

export function useFilePreview<T extends { id: string }>(
  cancel: (id: string) => Promise<void>,
) {
  const [preview, setPreview] = useState<T | null>(null);
  const current = useRef<string | null>(null);
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      if (current.current) void cancel(current.current).catch(() => {});
      current.current = null;
    };
  }, [cancel]);

  function update(value: T | null, cancelPrevious = true) {
    if (cancelPrevious && current.current && current.current !== value?.id) {
      void cancel(current.current).catch(() => {});
    }
    if (!mounted.current) {
      if (value) void cancel(value.id).catch(() => {});
      return;
    }
    current.current = value?.id ?? null;
    setPreview(value);
  }
  return { preview, update };
}
