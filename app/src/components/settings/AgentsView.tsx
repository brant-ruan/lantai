// Settings > Agents: which agents are scanned and pre-digested, each agent's session folders,
// and the check before a folder is added.

import { useState } from "react";
import { api } from "../../api";
import { useT } from "../../i18n";
import type {
  AgentRoot,
  AgentSource,
  CompatReason,
  FolderCheck,
  FolderSkip,
  FolderVet,
} from "../../types";
import { ConfirmModal } from "../ConfirmModal";
import { HostFoldersCard } from "./HostFoldersCard";

type AgentTexts = ReturnType<typeof useT>["agents"];

/**
 * Settings > Agents: every coding agent Lantai knows, where it keeps its
 * sessions, whether those directories exist here, and whether to scan it.
 * Each agent lists its folders: the defaults, folders the user added (each
 * checked with that agent's adapter, with a warning when it does not look like
 * its sessions), or the one an `AJ_*_ROOT` variable forces. A picked folder is
 * checked before it is saved: folders that hold credentials next to sessions,
 * Lantai's own data or a folder already read are refused; files that are not
 * this agent's sessions need confirming; an empty folder whose `projects` (or
 * similar) subfolder holds sessions offers that subfolder instead. Adding or
 * removing a folder, or leaving out the defaults, saves at once; the caller
 * rescans.
 * Agents without an adapter yet are listed but cannot be enabled. Where the
 * adapter checks versions, the badge says whether the local data's format is
 * one it reads, so a detected directory is never taken as full support.
 * Turning an agent off only stops scanning it: its stored sessions stay visible
 * (projects, notes and report anchors point at them), and the row says they are
 * no longer updated.
 */
export function AgentsView({
  sources,
  onUpdate,
  onSetFolders,
}: {
  sources: AgentSource[];
  onUpdate: (agent: string, enabled: boolean, preDigest: boolean) => void;
  onSetFolders: (
    agent: string,
    roots: string[],
    includeDefault: boolean,
  ) => Promise<void>;
}) {
  const t = useT().agents;
  const [pending, setPending] = useState<{ source: AgentSource; vet: FolderVet } | null>(
    null,
  );
  const added = (s: AgentSource) =>
    s.roots.filter((r) => r.origin === "config").map((r) => r.path);
  const save = (s: AgentSource, path: string) => {
    setPending(null);
    void onSetFolders(s.agent, [...added(s), path], s.includeDefault);
  };
  const addHostFolder = async (agent: string, path: string) => {
    const s = sources.find((item) => item.agent === agent);
    if (!s) return;
    const current = added(s);
    if (current.includes(path)) return;
    await onSetFolders(agent, [...current, path], s.includeDefault);
  };
  const addFolder = async (s: AgentSource) => {
    const start = added(s).at(-1) ?? s.roots.find((r) => r.exists)?.path ?? null;
    const picked = await api
      .chooseAgentFolder(t.chooseFolderPrompt(s.name), start)
      .catch(() => null);
    if (!picked) return;
    const vet = await api.checkAgentFolder(s.agent, picked).catch(() => null);
    if (!vet) return;
    if (vet.refusal || vet.suggestion || vet.needsConfirmation) {
      setPending({ source: s, vet });
    } else {
      save(s, picked);
    }
  };
  return (
    <>
      <div className="settings-card">
        {pending && (
          <AddFolderDialog
            vet={pending.vet}
            t={t}
            onClose={() => setPending(null)}
            onAdd={(path) => save(pending.source, path)}
          />
        )}
        {sources.map((s, i) => (
          <div
            key={s.agent}
            className={`settings-row agent-row ${i === 0 ? "clean" : ""}`}
          >
            <div className="agent-row-main">
              <div className="settings-row-title agent-row-title">
                {s.name}
                {!s.detected ? (
                  <span className="badge">{t.notFound}</span>
                ) : s.compatibility === "unsupported" ? (
                  <span className="badge badge-warn">{t.unsupported}</span>
                ) : s.compatibility === "partial" ? (
                  <span className="badge badge-warn">{t.partial}</span>
                ) : (
                  <span className="badge badge-ok">{t.detected}</span>
                )}
              </div>
              {s.envOverride && (
                <div className="agent-compat-note">{t.envOverride(s.envOverride)}</div>
              )}
              {s.roots.map((r) => (
                <RootLine
                  key={`${r.origin}:${r.path}`}
                  root={r}
                  t={t}
                  onRemove={() =>
                    void onSetFolders(
                      s.agent,
                      added(s).filter((p) => p !== r.path),
                      s.includeDefault,
                    )
                  }
                />
              ))}
              <div className="agent-folder-actions">
                <button
                  type="button"
                  className="btn btn-secondary btn-xs"
                  onClick={() => void addFolder(s)}
                >
                  {t.addFolder}
                </button>
                {(added(s).length > 0 || !s.includeDefault) && (
                  <label className="toggle-row">
                    <input
                      type="checkbox"
                      checked={s.includeDefault}
                      onChange={(e) =>
                        void onSetFolders(s.agent, added(s), e.target.checked)
                      }
                    />
                    <span>{t.includeDefault}</span>
                  </label>
                )}
              </div>
              {s.versions.length > 0 && (
                <div className="agent-versions">
                  {t.versions}: {s.versions.join(", ")}
                </div>
              )}
              {s.storedSessions > 0 &&
                (!s.enabled ? (
                  <div className="agent-stored frozen">
                    {t.storedFrozen(s.storedSessions)}
                  </div>
                ) : (
                  <div className="agent-stored">{t.stored(s.storedSessions)}</div>
                ))}
              {s.compatReason && (
                <div className="agent-compat-note">
                  {reasonText(t, s.compatReason)}
                </div>
              )}
            </div>
            <label className="toggle-row">
              <input
                type="checkbox"
                checked={s.enabled}
                onChange={(e) =>
                  onUpdate(
                    s.agent,
                    e.target.checked,
                    e.target.checked && s.preDigest,
                  )
                }
              />
              <span>{t.enabled}</span>
            </label>
          </div>
        ))}
      </div>
      <HostFoldersCard
        sources={sources}
        onAddFolder={addHostFolder}
        verdictText={verdictText}
      />
    </>
  );
}

