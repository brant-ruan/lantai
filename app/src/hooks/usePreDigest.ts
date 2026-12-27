// Optional background pre-generation of slice digests while the daily view is idle, plus
// the agent source settings that decide which agents take part.

import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../api";
import { useT } from "../i18n";
import type { AgentSource, AgentSwitch, DayWorkbench, PreDigestCandidate } from "../types";
import { errorText } from "../errors";

export interface PreDigestInputs {
  /** Whether pre-digesting may run now (daily view shown, no modal, nothing else busy). */
  allowed: boolean;
  inspectAgents: boolean;
  workbench: DayWorkbench | null;
  engine: string;
  refreshDailyView: (date: string) => Promise<void>;
  runAction: (fn: () => Promise<void>) => Promise<void>;
}

export function usePreDigest({ allowed, inspectAgents, workbench, engine, refreshDailyView, runAction }: PreDigestInputs) {
  const t = useT().preDigest;
  const [switches, setSwitches] = useState<AgentSwitch[]>([]);
  const request = useRef(0);
  const [agentSources, setAgentSources] = useState<AgentSource[]>([]);
  // Set when a background digest fails; cleared when agent settings change.
  const [paused, setPaused] = useState(false);
  const [idleStatus, setIdleStatus] = useState<string | null>(null);
  // Also set while the user digests a slice from the drawer, so the two never overlap.
  const [digesting, setDigesting] = useState(false);
  const agents = useMemo(
    () => new Set(switches.filter((a) => a.preDigest).map((a) => a.agent)),
    [switches],
  );

  // Keep search and idle settings current after a scan. Only the Agents tab
  // needs version probes and folder checks.
  const [scanRevision, setScanRevision] = useState(0);
  useEffect(() => {
    const id = ++request.current;
    void runAction(async () => {
      if (inspectAgents) {
        const sources = await api.agentSources();
        if (id !== request.current) return;
        setAgentSources(sources);
        setSwitches(sources);
      } else {
        const result = await api.agentSwitches();
        if (id === request.current) setSwitches(result);
      }
    });
  }, [inspectAgents, scanRevision, runAction]);

  // Only wake the view while eligible live slices are waiting to go quiet.
  const [tick, setTick] = useState(0);

  // The day's slices that still need a digest, judged by the backend as generating would judge
  // them for the model pre-digest uses (an outdated digest counts as none). Fetched again
  // whenever the day's view is refreshed.
  const [pendingSlices, setPendingSlices] = useState<{
    date: string;
    slices: PreDigestCandidate[];
  } | null>(null);
  useEffect(() => {
    setPendingSlices(null);
    if (!allowed || paused || agents.size === 0 || !workbench) return;
    let stale = false;
    const date = workbench.date;
    api
      .predigestCandidates(date, engine || null)
      .then((slices) => !stale && setPendingSlices({ date, slices }))
      .catch(() => !stale && setPendingSlices(null));
    return () => {
      stale = true;
    };
  }, [allowed, paused, agents, workbench, engine]);

  useEffect(() => {
    if (agents.size === 0 || paused || !allowed || digesting || !workbench) return;
    if (pendingSlices?.date !== workbench.date) return;
    // Slices whose session may still be growing are left for later: a digest made now
    // would be outdated by the next turn.
    const quietMs = workbench.quietMinutes * 60_000;
    const candidates = pendingSlices.slices.filter((s) => agents.has(s.agent));
    const now = Date.now();
    const pending = candidates.find((s) => now - Date.parse(s.endedAt) >= quietMs);
    if (!pending) {
      setIdleStatus(
        candidates.length > 0
          ? t.waiting(candidates.length)
          : t.allCached,
      );
      if (candidates.length === 0) return;
      const retry = window.setTimeout(() => setTick((n) => n + 1), 60_000);
      return () => window.clearTimeout(retry);
    }
    const timer = window.setTimeout(() => {
      void (async () => {
        setDigesting(true);
        setIdleStatus(t.running(pending.sliceId));
        try {
          await api.digestSliceNow(pending.sliceId, engine || null, "background");
          await refreshDailyView(workbench.date);
          setIdleStatus(t.cached(pending.sliceId));
        } catch (err) {
          setIdleStatus(t.paused(errorText(err)));
          setPaused(true);
        } finally {
          setDigesting(false);
        }
      })();
    }, 2500);
    return () => window.clearTimeout(timer);
  }, [agents, paused, allowed, digesting, workbench, pendingSlices, engine, refreshDailyView, tick, t]);

  /** Apply new agent settings; a paused pre-digest gets another chance. */
  const updateSwitches = (next: AgentSwitch[]) => {
    request.current += 1;
    setSwitches(next);
    setAgentSources((sources) => sources.map((source) => ({
      ...source, ...next.find((s) => s.agent === source.agent),
    })));
    setPaused(false);
    if (!next.some((a) => a.preDigest)) setIdleStatus(null);
  };

  return {
    switches,
    agentSources,
    updateSwitches,
    updateAgentSources: (next: AgentSource[]) => {
      updateSwitches(next);
      setAgentSources(next);
    },
    /** Show fresh counts (after a scan) without touching the settings or a pause. */
    afterScan: () => setScanRevision((r) => r + 1),
    idleStatus,
    digesting,
    setDigesting,
  };
}
