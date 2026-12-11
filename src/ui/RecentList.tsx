import { X } from "lucide-react";
import { removeRecent, when, type Recent } from "../store/recent";
import { useT } from "../store/lang";
import { listNav } from "./listNav";

/**
 * Danh sách file mở gần đây (Trang chủ, màn hình trống PDF / Soát văn bản). Mỗi hàng: nút mở (Enter / Space / bấm) +
 * nút bỏ khỏi danh sách. ↑/↓/Home/End chuyển hàng, Delete bỏ hàng đang chọn.
 */
export function RecentList({ items, onOpen }: { items: Recent[]; onOpen: (path: string) => void }) {
  const tr = useT();
  return (
    <div className="recent-list" onKeyDown={(e) => listNav(e, { row: ".recent-open" })}>
      {items.map((r) => (
        <div key={r.path} className="recent-row">
          <button className="recent-open" title={r.path} onClick={() => onOpen(r.path)}
            onKeyDown={(e) => { if (e.key === "Delete") { e.preventDefault(); removeRecent(r.path); } }}>
            <span className={`ftag ${r.kind}`}>{r.kind === "pdf" ? "PDF" : "DOCX"}</span>
            <span className="recent-name">{r.name}</span>
            <span className="recent-dir">{r.path.slice(0, r.path.length - r.name.length - 1)}</span>
            <span className="recent-when">{when(r.ts, tr)}</span>
          </button>
          <button className="icon-btn" title={tr("home.removeRecent")} aria-label={tr("home.removeRecent")}
            onClick={() => removeRecent(r.path)}><X /></button>
        </div>
      ))}
    </div>
  );
}
