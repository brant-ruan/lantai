// The small notice from 1 December to 31 January that the year in review is ready.

import { useT } from "../../i18n";

export function YearNotice(props: { year: number; onOpen: () => void; onDismiss: () => void }) {
  const ty = useT().year;
  return (
    <div className="banner banner-info year-notice" role="status">
      <span>{ty.notice(props.year)}</span>
      <div className="banner-actions">
        <button type="button" className="btn btn-secondary btn-xs" onClick={props.onOpen}>
          {ty.noticeOpen}
        </button>
        <button type="button" className="btn btn-ghost btn-xs" onClick={props.onDismiss}>
          {ty.noticeDismiss}
        </button>
      </div>
    </div>
  );
}
