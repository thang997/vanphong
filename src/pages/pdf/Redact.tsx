import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { EyeOff, SquareDashed, TextCursor, Trash2, Undo2, X } from "lucide-react";
import { Picker } from "../../ui/Picker";
import { Spinner } from "../../ui/Loading";
import { confirmDialog } from "../../ui/confirm";
import { pdfApi, type RedactResult } from "./api";
import type { viewerLib } from "./pdfjs";
import type { PdfDoc } from "./store";

/**
 * "Che thông tin" = xoá THẬT nội dung PDF (redaction) bằng MuPDF chạy riêng (`src-tauri/src/pdfedit.rs` + `pdf_redact.js`):
 * chọn vùng (kéo khung / bôi đen chữ) → xem trước khung đỏ → "Xoá vĩnh viễn" → chọn nơi lưu → MuPDF gỡ chữ theo từng
 * ký tự, xoá ảnh, KHÔNG vẽ ô đè → ghi lại toàn bộ file → tự kiểm còn sót gì trong vùng → mở file mới.
 * Khung đỏ chỉ là xem trước trên màn hình, không ghi vào file.
 */

/** Một vùng xoá: trang (1-based) + hình chữ nhật toạ độ PDF (gốc dưới-trái). */
export interface RedactMark { id: number; page: number; rect: [number, number, number, number] }
export type RedactTool = "box" | "text";
export type ImageMethod = "remove" | "pixels" | "none";

type Viewer = InstanceType<typeof viewerLib.PDFViewer>;
interface PageViewLike { div: HTMLDivElement; viewport: { convertToPdfPoint(x: number, y: number): number[]; convertToViewportPoint(x: number, y: number): number[] } }
const pageView = (v: Viewer, n: number) => (v as unknown as { getPageView(i: number): PageViewLike | undefined }).getPageView(n - 1);

let nextId = 1;

/** Toạ độ màn hình (client) trong trang `n` → toạ độ PDF. */
function toPdf(v: Viewer, n: number, cx: number, cy: number): [number, number] | null {
  const pv = pageView(v, n);
  if (!pv) return null;
  const r = pv.div.getBoundingClientRect();
  const p = pv.viewport.convertToPdfPoint(cx - r.left - pv.div.clientLeft, cy - r.top - pv.div.clientTop);
  return [p[0], p[1]];
}

/** Trang chứa điểm (client). */
function pageAt(scroll: HTMLElement, cx: number, cy: number): { n: number; rect: DOMRect } | null {
  for (const el of scroll.querySelectorAll<HTMLElement>(".page[data-page-number]")) {
    const r = el.getBoundingClientRect();
    if (cx >= r.left && cx <= r.right && cy >= r.top && cy <= r.bottom) return { n: Number(el.dataset.pageNumber), rect: r };
  }
  return null;
}

function normRect(a: [number, number], b: [number, number]): [number, number, number, number] {
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
}

/**
 * Lớp phủ trên khung xem (không nằm trong DOM của pdf.js — pdf.js tự dọn con của trang khi vẽ lại): vẽ khung đỏ của
 * các vùng theo vị trí trang hiện tại (tính lại khi cuộn / zoom / xoay), và bắt kéo chuột để tạo vùng (công cụ Khung).
 * Công cụ Chọn chữ: lớp phủ trong suốt với chuột, bôi đen chữ trên trang rồi thả chuột → mỗi dòng bôi đen thành một vùng.
 */
