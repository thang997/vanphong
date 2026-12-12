import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { PenLine, Save, Undo2, X } from "lucide-react";
import { Spinner } from "../../ui/Loading";
import { pdfApi, type TextLine } from "./api";
import type { viewerLib } from "./pdfjs";
import { useT } from "../../store/lang";

/**
 * "Sửa chữ" = sửa từng dòng chữ có sẵn trong PDF, giống Acrobat (bản đầu). Phần nặng ở Rust (`src-tauri/src/pdftext.rs`,
 * PDFium): đọc dòng của từng trang, áp danh sách dòng đã sửa lên file gốc → file tạm để xem trước; Lưu = áp lại ra file
 * mới người dùng chọn. Lớp phủ này chỉ vẽ khung quanh các dòng (rê chuột) và ô gõ đặt đúng chỗ dòng khi bấm vào.
 */

type Viewer = InstanceType<typeof viewerLib.PDFViewer>;
interface PageViewLike { div: HTMLDivElement; viewport: { convertToViewportPoint(x: number, y: number): number[] } }
const pageView = (v: Viewer, n: number) => (v as unknown as { getPageView(i: number): PageViewLike | undefined }).getPageView(n - 1);

/** Dòng đang sửa: trang (1-based) + dòng + chữ đang gõ. */
interface Editing { page: number; line: TextLine; value: string }

const norm = (s: string) => s.normalize("NFC").split(/\s+/).filter(Boolean).join(" ");

/** Các trang đang hiện (một phần) trong khung cuộn. */
function visiblePages(scroll: HTMLElement): number[] {
  const box = scroll.getBoundingClientRect();
  const out: number[] = [];
  for (const el of scroll.querySelectorAll<HTMLElement>(".page[data-page-number]")) {
    const r = el.getBoundingClientRect();
    if (r.bottom >= box.top && r.top <= box.bottom) out.push(Number(el.dataset.pageNumber));
  }
  return out;
}