/** One folder: its path, where it comes from, and for added folders what they hold. */
function RootLine({
  root,
  t,
  onRemove,
}: {
  root: AgentRoot;
  t: AgentTexts;
  onRemove: () => void;
}) {
  const origin =
    root.origin === "env"
      ? t.originEnv
      : root.origin === "config"
        ? t.originConfig
        : t.originDefault;
  const missing = !root.exists && !root.check;
  return (
    <div className="agent-root-line">
      <div className="agent-root-head">
        <span
          className={`agent-root ${missing ? "missing" : ""} ${root.read ? "" : "unread"}`}
          title={root.exists ? t.dirExists : t.dirMissing}
        >
          {root.path}
        </span>
        <span className="agent-root-origin">
          {root.skip ? `${origin} · ${skipText(t, root.skip, root.holds)}` : origin}
        </span>
        {root.origin === "config" && (
          <button
            type="button"
            className="btn btn-ghost btn-xs agent-root-remove"
            onClick={onRemove}
            title={t.removeFolder}
            aria-label={t.removeFolder}
          >
            ×
          </button>
        )}
      </div>
      {root.check && <CheckLine check={root.check} t={t} />}
    </div>
  );
}

/** Asks before adding a picked folder: refused, needing confirmation, or with a better subfolder. */
function AddFolderDialog({
  vet,
  t,
  onClose,
  onAdd,
}: {
  vet: FolderVet;
  t: AgentTexts;
  onClose: () => void;
  onAdd: (path: string) => void;
}) {
  const tc = useT().common;
  if (vet.refusal) {
    return (
      <ConfirmModal
        title={t.refusedTitle}
        onClose={onClose}
        actions={
          <button type="button" className="btn btn-secondary btn-sm" onClick={onClose}>
            {tc.close}
          </button>
        }
      >
        <p className="agent-dialog-path">{vet.path}</p>
        <p>{refusalText(t, vet.refusal, vet.holds)}</p>
      </ConfirmModal>
    );
  }
  const suggestion = vet.suggestion;
  return (
    <ConfirmModal
      title={suggestion ? t.suggestTitle : t.confirmTitle}
      onClose={onClose}
      actions={
        <>
          <button type="button" className="btn btn-ghost btn-sm" onClick={onClose}>
            {tc.cancel}
          </button>
          <button
            type="button"
            className={`btn btn-sm ${suggestion ? "btn-secondary" : "btn-primary"}`}
            onClick={() => onAdd(vet.path)}
          >
            {suggestion ? t.addChosen : t.addAnyway}
          </button>
          {suggestion && (
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => onAdd(suggestion)}
            >
              {t.addSuggested}
            </button>
          )}
        </>
      }
    >
      <p className="agent-dialog-path">{vet.path}</p>
      {vet.check && <p>{verdictText(t, vet.check)}</p>}
      {suggestion && <p>{t.suggestBody(suggestion, vet.suggestionSessions)}</p>}
    </ConfirmModal>
  );
}

function verdictText(t: AgentTexts, check: FolderCheck): string {
  switch (check.verdict) {
    case "ok":
      return t.folderOk(check.sessions);
    case "missing":
      return t.folderMissing;
    case "noSessions":
      return t.folderNoSessions;
    case "unrecognized":
      return t.folderUnrecognized;
    case "unsupported":
      return t.folderUnsupported;
  }
}

function refusalText(
  t: AgentTexts,
  refusal: NonNullable<FolderVet["refusal"]>,
  holds: string | null,
): string {
  switch (refusal) {
    case "alreadyRead":
      return t.refusedAlreadyRead;
    case "lantaiData":
      return t.refusedLantaiData;
    case "holdsAgentFolder":
      return t.refusedHoldsAgentFolder(holds ?? "");
  }
}

function skipText(t: AgentTexts, skip: FolderSkip, holds: string | null): string {
  switch (skip) {
    case "overridden":
      return t.skipOverridden;
    case "excluded":
      return t.skipExcluded;
    case "alreadyRead":
      return t.skipAlreadyRead;
    case "lantaiData":
      return t.skipLantaiData;
    case "holdsAgentFolder":
      return t.skipHoldsAgentFolder(holds ?? "");
  }
}

function CheckLine({ check, t }: { check: FolderCheck; t: AgentTexts }) {
  const warn = check.verdict !== "ok";
  const details = [
    check.versions.length > 0 ? `${t.versions}: ${check.versions.join(", ")}` : null,
    check.compatReason ? reasonText(t, check.compatReason) : null,
  ].filter(Boolean);
  if (!warn && details.length === 0) {
    return null;
  }
  const parts = warn ? [verdictText(t, check), ...details] : details;
  return (
    <div className={warn ? "agent-compat-note" : "agent-versions"}>
      {parts.join(" · ")}
    </div>
  );
}

function reasonText(t: AgentTexts, r: CompatReason): string {
  switch (r.kind) {
    case "newerFormat":
      return t.newerFormat;
    case "sessionsInNewerFormat":
      return t.sessionsInNewerFormat(r.count);
    case "untestedVersions":
      return t.untestedVersions(r.versions.join(", "));
    case "unrecognizedLayout":
      return t.unrecognizedLayout;
    case "probeFailed":
      return t.probeFailed(r.message);
  }
}
