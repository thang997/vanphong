import { useEffect, useSyncExternalStore } from "react";
import { Modal } from "./Modal";
import { useT, type TKey } from "../store/lang";

/**
 * Bảng phím tắt của Văn Phòng — mở bằng F1 ở mọi trang, hoặc xem trong Cài đặt → Phím tắt.
 * Thêm phím tắt mới ở đâu thì ghi vào đây (khoá locale `keys.*`).
 */
type Row = { keys: string; label: TKey };
export const SHORTCUT_GROUPS: { title: TKey; items: Row[] }[] = [
  {
    title: "keys.gGeneral",
    items: [
      { keys: "F1", label: "keys.thisSheet" },
      { keys: "Ctrl+O", label: "keys.openFile" },
      { keys: "Enter", label: "keys.openRow" },
      { keys: "Esc", label: "keys.closeDialog" },
    ],
  },
  {
    title: "keys.gPdf",
    items: [
      { keys: "Ctrl+F", label: "keys.pdfFind" },
      { keys: "Enter · Shift+Enter", label: "keys.pdfFindNext" },
      { keys: "Ctrl+P", label: "keys.pdfPrint" },
      { keys: "Ctrl + / Ctrl −", label: "keys.pdfZoom" },
      { keys: "Ctrl+0", label: "keys.pdfZoomReset" },
      { keys: "Ctrl+{wheel}", label: "keys.pdfZoomWheel" },
      { keys: "PgUp · PgDn", label: "keys.pdfPage" },
      { keys: "Ctrl+Tab · Ctrl+PgUp/PgDn", label: "keys.switchFile" },
      { keys: "Ctrl+W", label: "keys.closeFile" },
      { keys: "Ctrl+Z", label: "keys.redactUndo" },
    ],
  },
  {
    title: "keys.gReview",
    items: [
      { keys: "Ctrl+S", label: "keys.reviewSave" },
      { keys: "Delete", label: "keys.reviewCloseTab" },
      { keys: "Enter", label: "keys.reviewSelect" },
    ],
  },
];

/** Bảng phím tắt (dùng trong hộp thoại F1 và trang Cài đặt). */
export function ShortcutTable() {
  const tr = useT();
  return (
    <div className="key-groups">
      {SHORTCUT_GROUPS.map((g) => (
        <div key={g.title} className="key-group">
          <div className="key-group-title">{tr(g.title)}</div>
          <div className="key-grid">
            {g.items.map((r) => (
              <div key={r.label + r.keys} className="key-row">
                <span className="key-keys">{r.keys.replace("{wheel}", tr("keys.wheel")).split(" · ").map((k, i) => <kbd key={i}>{k}</kbd>)}</span>
                <span className="key-label">{tr(r.label)}</span>
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

let open = false;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
export const openShortcuts = () => { open = true; emit(); };
const closeShortcuts = () => { open = false; emit(); };

/** Hộp thoại bảng phím tắt + phím F1 toàn cục — đặt một lần ở App. */
export function ShortcutsHost() {
  const isOpen = useSyncExternalStore((cb) => { subs.add(cb); return () => { subs.delete(cb); }; }, () => open);
  const tr = useT();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "F1" || e.ctrlKey || e.altKey || e.metaKey) return;
      e.preventDefault();
      if (open) closeShortcuts(); else openShortcuts();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  if (!isOpen) return null;
  return (
    <Modal title={tr("keys.title")} width={640} onClose={closeShortcuts}>
      <ShortcutTable />
    </Modal>
  );
}
