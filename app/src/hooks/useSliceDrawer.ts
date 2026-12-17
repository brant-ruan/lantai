// The slice detail drawer: which slice is open, its loaded detail, and the highlighted turn.

import { useCallback, useRef, useState } from "react";
import { api } from "../api";
import type { SharedSource, SliceDetail } from "../types";

export interface DrawerPosition {
  scrollTop: number;
  noteDraft: string;
}

interface Visit {
  detail: SliceDetail;
  highlightTurn: number | null;
  position: DrawerPosition;
}

export function useSliceDrawer(runAction: (fn: () => Promise<void>) => Promise<void>) {
  const [sliceId, setSliceId] = useState<number | null>(null);
  const [detail, setDetail] = useState<SliceDetail | null>(null);
  const [loading, setLoading] = useState(false);
  const [highlightTurn, setHighlightTurn] = useState<number | null>(null);
  const [history, setHistory] = useState<Visit[]>([]);
  const [restore, setRestore] = useState<DrawerPosition | null>(null);
  const [sourceError, setSourceError] = useState(false);
  // Monotonic request id: a slower response for a previous slice must not overwrite the current one.
  const reqRef = useRef(0);
  const sliceIdRef = useRef(sliceId);
  sliceIdRef.current = sliceId;

  const open = useCallback(
    async (id: number, turnIndex?: number) => {
      const req = ++reqRef.current;
      setHistory([]);
      setRestore(null);
      setSourceError(false);
      setSliceId(id);
      setHighlightTurn(turnIndex ?? null);
      setDetail((prev) => (prev?.slice.id === id ? prev : null));
      setLoading(true);
      await runAction(async () => {
        const d = await api.sliceDetail(id);
        if (req === reqRef.current) setDetail(d);
      });
      if (req === reqRef.current) setLoading(false);
    },
    [runAction],
  );

  // Keep the current page mounted until the destination is confirmed. An old
  // slice ID can resolve to another session after a reslice.
  const follow = async (source: SharedSource, index: number, position: DrawerPosition) => {
    if (!detail) return;
    const req = ++reqRef.current;
    setSourceError(false);
    try {
      const target = await api.sliceDetail(source.sliceId);
      if (req !== reqRef.current) return;
      if (target.slice.sessionId !== source.sessionId ||
          !target.turns.some((turn) => turn.turnIndex === index)) {
        setSourceError(true);
        return;
      }
      setHistory((prev) => [...prev, { detail, highlightTurn, position }]);
      setRestore(null);
      setSliceId(target.slice.id);
      setDetail(target);
      setHighlightTurn(index);
    } catch {
      if (req === reqRef.current) setSourceError(true);
    }
  };

  const back = () => {
    const previous = history.at(-1);
    if (!previous) return;
    const req = ++reqRef.current;
    const id = previous.detail.slice.id;
    setSourceError(false);
    setHistory(history.slice(0, -1));
    setSliceId(id);
    setDetail(previous.detail);
    setHighlightTurn(previous.highlightTurn);
    setRestore(previous.position);
    // Show the snapshot at once, then refresh it: the source may have changed meanwhile
    // (its project, for example). The reading position and draft note stay.
    void api.sliceDetail(id).then(
      (fresh) => {
        if (req === reqRef.current && fresh.slice.sessionId === previous.detail.slice.sessionId) {
          setDetail(fresh);
        }
      },
      () => {},
    );
  };

  const jumpToTurn = (index: number) => {
    setRestore(null);
    setHighlightTurn(index);
  };

  const refreshIfOpen = useCallback(async () => {
    const id = sliceIdRef.current;
    if (id === null) return;
    const req = reqRef.current;
    const d = await api.sliceDetail(id);
    if (req === reqRef.current) setDetail(d);
  }, []);

  const close = useCallback(() => {
    reqRef.current += 1;
    setLoading(false);
    setHistory([]);
    setRestore(null);
    setSourceError(false);
    setSliceId(null);
    setDetail(null);
    setHighlightTurn(null);
  }, []);

  return {
    sliceId, detail, loading, highlightTurn, jumpToTurn, open, refreshIfOpen, close,
    follow, back: history.length ? back : undefined, restore, sourceError,
  };
}
