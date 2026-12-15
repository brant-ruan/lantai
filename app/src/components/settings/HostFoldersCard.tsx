// Settings > Agents: on-demand discovery of known third-party host session folders (e.g. Orca).

import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../api";
import { errorText } from "../../errors";
import { useT } from "../../i18n";
import type { AgentSource, DiscoveredHostFolder, FolderCheck } from "../../types";
import { InfoTip } from "../InfoTip";

type AgentTexts = ReturnType<typeof useT>["agents"];

/**
 * Known third-party app / agent IDE folders on this Mac. Discovery runs only when asked,
 * checks each existing folder read-only with its agent's adapter, and adds chosen folders
 * without toggling the agent's enabled switch.
 */
export function HostFoldersCard({
  sources,
  onAddFolder,
  verdictText,
}: {
  sources: AgentSource[];
  onAddFolder: (agent: string, path: string) => Promise<void>;
  verdictText: (t: AgentTexts, check: FolderCheck) => string;
}) {
  const t = useT().agents;
  const [folders, setFolders] = useState<DiscoveredHostFolder[] | null>(null);
  const [finding, setFinding] = useState(false);
  const [addingKey, setAddingKey] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const hasSearched = useRef(false);

  const find = useCallback(async () => {
    hasSearched.current = true;
    setFinding(true);
    setError(null);
    try {
      setFolders(await api.findHostFolders());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setFinding(false);
    }
  }, []);

  // After the user has searched once, keep added/enabled state in sync with changes above.
  useEffect(() => {
    if (hasSearched.current) {
      void find();
    }
  }, [sources, find]);

  const add = async (item: DiscoveredHostFolder) => {
    const key = `${item.agent}:${item.path}`;
    setAddingKey(key);
    try {
      await onAddFolder(item.agent, item.path);
    } finally {
      setAddingKey(null);
    }
  };

  return (
    <div className="settings-card">
      <div className="settings-card-head">
        <h3 className="title-with-tip">
          {t.hostFolders}
          <InfoTip>{t.hostFoldersTip}</InfoTip>
        </h3>
        <button
          type="button"
          className="btn btn-secondary btn-xs"
          disabled={finding}
          onClick={() => void find()}
        >
          {finding
            ? t.findingHostFolders
            : folders
              ? t.findHostFoldersAgain
              : t.findHostFolders}
        </button>
      </div>
      {error && <div className="warning-list">{error}</div>}
      {!folders && <div className="muted-line">{t.hostFoldersIntro}</div>}
      {folders && folders.length === 0 && (
        <div className="muted-line">{t.noHostFoldersFound}</div>
      )}
      {folders && folders.length > 0 && (
        <div className="settings-list">
          {folders.map((f) => {
            const key = `${f.agent}:${f.path}`;
            const warn =
              f.check.verdict === "unrecognized" || f.check.verdict === "unsupported";
            const showVerdict = !f.alreadyAdded || warn;
            const summary =
              f.check.verdict === "ok"
                ? t.folderOk(f.check.sessions)
                : verdictText(t, f.check);
            return (
              <div key={key} className="settings-item-row">
                <div className="settings-item-main">
                  <div className="slice-title-line">
                    <strong>{f.host}</strong>
                    <span className="badge">{f.agentName}</span>
                    {showVerdict && (
                      <span className={`badge ${warn ? "badge-warn" : ""}`}>
                        {summary}
                      </span>
                    )}
                    {f.alreadyAdded && (
                      <span className="badge badge-ok">{t.hostFolderAdded}</span>
                    )}
                  </div>
                  <div className="muted-line local-tool-path">
                    {f.path}
                    {!f.agentEnabled && ` · ${t.hostFolderAgentOff(f.agentName)}`}
                  </div>
                </div>
                {!f.alreadyAdded && (
                  <div className="settings-item-actions">
                    <button
                      type="button"
                      className="btn btn-primary btn-xs"
                      disabled={finding || addingKey !== null}
                      onClick={() => void add(f)}
                    >
                      {t.addHostFolder}
                    </button>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