export function RedactLayer({ scroll, viewer, marks, tool, version, onAdd, onRemove }: {
  scroll: HTMLElement;
  viewer: Viewer;
  marks: RedactMark[];
  tool: RedactTool;
  /** Tăng khi zoom / xoay → tính lại vị trí. */
  version: number;
  onAdd: (m: RedactMark[]) => void;
  onRemove: (id: number) => void;
}) {
  const layer = useRef<HTMLDivElement>(null);
  const [, setTick] = useState(0);
  const [drag, setDrag] = useState<{ n: number; x0: number; y0: number; x1: number; y1: number; page: DOMRect } | null>(null);

  // Cuộn / đổi cỡ → vẽ lại vị trí khung (gộp theo khung hình).
  useEffect(() => {
    let raf = 0;
    const kick = () => { cancelAnimationFrame(raf); raf = requestAnimationFrame(() => setTick((x) => x + 1)); };
    scroll.addEventListener("scroll", kick, { passive: true });
    const ro = new ResizeObserver(kick);
    ro.observe(scroll);
    return () => { cancelAnimationFrame(raf); scroll.removeEventListener("scroll", kick); ro.disconnect(); };
  }, [scroll]);
  useLayoutEffect(() => { setTick((x) => x + 1); }, [version, marks]);

  // Công cụ Chọn chữ: thả chuột sau khi bôi đen → vùng theo từng hình chữ nhật của vùng chọn.
  useEffect(() => {
    if (tool !== "text") return;
    const onUp = () => {
      const sel = window.getSelection();
      if (!sel || sel.isCollapsed || !sel.rangeCount) return;
      const range = sel.getRangeAt(0);
      if (!scroll.contains(range.commonAncestorContainer)) return;
      const out: RedactMark[] = [];
      for (const r of range.getClientRects()) {
        if (r.width < 1 || r.height < 1) continue;
        const pg = pageAt(scroll, r.left + r.width / 2, r.top + r.height / 2);
        if (!pg) continue;
        const a = toPdf(viewer, pg.n, r.left, r.top);
        const b = toPdf(viewer, pg.n, r.right, r.bottom);
        if (a && b) out.push({ id: nextId++, page: pg.n, rect: normRect(a, b) });
      }
      sel.removeAllRanges();
      if (out.length) onAdd(out);
    };
    scroll.addEventListener("mouseup", onUp);
    return () => scroll.removeEventListener("mouseup", onUp);
  }, [tool, scroll, viewer, onAdd]);

  const host = layer.current?.getBoundingClientRect();
  const box = (m: RedactMark) => {
    const pv = pageView(viewer, m.page);
    if (!pv || !host) return null;
    const pr = pv.div.getBoundingClientRect();
    // pdf.js 6 bỏ convertToViewportRectangle → đổi hai góc.
    const [x1, y1] = pv.viewport.convertToViewportPoint(m.rect[0], m.rect[1]);
    const [x2, y2] = pv.viewport.convertToViewportPoint(m.rect[2], m.rect[3]);
    const left = pr.left - host.left + pv.div.clientLeft + Math.min(x1, x2);
    const top = pr.top - host.top + pv.div.clientTop + Math.min(y1, y2);
    return { left, top, width: Math.abs(x2 - x1), height: Math.abs(y2 - y1) };
  };

  const onDown = (e: React.PointerEvent) => {
    if (tool !== "box" || e.button !== 0) return;
    const pg = pageAt(scroll, e.clientX, e.clientY);
    if (!pg) return;
    e.preventDefault();
    (e.target as Element).setPointerCapture(e.pointerId);
    setDrag({ n: pg.n, x0: e.clientX, y0: e.clientY, x1: e.clientX, y1: e.clientY, page: pg.rect });
  };
  const onMove = (e: React.PointerEvent) => {
    if (!drag) return;
    // Kẹp trong trang đang kéo.
    const x = Math.min(Math.max(e.clientX, drag.page.left), drag.page.right);
    const y = Math.min(Math.max(e.clientY, drag.page.top), drag.page.bottom);
    setDrag({ ...drag, x1: x, y1: y });
  };
  const onUp = () => {
    if (!drag) return;
    setDrag(null);
    if (Math.abs(drag.x1 - drag.x0) < 4 || Math.abs(drag.y1 - drag.y0) < 4) return;
    const a = toPdf(viewer, drag.n, drag.x0, drag.y0);
    const b = toPdf(viewer, drag.n, drag.x1, drag.y1);
    if (a && b) onAdd([{ id: nextId++, page: drag.n, rect: normRect(a, b) }]);
  };
  // Lăn chuột trên lớp phủ (đang bắt chuột) vẫn cuộn trang.
  const onWheel = (e: React.WheelEvent) => { if (!e.ctrlKey) scroll.scrollBy({ top: e.deltaY, left: e.deltaX }); };

  return (
    <div
      ref={layer}
      className={`pdf-redact-layer ${tool === "box" ? "drawing" : ""}`}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerUp={onUp}
      onWheel={onWheel}
    >
      {marks.map((m) => {
        const b = box(m);
        return b ? (
          <div key={m.id} className="pdf-redact-mark" style={b}>
            <button className="pdf-redact-x" title="Bỏ vùng này" aria-label="Bỏ vùng này" onPointerDown={(e) => e.stopPropagation()} onClick={() => onRemove(m.id)}><X /></button>
          </div>
        ) : null;
      })}
      {drag && host && (
        <div className="pdf-redact-mark drawing" style={{ left: Math.min(drag.x0, drag.x1) - host.left, top: Math.min(drag.y0, drag.y1) - host.top, width: Math.abs(drag.x1 - drag.x0), height: Math.abs(drag.y1 - drag.y0) }} />
      )}
    </div>
  );
}

