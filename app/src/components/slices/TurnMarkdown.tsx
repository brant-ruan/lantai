// An agent's message from a session, rendered as GitHub-flavoured Markdown or shown as source,
// and the drawer switch between the two. Session text is untrusted: raw HTML stays text, web
// links open in the system browser, other links are plain text, and images are never loaded
// (their alt text and address show instead).
import { memo, useState } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { api } from "../../api";
import { useT } from "../../i18n";
import { readChoice, storeItem } from "../../storage";

export type TurnView = "preview" | "raw";

const KEY = "lantai.drawer.turnView";
const VIEWS: readonly TurnView[] = ["preview", "raw"];
const WEB_LINK_RE = /^https?:\/\/\S+$/;

const components: Components = {
  a: ({ href, children }) =>
    href && WEB_LINK_RE.test(href) ? (
      <a
        href={href}
        title={href}
        onClick={(e) => {
          e.preventDefault();
          void api.openWebLink(href);
        }}
      >
        {children}
      </a>
    ) : (
      <span className="turn-md-link">{children}</span>
    ),
  img: ({ src, alt }) => (
    <span className="turn-md-image">
      [{alt || "image"}]{typeof src === "string" && WEB_LINK_RE.test(src) ? ` ${src}` : ""}
    </span>
  ),
};

const plugins = [remarkGfm];

/** The view chosen on this machine; preview until changed. */
export function useTurnView(): [TurnView, (v: TurnView) => void] {
  const [view, setView] = useState<TurnView>(() => readChoice(KEY, VIEWS, "preview"));
  const choose = (v: TurnView) => {
    setView(v);
    storeItem(KEY, v);
  };
  return [view, choose];
}

export function TurnViewPills({
  value,
  onChange,
}: {
  value: TurnView;
  onChange: (v: TurnView) => void;
}) {
  const td = useT().drawer;
  return (
    <div className="pill-group" role="radiogroup" aria-label={td.viewTitle}>
      {VIEWS.map((v) => (
        <button
          key={v}
          type="button"
          role="radio"
          className={`pill ${value === v ? "active" : ""}`}
          aria-checked={value === v}
          onClick={() => onChange(v)}
        >
          {td.views[v]}
        </button>
      ))}
    </div>
  );
}

/** Memoized: the drawer re-renders on every keystroke in its note field, and parsing every
 * message of a long session each time would make typing lag. */
export const TurnMarkdown = memo(function TurnMarkdown({
  text,
  view,
}: {
  text: string;
  view: TurnView;
}) {
  if (view === "raw") return <div className="turn-raw">{text}</div>;
  return (
    <div className="turn-md">
      <Markdown remarkPlugins={plugins} components={components}>
        {text}
      </Markdown>
    </div>
  );
});
