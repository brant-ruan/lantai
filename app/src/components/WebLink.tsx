// A link to a web page written in a note or a session, opened in the system browser. Only plain
// http(s) addresses qualify (the back end checks again), so nothing else can be opened this way.
import type { ReactNode } from "react";
import { api } from "../api";

const WEB_LINK_RE = /^https?:\/\/\S+$/;

/** Whether `url` is a plain http or https address without whitespace. */
export function isWebLink(url: string | undefined | null): url is string {
  return typeof url === "string" && WEB_LINK_RE.test(url);
}

export function WebLink({
  href,
  className,
  children,
}: {
  href: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <a
      href={href}
      className={className}
      title={href}
      onClick={(e) => {
        e.preventDefault();
        void api.openWebLink(href);
      }}
    >
      {children}
    </a>
  );
}