export interface RedactOutcome { path: string; chars: number; images: number; leftChars: number; leftText: string; leftImages: number }

const fmtMB = (b: number) => `${Math.round(b / 1048576)} MB`;

/** Áp dụng: hỏi (chữ ký số), tải MuPDF lần đầu, chọn nơi lưu, chạy, trả kết quả kiểm lại. null = huỷ. */
export async function applyRedaction(doc: PdfDoc, marks: RedactMark[], imageMethod: ImageMethod, lineArt: boolean, signed: boolean, onBusy: (s: string) => void): Promise<RedactOutcome | null> {
  if (signed && !(await confirmDialog({
    title: "PDF này có chữ ký số",
    message: "Che thông tin là sửa tài liệu nên chữ ký số sẽ không còn hợp lệ trong file mới (file gốc vẫn giữ nguyên). Tiếp tục?",
    confirmLabel: "Tiếp tục",
    icon: <EyeOff />,
    danger: true,
  }))) return null;
  const st = await pdfApi.toolStatus();
  if (!st.supported) throw new Error("Che thông tin hiện chỉ có trên Windows 64-bit.");
  if (!st.installed) {
    if (!(await confirmDialog({
      title: "Tải công cụ che thông tin",
      message: `Lần đầu dùng cần tải công cụ MuPDF (Artifex, giấy phép AGPL — chạy như chương trình riêng). Chỉ tải một lần, khoảng ${fmtMB(st.size)}, có kiểm tra file tải về. Tải ngay?`,
      confirmLabel: "Tải",
      danger: false,
    }))) return null;
    onBusy(`Đang tải công cụ 0 MB / ${fmtMB(st.size)}…`);
    await pdfApi.downloadTool(`pdf-dl-${Date.now()}`, (d, total) => onBusy(`Đang tải công cụ ${fmtMB(d)} / ${fmtMB(total)}…`));
  }
  const stem = doc.name.replace(/\.pdf$/i, "");
  const dir = doc.path ? doc.path.slice(0, Math.max(doc.path.lastIndexOf("\\"), doc.path.lastIndexOf("/")) + 1) : "";
  const { save } = await import("@tauri-apps/plugin-dialog");
  const out = await save({ title: "Lưu bản PDF đã che thông tin", defaultPath: `${dir}${stem}-da-che.pdf`, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  if (typeof out !== "string") return null;
  // Không bao giờ ghi đè file gốc.
  if (doc.path && out.toLowerCase() === doc.path.toLowerCase()) throw new Error("Hãy lưu thành file mới — không ghi đè lên file gốc.");
  onBusy("Đang che thông tin…");
  const input = doc.path || (await pdfApi.tempBytes(doc.bytes ?? new Uint8Array()));
  const r: RedactResult = await pdfApi.redact({
    id: `pdf-redact-${Date.now()}`, input, output: out, imageMethod, lineArt,
    marks: marks.map((m) => ({ page: m.page - 1, rect: m.rect })),
  });
  const sum = (f: (p: RedactResult["pages"][number]) => number) => r.pages.reduce((n, p) => n + f(p), 0);
  return {
    path: out,
    chars: sum((p) => p.before.chars - p.after.chars),
    images: sum((p) => p.before.images - p.after.images),
    leftChars: sum((p) => p.after.chars),
    leftText: r.pages.map((p) => p.after.text).join(" ").trim(),
    // Ảnh chỉ xoá điểm ảnh trong vùng (pixels) thì khối ảnh vẫn còn — không tính là sót.
    leftImages: imageMethod === "remove" ? sum((p) => p.after.images) : 0,
  };
}

const IMG: { id: ImageMethod; label: string }[] = [
  { id: "remove", label: "Xoá hẳn ảnh chạm vùng" },
  { id: "pixels", label: "Chỉ xoá phần ảnh trong vùng" },
  { id: "none", label: "Giữ ảnh" },
];

/** Thanh công cụ của chế độ Che thông tin (dưới thanh trên cùng). */
export function RedactBar({ count, tool, setTool, imageMethod, setImageMethod, lineArt, setLineArt, busy, onUndo, onClear, onApply, onClose }: {
  count: number;
  tool: RedactTool;
  setTool: (t: RedactTool) => void;
  imageMethod: ImageMethod;
  setImageMethod: (m: ImageMethod) => void;
  lineArt: boolean;
  setLineArt: (v: boolean) => void;
  busy: string;
  onUndo: () => void;
  onClear: () => void;
  onApply: () => void;
  onClose: () => void;
}) {
  const onKey = useCallback((e: KeyboardEvent) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !(e.target as HTMLElement)?.closest?.("input, textarea")) { e.preventDefault(); onUndo(); }
  }, [onUndo]);
  useEffect(() => { window.addEventListener("keydown", onKey); return () => window.removeEventListener("keydown", onKey); }, [onKey]);
  return (
    <div className="pdf-redact-bar" role="toolbar" aria-label="Che thông tin">
      <span className="pdf-redact-title"><EyeOff />Che thông tin</span>
      <div className="seg" role="radiogroup" aria-label="Cách chọn vùng">
        <button role="radio" aria-checked={tool === "box"} className={tool === "box" ? "on" : ""} title="Kéo khung quanh chữ / ảnh cần che" onClick={() => setTool("box")}><SquareDashed />Kéo khung</button>
        <button role="radio" aria-checked={tool === "text"} className={tool === "text" ? "on" : ""} title="Bôi đen chữ bằng chuột; mỗi dòng bôi đen thành một vùng cần che" onClick={() => setTool("text")}><TextCursor />Bôi đen chữ</button>
      </div>
      <span className="muted small">Ảnh:</span>
      <Picker label={IMG.find((x) => x.id === imageMethod)?.label ?? ""} title="Cách xử lý ảnh trong vùng" items={IMG.map((x) => ({ id: x.id, label: x.label, selected: x.id === imageMethod }))} onPick={(id) => setImageMethod(id as ImageMethod)} />
      <label className="check small" title="Xoá cả đường kẻ / hình (kể cả chữ đã chuyển thành hình) nằm gọn trong vùng"><input type="checkbox" checked={lineArt} onChange={(e) => setLineArt(e.target.checked)} />Cả hình vẽ</label>
      <span className="grow" />
      {busy ? <span className="muted small pdf-redact-busy"><Spinner />{busy}</span> : <span className="muted small">{count ? `Đã chọn ${count} vùng` : "Chưa chọn vùng nào"}</span>}
      <button className="icon-btn" title="Bỏ vùng vừa chọn (Ctrl+Z)" aria-label="Bỏ vùng vừa chọn" disabled={!count || !!busy} onClick={onUndo}><Undo2 /></button>
      <button className="icon-btn" title="Bỏ hết các vùng" aria-label="Bỏ hết các vùng" disabled={!count || !!busy} onClick={onClear}><Trash2 /></button>
      <button className="danger primary" disabled={!count || !!busy} onClick={onApply}
        title="Xoá hẳn nội dung đã chọn khỏi dữ liệu của file rồi lưu thành PDF mới (file gốc giữ nguyên). Khung đỏ chỉ để xem trước — không có gì được vẽ đè lên trang."><EyeOff />Che vĩnh viễn và lưu…</button>
      <button className="icon-btn" title="Thoát chế độ che thông tin" aria-label="Thoát chế độ che thông tin" disabled={!!busy} onClick={onClose}><X /></button>
    </div>
  );
}
