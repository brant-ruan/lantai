// Neutral glyphs keep mixed rows aligned without assigning a project emoji.
import { useT } from "../../i18n";

export function SmileIcon() {
  return (
    <svg
      width="1.2em"
      height="1.2em"
      viewBox="0 0 24 24"
      fill="none"
      aria-hidden="true"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
    >
      <circle cx="12" cy="12" r="9" />
      <path d="M9 10h.1M15 10h.1M8.5 14q3.5 4.5 7 0" />
    </svg>
  );
}

export function TreeIcon({
  icon,
  folder,
  onClick,
}: {
  icon: string | null;
  folder?: boolean;
  onClick: () => void;
}) {
  const t = useT().tree;
  return (
    <button
      type="button"
      className="tree-icon"
      onClick={onClick}
      title={icon ? t.icon : t.chooseIcon}
    >
      {icon ?? (
        <svg
          width="17"
          height="17"
          viewBox="0 0 20 20"
          aria-hidden="true"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinejoin="round"
        >
          {folder ? (
            <path d="M2 5a1.5 1.5 0 0 1 1.5-1.5h4l2 2h7A1.5 1.5 0 0 1 18 7v8a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 2 15Z" />
          ) : (
            <path d="M5 2.5h6l4 4v11H5zM11 2.5v4h4M7.5 10h5M7.5 13h4" />
          )}
        </svg>
      )}
    </button>
  );
}