export function EditLayer({ scroll, viewer, source, version, busy, onEdit }: {
  scroll: HTMLElement;
  viewer: Viewer;
  /** File đang hiện (file gốc hoặc file tạm xem trước) — đổi thì đọc lại dòng. */
  source: string;
  /** Tăng khi zoom / xoay / vẽ lại → tính lại vị trí. */
  version: number;
  busy: boolean;
  /** Người dùng gõ xong một dòng (trang 1-based). */
  onEdit: (page: number, line: TextLine, text: string) => void;
}) {
  const tr = useT();
  const layer = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [, setTick] = useState(0);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [loadErr, setLoadErr] = useState("");
  /** Dòng của từng trang theo file đang hiện: mảng = đã đọc, "loading" = đang đọc. */
  const cache = useRef(new Map<number, TextLine[] | "loading">());
  const cacheSrc = useRef(source);
  if (cacheSrc.current !== source) {
    cacheSrc.current = source;
    cache.current = new Map();
  }

  // Cuộn / đổi cỡ → vẽ lại vị trí khung + đọc dòng của trang mới hiện (gộp theo khung hình).
  useEffect(() => {
    let raf = 0;
    const kick = () => { cancelAnimationFrame(raf); raf = requestAnimationFrame(() => setTick((x) => x + 1)); };
    scroll.addEventListener("scroll", kick, { passive: true });
    const ro = new ResizeObserver(kick);
    ro.observe(scroll);
    return () => { cancelAnimationFrame(raf); scroll.removeEventListener("scroll", kick); ro.disconnect(); };
  }, [scroll]);
  useLayoutEffect(() => { setTick((x) => x + 1); }, [version, source]);

  const pages = visiblePages(scroll);
  useEffect(() => {
    for (const n of pages) {
      if (cache.current.has(n)) continue;
      const src = source;
      const map = cache.current;
      map.set(n, "loading");
      pdfApi.textLines(src, n - 1)
        .then((lines) => { if (cacheSrc.current === src) { map.set(n, lines); setTick((x) => x + 1); } })
        .catch((e) => { if (cacheSrc.current === src) { map.set(n, []); setLoadErr(String(e)); } });
    }
  });

  useEffect(() => { if (editing) requestAnimationFrame(() => { input.current?.focus(); input.current?.select(); }); }, [editing?.line]);

  const host = layer.current?.getBoundingClientRect();
  const box = (n: number, rect: TextLine["rect"]) => {
    const pv = pageView(viewer, n);
    if (!pv || !host) return null;
    const pr = pv.div.getBoundingClientRect();
    const [x1, y1] = pv.viewport.convertToViewportPoint(rect[0], rect[1]);
    const [x2, y2] = pv.viewport.convertToViewportPoint(rect[2], rect[3]);
    const w = Math.abs(x2 - x1);
    return {
      left: pr.left - host.left + pv.div.clientLeft + Math.min(x1, x2),
      top: pr.top - host.top + pv.div.clientTop + Math.min(y1, y2),
      width: w,
      height: Math.abs(y2 - y1),
      /** px trên màn hình cho 1 pt của trang. */
      k: rect[2] > rect[0] ? w / (rect[2] - rect[0]) : 1,
    };
  };

  const commit = useCallback(() => {
    const e = editing;
    if (!e) return;
    setEditing(null);
    if (norm(e.value) !== norm(e.line.text)) onEdit(e.page, e.line, e.value);
  }, [editing, onEdit]);

  // Lăn chuột trên khung dòng (đang bắt chuột) vẫn cuộn trang.
  const onWheel = (e: React.WheelEvent) => { if (!e.ctrlKey) scroll.scrollBy({ top: e.deltaY, left: e.deltaX }); };

  return (
    <div ref={layer} className={`pdf-edit-layer ${busy ? "busy" : ""}`} onWheel={onWheel}>
      {pages.flatMap((n) => {
        const lines = cache.current.get(n);
        if (!Array.isArray(lines)) return [];
        return lines.map((line, i) => {
          if (editing && editing.page === n && editing.line === line) return null;
          const b = box(n, line.rect);
          if (!b) return null;
          // Khung nới ra một chút cho dễ bấm (dòng chữ nhỏ).
          return (
            <button key={`${n}-${i}`} type="button" className="pdf-edit-line" title={tr("pedit.lineTitle")}
              style={{ left: b.left - 2, top: b.top - 2, width: b.width + 4, height: b.height + 4 }}
              disabled={busy}
              onClick={() => setEditing({ page: n, line, value: line.text })}
              aria-label={tr("pedit.lineLabel", { text: line.text })} />
          );
        });
      })}
      {editing && (() => {
        const b = box(editing.page, editing.line.rect);
        if (!b) return null;
        const l = editing.line;
        const px = Math.max(8, l.size * b.k);
        return (
          <input
            ref={input}
            className="pdf-edit-input"
            value={editing.value}
            aria-label={tr("pedit.inputLabel")}
            spellCheck={false}
            style={{
              left: b.left - 3, top: b.top + b.height / 2 - px * 0.72, minWidth: b.width + 8, height: px * 1.4,
              fontSize: px, fontWeight: l.bold ? 700 : 400, fontStyle: l.italic ? "italic" : "normal",
              fontFamily: l.serif ? '"Times New Roman", Times, serif' : "Arial, Helvetica, sans-serif",
            }}
            onChange={(e) => setEditing({ ...editing, value: e.target.value })}
            onKeyDown={(e) => {
              if (e.key === "Enter") { e.preventDefault(); commit(); }
              else if (e.key === "Escape") { e.preventDefault(); setEditing(null); }
            }}
            onBlur={commit}
          />
        );
      })()}
      {loadErr && <div className="pdf-edit-err banner bad">{tr("pedit.readFailed", { error: loadErr })}</div>}
    </div>
  );
}

/** Thanh công cụ của chế độ Sửa chữ (dưới thanh trên cùng). */
export function EditBar({ count, busy, onUndo, onSave, onClose }: {
  count: number;
  busy: string;
  onUndo: () => void;
  onSave: () => void;
  onClose: () => void;
}) {
  const tr = useT();
  const onKey = useCallback((e: KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !(e.target as HTMLElement)?.closest?.("input, textarea")) { e.preventDefault(); onUndo(); }
  }, [onUndo]);
  useEffect(() => { window.addEventListener("keydown", onKey); return () => window.removeEventListener("keydown", onKey); }, [onKey]);
  return (
    <div className="pdf-edit-bar" role="toolbar" aria-label={tr("pedit.title")}>
      <span className="pdf-edit-title"><PenLine />{tr("pedit.title")}</span>
      <span className="grow" />
      {busy ? <span className="muted small pdf-redact-busy"><Spinner />{busy}</span>
        : <span className="muted small">{count ? tr("pedit.count", { count }) : tr("pedit.none")}</span>}
      <button className="icon-btn" title={tr("pedit.undoTitle")} aria-label={tr("pedit.undo")} disabled={!count || !!busy} onClick={onUndo}><Undo2 /></button>
      <button className="primary" disabled={!count || !!busy} onClick={onSave} title={tr("pedit.saveTitle")}><Save />{tr("pedit.save")}</button>
      <button className="icon-btn" title={tr("pedit.exit")} aria-label={tr("pedit.exit")} disabled={!!busy} onClick={onClose}><X /></button>
    </div>
  );
}
