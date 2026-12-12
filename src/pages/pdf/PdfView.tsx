import React, { memo, useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore, type KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  BadgeCheck, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, CircleCheck, Copy, EyeOff, FileClock, FileSignature, FileText, FolderOpen,
  Info, LayoutGrid, ListTree, Lock, LockOpen, Minus, MoreHorizontal, PanelRight, PenLine, Plus, Printer, RefreshCw, RotateCw, Search, Star, TriangleAlert, X,
} from "lucide-react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { useNav } from "../../store/nav";
import { t, useT, type TKey, type TParams } from "../../store/lang";
import { Picker } from "../../ui/Picker";
import { ContextMenu, type CtxItem } from "../../ui/ContextMenu";
import { Splitter, useSplitSize } from "../../ui/Resizable";
import { Loading, Spinner } from "../../ui/Loading";
import { confirmDialog } from "../../ui/confirm";
import { copyText, toast } from "../../ui/toast";
import { listNav, rowKey } from "../../ui/listNav";
import { loadDocument, pdfjsLib, viewerLib } from "./pdfjs";
import { pdfApi, type EditOutcome, type SigOut, type SigStatus, type TextEdit, type TextLine, type VerifyOut } from "./api";
import { EditBar, EditLayer } from "./EditText";
import { docBytes, fmtTime, getDoc, openPdfBytes, openPdfDialog, openPdfPath, setDefaultPdfApp, useTrustVersion, verifyDoc, type PdfTabInfo } from "./store";
import { docSummary, providerOf, SigDetailsModal, SigIcon, sigStateText, sigWarn, TrustManagerModal } from "./SigDetails";
import { printPdf } from "./print";
import { applyRedaction, RedactBar, RedactLayer, type ImageMethod, type RedactMark, type RedactOutcome, type RedactTool } from "./Redact";

type Side = "sigs" | "thumbs" | "outline";
const SIDE_KEY = "vanphong.pdf.side";
const ZOOMS = ["auto", "page-fit", "page-width", "0.5", "0.75", "1", "1.25", "1.5", "2", "3", "4"];
type Tr = (key: TKey, params?: TParams) => string;
const zoomLabel = (v: string, tr: Tr) =>
  v === "auto" ? tr("pdf.zoomAuto") : v === "page-fit" ? tr("pdf.zoomPage") : v === "page-width" ? tr("pdf.zoomWidth") : `${Math.round(Number(v) * 100)}%`;
/** Mức chữ ký → kiểu dải thông báo chung `.banner ok|warn|bad`. */
const BANNER: Record<SigStatus, string> = { valid: "ok", unknown: "warn", invalid: "bad" };

/** Trang hiện tại dạng store (subscribe) — để thumbnail chỉ vẽ lại cái vừa (bỏ) chọn, không vẽ lại cả danh sách. */
function pageStore() {
  let cur = 1;
  const subs = new Set<() => void>();
  return {
    get: () => cur,
    set: (n: number) => { if (n !== cur) { cur = n; subs.forEach((f) => f()); } },
    sub: (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; },
  };
}
type PageStore = ReturnType<typeof pageStore>;

interface Ctx {
  pdf: PDFDocumentProxy;
  task: { destroy(): Promise<void> };
  viewer: InstanceType<typeof viewerLib.PDFViewer>;
  link: InstanceType<typeof viewerLib.PDFLinkService>;
  bus: InstanceType<typeof viewerLib.EventBus>;
}

/** Mở link ngoài trong PDF: hỏi trước (PDF là dữ liệu không tin cậy) rồi mở bằng trình duyệt. */
async function openExternal(url: string) {
  const ok = await confirmDialog({ title: t("pdf.linkTitle"), message: t("pdf.linkMsg", { url }), confirmLabel: t("pdf.linkOpen"), danger: false });
  if (ok) await pdfApi.openUrl(url).catch((e) => toast(t("pdf.linkFailed"), "bad", String(e)));
}

/** Lỗi che thông tin → câu dễ hiểu. */
const redactErrText = (msg: string) =>
  msg === "__BAD_HASH__" ? t("pdf.badHash")
  : msg === "__NEED_MUPDF__" ? t("pdf.needTool")
  : msg;

export function PdfTab({ tab }: { tab: PdfTabInfo }) {
  const tr = useT();
  const doc = getDoc(tab.id);
  const rootRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const viewerRef = useRef<HTMLDivElement>(null);
  const findRef = useRef<HTMLInputElement>(null);
  const ctx = useRef<Ctx | null>(null);
  const [state, setState] = useState<"loading" | "ready" | "password" | "error">("loading");
  const [error, setError] = useState("");
  const [pwWrong, setPwWrong] = useState(false);
  const [pw, setPw] = useState("");
  const [pdf, setPdf] = useState<PDFDocumentProxy | null>(null);
  const [pages, setPages] = useState(0);
  const [page, setPage] = useState(1);
  const [pageInput, setPageInput] = useState("1");
  const [zoom, setZoom] = useState({ preset: "", scale: 1 });
  const [side, setSideRaw] = useState<Side | null>(() => {
    const v = localStorage.getItem(SIDE_KEY);
    return v === "none" ? null : (v as Side | null) ?? "sigs";
  });
  const [sideW, setSideW] = useSplitSize("pdf.side", 300, 200, 520);
  const [find, setFind] = useState("");
  const [findOpen, setFindOpen] = useState(false);
  const [matches, setMatches] = useState({ current: 0, total: 0, notFound: false });
  const [verify, setVerify] = useState<VerifyOut | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [details, setDetails] = useState<SigOut | null>(null);
  const [trustOpen, setTrustOpen] = useState(false);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [printing, setPrinting] = useState<{ i: number; n: number } | null>(null);
  const printSignal = useRef({ cancelled: false });
  const fields = useRef(new Map<string, { page: number; rect: number[] }>());
  /** Tăng khi đã đọc xong vị trí ô chữ ký → vẽ lại vùng chữ ký trên trang. */
  const [fieldsVer, setFieldsVer] = useState(0);
  /** Gắn vùng chữ ký (rê chuột / bấm như Adobe) vào một trang vừa vẽ — gọi từ sự kiện pdf.js. */
  const decorateRef = useRef<(n: number) => void>(() => {});
  const trustVer = useTrustVersion();
  /* Chế độ Che thông tin (Redact.tsx): vùng đã chọn, công cụ, cách xử lý ảnh, đang chạy, kết quả lần trước. */
  const [redactOn, setRedactOn] = useState(false);
  const [marks, setMarks] = useState<RedactMark[]>([]);
  const [rTool, setRTool] = useState<RedactTool>("box");
  const [imgMethod, setImgMethod] = useState<ImageMethod>("remove");
  const [lineArt, setLineArt] = useState(true);
  const [rBusy, setRBusy] = useState("");
  const [rDone, setRDone] = useState<RedactOutcome | null>(null);
  const [rErr, setRErr] = useState("");
  /** Tăng khi zoom / xoay / trang vẽ lại → lớp khung che tính lại vị trí. */
  const [viewVer, setViewVer] = useState(0);
  /* Chế độ Sửa chữ (EditText.tsx + pdftext.rs): file gốc cho Rust đọc, các dòng đã sửa, file tạm đang xem trước,
     kết quả dòng vừa sửa, đang chạy, lỗi, lần lưu trước. */
  const [editOn, setEditOn] = useState(false);
  const [editSrc, setEditSrc] = useState("");
  const [edits, setEdits] = useState<TextEdit[]>([]);
  const [work, setWork] = useState<string | null>(null);
  const [lastOut, setLastOut] = useState<EditOutcome | null>(null);
  const [eBusy, setEBusy] = useState("");
  const [eErr, setEErr] = useState("");
  const [eDone, setEDone] = useState<{ path: string; count: number; signed: boolean } | null>(null);
  /** File kéo-thả (không có đường dẫn): byte gốc để trả lại khi thoát chế độ sửa. */
  const origBytes = useRef<Uint8Array | null>(null);
  const addMarks = useCallback((m: RedactMark[]) => setMarks((x) => [...x, ...m]), []);
  const removeMark = useCallback((id: number) => setMarks((x) => x.filter((m) => m.id !== id)), []);
  const pageSt = useMemo(() => pageStore(), []);

  const setSide = (s: Side | null) => {
    setSideRaw(s);
    localStorage.setItem(SIDE_KEY, s ?? "none");
  };

  /* ── Mở tài liệu (lại khi nhập mật khẩu; `keep` = giữ mức zoom + vị trí cuộn — nạp lại bản xem trước khi sửa chữ) ── */
  const open = useCallback(async (password?: string, keep?: { scale: string; top: number; left: number }) => {
    if (!doc || !scrollRef.current || !viewerRef.current) return;
    setState("loading");
    try {
      // File có đường dẫn: giao hẳn byte cho pdf.js (nó chuyển buffer sang worker — không chép) rồi bỏ khỏi RAM tab;
      // mở lại (mật khẩu) thì đọc lại từ đĩa. Kéo-thả: đưa bản sao, giữ bản gốc (không đọc lại được).
      let data: Uint8Array;
      if (doc.path) {
        data = doc.bytes ?? (await docBytes(doc));
        doc.bytes = undefined;
      } else {
        data = (doc.bytes ?? new Uint8Array()).slice();
      }
      const task = loadDocument(data, password);
      const p = await task.promise;
      const old = ctx.current;
      if (old) { old.viewer.setDocument(null as unknown as PDFDocumentProxy); void old.task.destroy(); }
      const bus = new viewerLib.EventBus();
      const link = new viewerLib.PDFLinkService({ eventBus: bus, externalLinkTarget: viewerLib.LinkTarget.BLANK, externalLinkRel: "noopener noreferrer nofollow" });
      const findController = new viewerLib.PDFFindController({ eventBus: bus, linkService: link });
      const viewer = new viewerLib.PDFViewer({
        container: scrollRef.current,
        viewer: viewerRef.current,
        eventBus: bus,
        linkService: link,
        findController,
        textLayerMode: 1,
        annotationMode: pdfjsLib.AnnotationMode.ENABLE_FORMS,
      });
      link.setViewer(viewer);
      bus.on("pagesinit", () => {
        viewer.currentScaleValue = keep?.scale ?? "1"; // mặc định 100%
        const sc = scrollRef.current;
        if (keep && sc) requestAnimationFrame(() => { sc.scrollTop = keep.top; sc.scrollLeft = keep.left; });
      });
      bus.on("pagechanging", (e: { pageNumber: number }) => { setPage(e.pageNumber); setPageInput(String(e.pageNumber)); pageSt.set(e.pageNumber); });
      bus.on("scalechanging", (e: { scale: number; presetValue?: string }) => setZoom({ preset: e.presetValue ?? "", scale: e.scale }));
      bus.on("scalechanging", () => requestAnimationFrame(() => setViewVer((v) => v + 1)));
      bus.on("rotationchanging", () => requestAnimationFrame(() => setViewVer((v) => v + 1)));
      bus.on("pagesinit", () => setViewVer((v) => v + 1));
      // pdf.js xoá phần tử lạ trong trang mỗi lần vẽ lại (zoom, xoay) → gắn lại vùng chữ ký.
      bus.on("pagerendered", (e: { pageNumber: number }) => decorateRef.current(e.pageNumber));
      bus.on("annotationlayerrendered", (e: { pageNumber: number }) => decorateRef.current(e.pageNumber));
      bus.on("updatefindmatchescount", (e: { matchesCount: { current: number; total: number } }) => setMatches((m) => ({ ...m, ...e.matchesCount })));
      bus.on("updatefindcontrolstate", (e: { state: number; matchesCount?: { current: number; total: number } }) =>
        setMatches({ current: e.matchesCount?.current ?? 0, total: e.matchesCount?.total ?? 0, notFound: e.state === viewerLib.FindState.NOT_FOUND }));
      viewer.setDocument(p);
      link.setDocument(p, null);
      ctx.current = { pdf: p, task, viewer, link, bus };
      setPdf(p);
      setPages(p.numPages);
      setState("ready");
      // Vị trí ô chữ ký (để bấm chữ ký trong danh sách → nhảy tới đúng chỗ).
      // pdf.js không đưa ô chữ ký vào getFieldObjects (và không có khung) → đọc annotation từng trang, lấy ô kiểu "Sig".
      // File không có biểu mẫu (AcroForm) thì không có ô chữ ký → bỏ qua.
      fields.current.clear();
      void (async () => {
        const info = (await p.getMetadata()).info as { IsAcroFormPresent?: boolean };
        if (!info?.IsAcroFormPresent) return;
        for (let n = 1; n <= p.numPages; n++) {
          if (ctx.current?.pdf !== p) return; // đã mở file khác
          const annots = (await (await p.getPage(n)).getAnnotations()) as { fieldName?: string; fieldType?: string; rect?: number[] }[];
          for (const a of annots) {
            if (a.fieldType === "Sig" && a.fieldName && a.rect && !fields.current.has(a.fieldName)) {
              fields.current.set(a.fieldName, { page: n - 1, rect: a.rect });
            }
          }
        }
        setFieldsVer((v) => v + 1);
      })().catch(() => {});
    } catch (e) {
      const err = e as { name?: string; code?: number; message?: string };
      if (err?.name === "PasswordException") {
        setPwWrong(err.code === 2);
        setState("password");
      } else {
        setError(err?.message ?? String(e));
        setState("error");
      }
    }
  }, [doc]);

  useEffect(() => {
    void open();
    return () => {
      const c = ctx.current;
      ctx.current = null;
      if (c) void c.task.destroy();
    };
  }, [open]);

  /* ── Kiểm chữ ký (phía Rust) — chạy lại khi danh sách tin cậy đổi ── */
  useEffect(() => {
    if (!doc) return;
    let alive = true;
    setVerifying(true);
    verifyDoc(doc)
      .then((v) => { if (alive) setVerify(v); })
      .catch((e) => { if (alive) setVerify({ signatures: [], error: String(e) }); })
      .finally(() => { if (alive) setVerifying(false); });
    return () => { alive = false; };
  }, [doc, trustVer]);
  // Chi tiết đang mở → cập nhật theo kết quả kiểm mới (sau khi tin cậy).
  useEffect(() => {
    setDetails((d) => (d && verify ? verify.signatures.find((s) => s.field === d.field) ?? null : d));
  }, [verify]);

  /* ── Link ngoài trong trang: chặn mở thẳng, hỏi trước; Ctrl + lăn chuột = zoom ── */
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const onClick = (e: MouseEvent) => {
      const a = (e.target as Element | null)?.closest?.("a[href]") as HTMLAnchorElement | null;
      if (!a) return;
      const href = a.getAttribute("href") ?? "";
      if (/^(https?:|mailto:)/i.test(href)) { e.preventDefault(); e.stopPropagation(); void openExternal(href); }
      else if (!href.startsWith("#")) { e.preventDefault(); e.stopPropagation(); }
    };
    const onWheel = (e: WheelEvent) => {
      const c = ctx.current;
      if (!e.ctrlKey || !c) return;
      e.preventDefault();
      const steps = e.deltaY < 0 ? 1 : -1;
      // Chờ ngắn rồi mới vẽ lại (gộp các lần lăn liên tiếp).
      c.viewer.updateScale({ steps, origin: [e.clientX, e.clientY], drawingDelay: 60 });
    };
    el.addEventListener("click", onClick, true);
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => { el.removeEventListener("click", onClick, true); el.removeEventListener("wheel", onWheel); };
  }, []);

  /* ── Tìm chữ ── */
  const dispatchFind = (type: "" | "again", findPrevious = false, query = find) => {
    ctx.current?.bus.dispatch("find", { source: null, type, query, caseSensitive: false, entireWord: false, highlightAll: true, findPrevious, matchDiacritics: false });
  };
  const openFind = () => { setFindOpen(true); requestAnimationFrame(() => { findRef.current?.focus(); findRef.current?.select(); }); };
  const closeFind = () => {
    setFindOpen(false);
    setFind("");
    setMatches({ current: 0, total: 0, notFound: false });
    ctx.current?.bus.dispatch("findbarclose", { source: null });
  };

  const goPageRef = useRef<(n: number) => void>(() => {});
  /** Hàm chọn trang ỔN ĐỊNH (không đổi giữa các lần render) — truyền xuống danh sách thumbnail memo. */
  const pickPage = useCallback((n: number) => goPageRef.current(n), []);
  const goPage = (n: number) => {
    const c = ctx.current;
    if (!c || !Number.isFinite(n)) return;
    c.viewer.currentPageNumber = Math.min(Math.max(1, Math.round(n)), c.pdf.numPages);
  };
  goPageRef.current = goPage;
  const setZoomValue = (v: string) => { if (ctx.current) ctx.current.viewer.currentScaleValue = v; };
  const zoomStep = (steps: number) => ctx.current?.viewer.updateScale({ steps });
  const rotate = () => { const c = ctx.current; if (c) c.viewer.pagesRotation = (c.viewer.pagesRotation + 90) % 360; };

  const print = async () => {
    const c = ctx.current;
    if (!c || printing) return;
    printSignal.current = { cancelled: false };
    setPrinting({ i: 0, n: c.pdf.numPages });
    try { await printPdf(c.pdf, (i, n) => setPrinting({ i, n }), printSignal.current); }
    catch (e) { toast(tr("pdf.printFailed"), "bad", String(e)); }
    finally { setPrinting(null); }
  };

  const fieldOf = (s: SigOut) =>
    fields.current.get(s.field) ?? [...fields.current.entries()].find(([k]) => k.endsWith(s.field) || s.field.endsWith(k))?.[1];
  const jumpToSig = (s: SigOut) => {
    const f = fieldOf(s);
    const c = ctx.current;
    if (!f || !c) return;
    c.viewer.scrollPageIntoView({ pageNumber: f.page + 1, destArray: [null, { name: "XYZ" }, f.rect[0] - 20, f.rect[3] + 40, null] });
  };
  const showSigned = (s: SigOut) => {
    if (!doc || !s.revEnd) return;
    setDetails(null);
    void docBytes(doc).then((b) => openPdfBytes(b.slice(0, s.revEnd), tr("pdf.signedVersionName", { name: doc.name, signer: s.signer ?? s.field })));
  };

  /* ── Vùng chữ ký trên trang: rê chuột → viền + ghi chú trạng thái, bấm → thông tin chữ ký (giống Adobe) ── */
  const openDetails = useRef<(s: SigOut) => void>(() => {});
  openDetails.current = setDetails;
  useEffect(() => {
    const c = ctx.current;
    if (!c || state !== "ready") return;
    // chữ ký → (trang, khung); bỏ chữ ký ẩn (khung rỗng)
    const hits = (verify?.signatures ?? []).flatMap((s) => {
      const f = fieldOf(s);
      if (!f || f.rect.length < 4 || Math.abs(f.rect[2] - f.rect[0]) < 2 || Math.abs(f.rect[3] - f.rect[1]) < 2) return [];
      return [{ s, page: f.page + 1, rect: f.rect }];
    });
    const decorate = (n: number) => {
      const pv = c.viewer.getPageView(n - 1) as { div?: HTMLElement; viewport?: { width: number; height: number; convertToViewportPoint(x: number, y: number): number[] } } | undefined;
      if (!pv?.div || !pv.viewport) return;
      pv.div.querySelectorAll(":scope > .pdf-sig-hit").forEach((el) => el.remove());
      const vp = pv.viewport;
      for (const h of hits) {
        if (h.page !== n) continue;
        const [x1, y1] = vp.convertToViewportPoint(h.rect[0], h.rect[1]);
        const [x2, y2] = vp.convertToViewportPoint(h.rect[2], h.rect[3]);
        const s = h.s;
        const lv = s.status === "invalid" ? "bad" : sigWarn(s) ? "warn" : "ok";
        const who = s.kind === "timestamp" ? t("pdf.docTimestamp") : s.signer ?? s.field;
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = `pdf-sig-hit ${lv}`;
        btn.style.left = `${(Math.min(x1, x2) / vp.width) * 100}%`;
        btn.style.top = `${(Math.min(y1, y2) / vp.height) * 100}%`;
        btn.style.width = `${(Math.abs(x2 - x1) / vp.width) * 100}%`;
        btn.style.height = `${(Math.abs(y2 - y1) / vp.height) * 100}%`;
        btn.setAttribute("aria-label", t("pdf.sigHitLabel", { name: who, state: sigStateText(s) }));
        const tip = document.createElement("span");
        tip.className = "pdf-sig-hit-tip";
        // khung ở nửa dưới trang → ghi chú hiện phía trên
        if (Math.min(y1, y2) > vp.height / 2) tip.classList.add("up");
        const b = document.createElement("b");
        b.textContent = sigStateText(s);
        const line = document.createElement("span");
        line.textContent = t("pdf.sigHitBy", { name: who });
        const hint = document.createElement("span");
        hint.className = "pdf-sig-hit-hint";
        hint.textContent = t("pdf.sigHitHint");
        tip.append(b, line, hint);
        btn.append(tip);
        btn.addEventListener("click", (e) => { e.preventDefault(); e.stopPropagation(); openDetails.current(s); });
        pv.div.append(btn);
      }
    };
    decorateRef.current = decorate;
    for (let n = 1; n <= c.pdf.numPages; n++) decorate(n);
    return () => { decorateRef.current = () => {}; };
  }, [verify, fieldsVer, state]);

  /* ── Che thông tin (xoá thật bằng MuPDF) ── */
  const toggleRedact = () => { setRedactOn((v) => !v); setRErr(""); window.getSelection()?.removeAllRanges(); };
  const runRedact = async () => {
    if (!doc || !marks.length || rBusy) return;
    setRErr("");
    setRDone(null);
    try {
      const r = await applyRedaction(doc, marks, imgMethod, lineArt, sigCount > 0, setRBusy);
      if (!r) return;
      setRDone(r);
      setMarks([]);
      setRedactOn(false);
      void openPdfPath(r.path);
    } catch (e) {
      const msg = String(e instanceof Error ? e.message : e);
      setRErr(msg === "__CANCELLED__" ? "" : redactErrText(msg));
    } finally {
      setRBusy("");
    }
  };

  /* ── Sửa chữ (PDFium, phía Rust): mỗi lần sửa → áp cả danh sách lên file gốc → file tạm → hiện file tạm ── */
  const keepView = () => {
    const c = ctx.current, sc = scrollRef.current;
    return c && sc ? { scale: String(c.viewer.currentScaleValue || c.viewer.currentScale), top: sc.scrollTop, left: sc.scrollLeft } : undefined;
  };
  /** Hiện bản xem trước `path`, hoặc trở lại file gốc (null) — giữ zoom + vị trí cuộn. */
  const showVersion = async (path: string | null) => {
    if (!doc) return;
    const keep = keepView();
    doc.bytes = path ? new Uint8Array(await pdfApi.read(path)) : (origBytes.current ?? undefined);
    await open(undefined, keep);
  };
  const errText = (e: unknown) => String(e instanceof Error ? e.message : e);
  const startEdit = async () => {
    if (!doc || eBusy) return;
    if (redactOn) toggleRedact();
    if (sigCount > 0 && !(await confirmDialog({
      title: tr("pedit.signedTitle"), message: tr("pedit.signedMsg"), confirmLabel: tr("pedit.continue"), icon: <PenLine />, danger: false,
    }))) return;
    try {
      // File kéo-thả: Rust cần đường dẫn → ghi byte ra file tạm.
      const src = doc.path || (await pdfApi.tempBytes(doc.bytes ?? new Uint8Array()));
      origBytes.current = doc.path ? null : (doc.bytes ?? null);
      setEditSrc(src); setEdits([]); setWork(null); setLastOut(null); setEErr(""); setEDone(null);
      setEditOn(true);
    } catch (e) {
      setEErr(errText(e));
    }
  };
  /** Thoát chế độ sửa (còn dòng chưa lưu → hỏi), hiện lại file gốc. */
  const endEdit = async () => {
    if (eBusy) return;
    if (edits.length && !(await confirmDialog({
      title: tr("pedit.discardTitle"), message: tr("pedit.discardMsg", { count: edits.length }), confirmLabel: tr("pedit.discard"), danger: true,
    }))) return;
    const hadWork = work !== null;
    setEditOn(false); setEdits([]); setWork(null); setLastOut(null); setEErr("");
    if (hadWork) await showVersion(null).catch(() => {});
    origBytes.current = null;
  };
  /** Áp danh sách dòng đã sửa (rỗng → về file gốc) và hiện bản xem trước. */
  const applyEdits = async (list: TextEdit[]) => {
    setEErr("");
    setEBusy(tr("pedit.working"));
    try {
      if (!list.length) {
        setEdits([]); setLastOut(null);
        if (work !== null) { setWork(null); await showVersion(null); }
        return;
      }
      const r = await pdfApi.textApply({ source: editSrc, edits: list, out: null, prev: work });
      setEdits(list);
      setWork(r.path);
      setLastOut(r.edits[r.edits.length - 1] ?? null);
      await showVersion(r.path);
    } catch (e) {
      setEErr(errText(e));
    } finally {
      setEBusy("");
    }
  };
  const onLineEdit = (page: number, line: TextLine, text: string) =>
    void applyEdits([...edits, { page: page - 1, rect: line.rect, old: line.text, text }]);
  const saveEdits = async () => {
    if (!doc || !edits.length || eBusy) return;
    const stem = doc.name.replace(/\.pdf$/i, "");
    const dir = doc.path ? doc.path.slice(0, Math.max(doc.path.lastIndexOf("\\"), doc.path.lastIndexOf("/")) + 1) : "";
    const { save } = await import("@tauri-apps/plugin-dialog");
    const out = await save({ title: tr("pedit.saveDialog"), defaultPath: `${dir}${stem}-da-sua.pdf`, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof out !== "string") return;
    // Không bao giờ ghi đè file gốc.
    if (doc.path && out.toLowerCase() === doc.path.toLowerCase()) { setEErr(tr("pedit.noOverwrite")); return; }
    setEErr("");
    setEBusy(tr("pedit.saving"));
    try {
      const r = await pdfApi.textApply({ source: editSrc, edits, out, prev: work });
      const count = edits.length;
      setEditOn(false); setEdits([]); setWork(null); setLastOut(null);
      await showVersion(null).catch(() => {});
      origBytes.current = null;
      setEDone({ path: r.path, count, signed: r.signed });
      void openPdfPath(r.path);
    } catch (e) {
      setEErr(errText(e));
    } finally {
      setEBusy("");
    }
  };

  /* ── Phím tắt (chỉ khi tab này đang hiện và đang ở trang PDF) ── */
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const root = rootRef.current;
      if (!root || root.closest(".pdf-tabhost")?.hasAttribute("hidden") || useNav.getState().page !== "pdf") return;
      if (document.querySelector(".modal-backdrop")) return;
      const mod = e.ctrlKey || e.metaKey;
      const typing = (e.target as HTMLElement)?.closest?.("input, textarea, select, [contenteditable=true]");
      if (mod && e.key.toLowerCase() === "f") { e.preventDefault(); openFind(); }
      else if (mod && e.key.toLowerCase() === "p") { e.preventDefault(); void print(); }
      else if (mod && (e.key === "=" || e.key === "+")) { e.preventDefault(); zoomStep(1); }
      else if (mod && e.key === "-") { e.preventDefault(); zoomStep(-1); }
      else if (mod && e.key === "0") { e.preventDefault(); setZoomValue("1"); }
      else if (!typing && !mod && (e.key === "PageDown" || e.key === "PageUp") && root.contains(document.activeElement) === false) {
        e.preventDefault();
        goPage((ctx.current?.viewer.currentPageNumber ?? 1) + (e.key === "PageDown" ? 1 : -1));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const summary = verify ? docSummary(verify) : null;
  const sigCount = verify?.signatures.length ?? 0;
  /** Chữ ký cần xem trước nhất (có vấn đề), không có thì chữ ký đầu. */
  const mainSig = verify?.signatures.find(sigWarn) ?? verify?.signatures[0];

  const reverify = () => {
    if (!doc) return;
    setVerifying(true);
    void verifyDoc(doc).then(setVerify).catch((e) => setVerify({ signatures: [], error: String(e) })).finally(() => setVerifying(false));
  };
  const menuItems = (): CtxItem[] => [
    { id: "open", icon: <FolderOpen />, label: tr("pdf.menuOpen"), hint: "Ctrl+O", action: () => void openPdfDialog() },
    { id: "reveal", icon: <FolderOpen />, label: tr("pdf.menuReveal"), disabled: !doc?.path, action: () => doc?.path && void pdfApi.reveal(doc.path) },
    { id: "copy", icon: <Copy />, label: tr("pdf.menuCopyPath"), disabled: !doc?.path, action: () => doc?.path && void copyText(doc.path) },
    { id: "rotate", icon: <RotateCw />, label: tr("pdf.menuRotate"), action: rotate },
    { id: "reload", icon: <RefreshCw />, label: tr("pdf.menuReverify"), action: reverify },
    { id: "s1", sep: true },
    { id: "default", icon: <Star />, label: tr("pdf.setDefault"), action: () => void setDefaultPdfApp(doc?.path || undefined) },
    { id: "trust", icon: <BadgeCheck />, label: tr("pdf.manageTrust"), action: () => setTrustOpen(true) },
  ];

  if (!doc) return <div className="page-empty">{tr("pdf.gone")}</div>;

  const SIDE_TABS: { id: Side; icon: React.ReactNode; label: string }[] = [
    { id: "sigs", icon: <FileSignature />, label: tr("pdf.sideSigs") },
    { id: "thumbs", icon: <LayoutGrid />, label: tr("pdf.sidePages") },
    { id: "outline", icon: <ListTree />, label: tr("pdf.sideOutline") },
  ];

  return (
    <div className={`pdf-tab ${redactOn ? "redacting" : ""} ${editOn ? "text-editing" : ""}`} ref={rootRef}>
      <div className="pdf-top" role="toolbar" aria-label={tr("pdf.toolbar")}>
        <span className="pdf-fname" title={doc.path || doc.name}><FileText />{doc.name}</span>
        <div className="pdf-chip" aria-label={tr("pdf.page")}>
          <button className="icon-btn" title={tr("pdf.prevPage")} aria-label={tr("pdf.prevPage")} disabled={page <= 1} onClick={() => goPage(page - 1)}><ChevronLeft /></button>
          <input type="text" className="input-compact pdf-page-input" value={pageInput} aria-label={tr("pdf.pageNumber")}
            onChange={(e) => setPageInput(e.target.value.replace(/\D/g, ""))}
            onKeyDown={(e) => { if (e.key === "Enter") goPage(Number(pageInput)); }}
            onBlur={() => setPageInput(String(page))} />
          <span className="muted pdf-page-total">/ {pages || "—"}</span>
          <button className="icon-btn" title={tr("pdf.nextPage")} aria-label={tr("pdf.nextPage")} disabled={page >= pages} onClick={() => goPage(page + 1)}><ChevronRight /></button>
        </div>
        <div className="pdf-chip" aria-label={tr("pdf.zoom")}>
          <button className="icon-btn" title={tr("pdf.zoomOutTitle")} aria-label={tr("pdf.zoomOut")} onClick={() => zoomStep(-1)}><Minus /></button>
          <Picker
            className="pdf-zoom"
            label={zoom.preset ? zoomLabel(zoom.preset, tr) : `${Math.round(zoom.scale * 100)}%`}
            title={tr("pdf.zoomTitle")}
            items={ZOOMS.map((z) => ({ id: z, label: zoomLabel(z, tr), selected: z === zoom.preset || (!zoom.preset && Math.abs(Number(z) - zoom.scale) < 0.001) }))}
            onPick={setZoomValue}
          />
          <button className="icon-btn" title={tr("pdf.zoomInTitle")} aria-label={tr("pdf.zoomIn")} onClick={() => zoomStep(1)}><Plus /></button>
        </div>
        {findOpen ? (
          <div className={`pdf-find ${matches.notFound ? "nf" : ""}`}>
            <Search />
            <input type="text" className="input-bare" ref={findRef} value={find} placeholder={tr("pdf.findPlaceholder")} aria-label={tr("pdf.findLabel")}
              onChange={(e) => { setFind(e.target.value); dispatchFind("", false, e.target.value); }}
              onKeyDown={(e: ReactKeyboardEvent<HTMLInputElement>) => {
                if (e.key === "Enter") { e.preventDefault(); dispatchFind("again", e.shiftKey); }
                else if (e.key === "Escape") { e.preventDefault(); closeFind(); }
              }} />
            <span className="muted small pdf-find-count">{find ? (matches.total ? `${matches.current}/${matches.total}` : matches.notFound ? tr("pdf.notFound") : "") : ""}</span>
            <button className="icon-btn" title={tr("pdf.findPrevTitle")} aria-label={tr("pdf.findPrev")} onClick={() => dispatchFind("again", true)}><ChevronUp /></button>
            <button className="icon-btn" title={tr("pdf.findNextTitle")} aria-label={tr("pdf.findNext")} onClick={() => dispatchFind("again", false)}><ChevronDown /></button>
            <button className="icon-btn" title={tr("pdf.findCloseTitle")} aria-label={tr("pdf.findClose")} onClick={closeFind}><X /></button>
          </div>
        ) : (
          <button className="ghost" title={tr("pdf.findTitle")} onClick={openFind}><Search />{tr("pdf.find")}</button>
        )}
        <span className="grow" />
        <button className="ghost" title={tr("pdf.printTitle")} disabled={state !== "ready" || !!printing} onClick={() => void print()}><Printer />{tr("pdf.print")}</button>
        <button className={`ghost ${editOn ? "on edit-on" : ""}`} aria-pressed={editOn} disabled={(state !== "ready" && !editOn) || !!eBusy}
          onClick={() => void (editOn ? endEdit() : startEdit())} title={tr("pedit.buttonTitle")}><PenLine />{tr("pedit.button")}</button>
        <button className={`ghost ${redactOn ? "on" : ""}`} aria-pressed={redactOn} disabled={state !== "ready" || editOn} onClick={toggleRedact}
          title={editOn ? tr("pedit.redactBusy") : tr("pdf.redactTitle")}><EyeOff />{tr("pdf.redact")}</button>
        <span className="pdf-top-sep" />
        <button className={`icon-btn pdf-sig-btn ${summary ? `lv-${summary.level}` : ""}`} title={tr("pdf.sideSigs")} aria-label={tr("pdf.sideSigs")} onClick={() => setSide(side === "sigs" ? null : "sigs")}>
          {verifying ? <Spinner /> : <FileSignature />}
          {sigCount > 0 && <span className="pdf-badge">{sigCount}</span>}
        </button>
        <button className={`icon-btn ${side ? "on" : ""}`} title={tr("pdf.sidePanelTitle")} aria-label={tr("pdf.sidePanel")} aria-pressed={!!side} onClick={() => setSide(side ? null : "sigs")}><PanelRight /></button>
        <button className="icon-btn" title={tr("pdf.more")} aria-label={tr("pdf.more")} onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.right - 240, y: r.bottom + 4 }); }}><MoreHorizontal /></button>
      </div>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={menuItems()} onClose={() => setMenu(null)} />}
      {redactOn && (
        <RedactBar
          count={marks.length} tool={rTool} setTool={setRTool} imageMethod={imgMethod} setImageMethod={setImgMethod}
          lineArt={lineArt} setLineArt={setLineArt} busy={rBusy}
          onUndo={() => setMarks((x) => x.slice(0, -1))} onClear={() => setMarks([])} onApply={() => void runRedact()} onClose={toggleRedact}
        />
      )}
      {editOn && (
        <EditBar count={edits.length} busy={eBusy} onUndo={() => void applyEdits(edits.slice(0, -1))} onSave={() => void saveEdits()} onClose={() => void endEdit()} />
      )}
      {editOn && !eBusy && !eErr && !edits.length && (
        <div className="banner info pdf-banner"><Info /><span className="grow">
          {tr("pedit.hint")}
          {sigCount > 0 && <span className="banner-hint">{tr("pedit.signedHint")}</span>}
        </span></div>
      )}
      {editOn && !eErr && lastOut && (!lastOut.keptFont || lastOut.wider) && (
        <div className="banner warn pdf-banner"><TriangleAlert /><div className="grow">
          {!lastOut.keptFont && <div>{lastOut.otherFamily ? tr("pedit.otherFont", { font: lastOut.font }) : tr("pedit.sysFont", { font: lastOut.font })}</div>}
          {lastOut.wider && <div className={lastOut.keptFont ? "" : "banner-hint"}>{tr("pedit.wider")}</div>}
        </div></div>
      )}
      {eErr && <div className="banner bad pdf-banner"><TriangleAlert /><span className="grow">{tr("pedit.failed", { error: eErr })}</span>
        <button className="icon-btn" title={tr("common.close")} aria-label={tr("common.close")} onClick={() => setEErr("")}><X /></button></div>}
      {eDone && (
        <div className="banner ok pdf-banner">
          <CircleCheck />
          <span className="grow">
            {tr("pedit.done", { count: eDone.count })}{" "}
            <span className="banner-hint">{tr(eDone.signed ? "pedit.doneSigned" : "pedit.doneClean")}</span>
          </span>
          <button onClick={() => void pdfApi.reveal(eDone.path)}><FolderOpen />{tr("common.openFolder")}</button>
          <button className="icon-btn" title={tr("common.close")} aria-label={tr("common.close")} onClick={() => setEDone(null)}><X /></button>
        </div>
      )}
      {redactOn && !rBusy && !rErr && !marks.length && (
        <div className="banner info pdf-banner"><Info /><span className="grow">{tr(rTool === "box" ? "pdf.redactHintBox" : "pdf.redactHintText")}</span></div>
      )}
      {redactOn && rErr && <div className="banner bad pdf-banner"><TriangleAlert /><span className="grow">{tr("pdf.redactFailed", { error: rErr })}</span></div>}
      {rDone && (
        <div className={`banner ${rDone.leftChars || rDone.leftImages ? "warn" : "ok"} pdf-banner`}>
          {rDone.leftChars || rDone.leftImages ? <TriangleAlert /> : <CircleCheck />}
          <span className="grow">
            {tr("pdf.redactDone", { chars: rDone.chars, images: rDone.images })}{" "}
            <span className="banner-hint">
              {rDone.leftChars || rDone.leftImages
                ? tr("pdf.redactLeft", { chars: rDone.leftChars, images: rDone.leftImages, text: rDone.leftText.slice(0, 60) })
                : tr("pdf.redactClean")}
            </span>
          </span>
          <button onClick={() => void pdfApi.reveal(rDone.path)}><FolderOpen />{tr("common.openFolder")}</button>
          <button className="icon-btn" title={tr("common.close")} aria-label={tr("common.close")} onClick={() => setRDone(null)}><X /></button>
        </div>
      )}

      {summary && (
        <div className={`banner ${BANNER[summary.level]} pdf-sig-banner`}>
          <SigIcon status={summary.level} />
          <div className="grow">
            <div>{summary.text}</div>
            {summary.hint && <div className="banner-hint">{summary.hint}</div>}
          </div>
          {mainSig && <button onClick={() => setDetails(mainSig)}><Info />{tr("pdf.details")}</button>}
        </div>
      )}
      {verify?.error && <div className="banner warn pdf-banner"><TriangleAlert /><span className="grow">{tr("pdf.sigReadFailed", { error: verify.error })}</span></div>}

      <div className="pdf-body">
        <div className="pdf-stage">
          <div className="pdf-scroll" ref={scrollRef} tabIndex={-1}>
            <div className="pdfViewer" ref={viewerRef} />
          </div>
          {redactOn && state === "ready" && ctx.current && scrollRef.current && (
            <RedactLayer scroll={scrollRef.current} viewer={ctx.current.viewer} marks={marks} tool={rTool} version={viewVer} onAdd={addMarks} onRemove={removeMark} />
          )}
          {editOn && state === "ready" && ctx.current && scrollRef.current && (
            <EditLayer scroll={scrollRef.current} viewer={ctx.current.viewer} source={work ?? editSrc} version={viewVer} busy={!!eBusy} onEdit={onLineEdit} />
          )}
          {state === "loading" && <div className="pdf-overlay"><Loading label={tr("pdf.opening")} /></div>}
          {state === "error" && <div className="pdf-overlay"><div className="error-box pdf-error">{tr("pdf.openError", { error })}</div></div>}
          {state === "password" && (
            <div className="pdf-overlay">
              <form className="card pdf-password" onSubmit={(e) => { e.preventDefault(); void open(pw); }}>
                <div className="pdf-password-title"><Lock />{tr("pdf.pwTitle")}</div>
                <input type="password" autoFocus value={pw} onChange={(e) => setPw(e.target.value)} placeholder={tr("pdf.password")} aria-label={tr("pdf.password")} />
                {pwWrong && <div className="error-text small">{tr("pdf.pwWrong")}</div>}
                <div className="pdf-row-end"><button className="primary" type="submit"><LockOpen />{tr("pdf.unlock")}</button></div>
              </form>
            </div>
          )}
          {printing && (
            <div className="pdf-overlay">
              <div className="card pdf-printing-box">
                <Loading variant="inline" label={tr("pdf.preparingPrint", { i: printing.i, n: printing.n })} />
                <button onClick={() => { printSignal.current.cancelled = true; }}><X />{tr("common.cancel")}</button>
              </div>
            </div>
          )}
        </div>
        {side && (
          <>
            <Splitter axis="x" live="next" min={200} max={520} onResize={(d) => setSideW((w) => w - d)} onReset={() => setSideW(300)} />
            <aside className="pdf-side" style={{ width: sideW }}>
              <div className="pdf-side-head">
                <div className="seg" role="tablist" aria-label={tr("pdf.sidePanel")}>
                  {SIDE_TABS.map((s) => (
                    <button key={s.id} role="tab" aria-selected={side === s.id} className={side === s.id ? "on" : ""} onClick={() => setSide(s.id)}>
                      {s.icon}{s.label}{s.id === "sigs" && sigCount > 0 ? <span className="pdf-count">{sigCount}</span> : null}
                    </button>
                  ))}
                </div>
                <span className="grow" />
                <button className="icon-btn" title={tr("pdf.closeSide")} aria-label={tr("pdf.closeSide")} onClick={() => setSide(null)}><X /></button>
              </div>
              <div className="pdf-side-body">
                {side === "thumbs" && pdf && <Thumbs pdf={pdf} pages={pageSt} onPick={pickPage} />}
                {side === "outline" && pdf && ctx.current && <Outline pdf={pdf} link={ctx.current.link} />}
                {side === "sigs" && <SigList verify={verify} verifying={verifying} onPick={jumpToSig} onOpen={setDetails} />}
                {!pdf && side !== "sigs" && <Loading variant="row" />}
              </div>
            </aside>
          </>
        )}
      </div>
      {details && <SigDetailsModal sig={details} busy={verifying} onClose={() => setDetails(null)} onShowSigned={showSigned} />}
      {trustOpen && <TrustManagerModal onClose={() => setTrustOpen(false)} />}
    </div>
  );
}

/* ───────────────── Thumbnail ───────────────── */

/**
 * Hàng đợi vẽ thumbnail: vẽ LẦN LƯỢT từng cái lúc trình duyệt rảnh (requestIdleCallback). pdf.js vẽ canvas trên luồng
 * giao diện — để IntersectionObserver vẽ đồng loạt (file 1000 trang, panel thumbnail đang mở) thì cuộn trang chính
 * bị giật. Thumbnail ra khỏi tầm nhìn trước khi tới lượt thì bỏ khỏi hàng.
 */
class ThumbQueue {
  private jobs = new Map<number, () => Promise<void>>();
  private running = false;
  private alive = true;
  add(n: number, job: () => Promise<void>) {
    this.jobs.set(n, job);
    this.pump();
  }
  remove(n: number) {
    this.jobs.delete(n);
  }
  dispose() {
    this.alive = false;
    this.jobs.clear();
  }
  private pump() {
    if (this.running || !this.jobs.size || !this.alive) return;
    this.running = true;
    const idle = (window as unknown as { requestIdleCallback?: (cb: () => void, o?: { timeout: number }) => number }).requestIdleCallback;
    const next = () => {
      // Trang nhỏ nhất trước (thứ tự đọc); mỗi lần chỉ một job.
      const n = Math.min(...this.jobs.keys());
      const job = this.jobs.get(n)!;
      this.jobs.delete(n);
      job().catch(() => {}).finally(() => {
        this.running = false;
        this.pump();
      });
    };
    if (idle) idle(next, { timeout: 300 }); else setTimeout(next, 16);
  }
}

const Thumb = memo(function Thumb({ pdf, n, pages, onPick, queue }: { pdf: PDFDocumentProxy; n: number; pages: PageStore; onPick: (n: number) => void; queue: ThumbQueue }) {
  const tr = useT();
  const active = useSyncExternalStore(pages.sub, () => pages.get() === n);
  const box = useRef<HTMLButtonElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    let task: { cancel: () => void; promise: Promise<void> } | null = null;
    let done = false;
    const io = new IntersectionObserver((es) => {
      if (done) return;
      if (!es.some((e) => e.isIntersecting)) {
        queue.remove(n);
        return;
      }
      queue.add(n, async () => {
        if (done) return;
        const p = await pdf.getPage(n);
        const c = canvas.current;
        if (!c || done) return;
        const w = 140 * (window.devicePixelRatio || 1);
        const vp = p.getViewport({ scale: w / p.getViewport({ scale: 1 }).width });
        c.width = Math.ceil(vp.width);
        c.height = Math.ceil(vp.height);
        task = p.render({ canvas: c, viewport: vp });
        await task.promise;
        // Giữ đúng tỉ lệ của chính trang này (trang ngang/khổ khác trong cùng file).
        c.style.aspectRatio = `${c.width} / ${c.height}`;
        done = true;
        io.disconnect();
      });
    }, { root: el.closest(".pdf-side-body"), rootMargin: "300px 0px" });
    io.observe(el);
    return () => { done = true; io.disconnect(); queue.remove(n); task?.cancel(); };
  }, [pdf, n, queue]);
  return (
    <button ref={box} className={`pdf-thumb ${active ? "on" : ""}`} data-n={n} tabIndex={active ? 0 : -1} onClick={() => onPick(n)} aria-label={tr("pdf.pageN", { n })}>
      <canvas ref={canvas} />
      <span className="small">{n}</span>
    </button>
  );
});

/** Danh sách thumbnail: memo + props ổn định → KHÔNG render lại khi đổi trang (1000 trang × mỗi lần đổi trang = giật). */
const Thumbs = memo(function Thumbs({ pdf, pages, onPick }: { pdf: PDFDocumentProxy; pages: PageStore; onPick: (n: number) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  // Đưa thumbnail trang hiện tại vào tầm nhìn — nghe store, không qua render.
  useEffect(() => pages.sub(() => { ref.current?.querySelector(`[data-n="${pages.get()}"]`)?.scrollIntoView({ block: "nearest" }); }), [pages]);
  const list = useMemo(() => Array.from({ length: pdf.numPages }, (_, i) => i + 1), [pdf]);
  const queue = useMemo(() => new ThumbQueue(), [pdf]);
  useEffect(() => () => queue.dispose(), [queue]);
  // Khung giữ chỗ theo tỉ lệ trang 1 → thumbnail chưa vẽ cao bằng thumbnail đã vẽ, vẽ xong không làm danh sách xê dịch.
  const [ar, setAr] = useState("1 / 1.4142");
  useEffect(() => {
    let alive = true;
    void pdf.getPage(1).then((p) => { const v = p.getViewport({ scale: 1 }); if (alive) setAr(`${v.width} / ${v.height}`); }).catch(() => {});
    return () => { alive = false; };
  }, [pdf]);
  return (
    <div className="pdf-thumbs" ref={ref} style={{ "--thumb-ar": ar } as React.CSSProperties}
      onKeyDown={(e) => {
        const page = pages.get();
        if (e.key === "ArrowDown" || e.key === "ArrowRight") { e.preventDefault(); onPick(Math.min(page + 1, pdf.numPages)); }
        else if (e.key === "ArrowUp" || e.key === "ArrowLeft") { e.preventDefault(); onPick(Math.max(page - 1, 1)); }
      }}>
      {list.map((n) => <Thumb key={n} pdf={pdf} n={n} pages={pages} onPick={onPick} queue={queue} />)}
    </div>
  );
});

/* ───────────────── Mục lục (bookmarks) ───────────────── */

interface OutlineNode { title: string; dest: string | unknown[] | null; url: string | null; items: OutlineNode[] }

function OutlineItem({ node, depth, link }: { node: OutlineNode; depth: number; link: Ctx["link"] }) {
  const [open, setOpen] = useState(false);
  const has = node.items?.length > 0;
  const go = () => {
    if (node.dest) void link.goToDestination(node.dest as string);
    else if (node.url) void openExternal(node.url);
  };
  return (
    <>
      <div className="pdf-outline-row" style={{ paddingLeft: 8 + depth * 16 }} tabIndex={0} title={node.title}
        onClick={go}
        onKeyDown={(e) => rowKey(e, { Enter: go, ArrowRight: () => setOpen(true), ArrowLeft: () => setOpen(false) })}>
        {has
          ? <span className="pdf-caret" onClick={(e) => { e.stopPropagation(); setOpen(!open); }}>{open ? <ChevronDown /> : <ChevronRight />}</span>
          : <span className="pdf-caret" />}
        <span className="ellipsis">{node.title}</span>
      </div>
      {open && node.items.map((c, i) => <OutlineItem key={i} node={c} depth={depth + 1} link={link} />)}
    </>
  );
}

function Outline({ pdf, link }: { pdf: PDFDocumentProxy; link: Ctx["link"] }) {
  const tr = useT();
  const [items, setItems] = useState<OutlineNode[] | null | undefined>(undefined);
  useEffect(() => { let a = true; void pdf.getOutline().then((o) => { if (a) setItems(o as OutlineNode[] | null); }).catch(() => a && setItems(null)); return () => { a = false; }; }, [pdf]);
  if (items === undefined) return <Loading variant="row" />;
  if (!items?.length) return <div className="muted pdf-side-empty">{tr("pdf.noOutline")}</div>;
  return (
    <div className="pdf-outline" onKeyDown={(e) => listNav(e, { row: ".pdf-outline-row" })}>
      {items.map((n, i) => <OutlineItem key={i} node={n} depth={0} link={link} />)}
    </div>
  );
}

/* ───────────────── Danh sách chữ ký (thẻ, lời lẽ đời thường) ───────────────── */

function SigList({ verify, verifying, onPick, onOpen }: { verify: VerifyOut | null; verifying: boolean; onPick: (s: SigOut) => void; onOpen: (s: SigOut) => void }) {
  const tr = useT();
  if (!verify) return verifying ? <Loading variant="row" label={tr("pdf.verifying")} /> : null;
  if (!verify.signatures.length)
    return <div className="muted pdf-side-empty">{verify.error ? tr("pdf.sigReadFailed", { error: verify.error }) : tr("pdf.noSigs")}</div>;
  const anyUntrusted = verify.signatures.some((s) => s.status === "unknown" && !s.unsafeChanges && !s.weakHash);
  const allOk = !verify.signatures.some(sigWarn);
  return (
    <div className="pdf-sig-list" onKeyDown={(e) => listNav(e, { row: ".sig-card", select: true })}>
      <div className="pdf-side-title">{tr("pdf.sigsInFile", { count: verify.signatures.length })}</div>
      {verify.signatures.map((s, i) => {
        const provider = providerOf(s);
        const lv = s.status === "invalid" ? "bad" : sigWarn(s) ? "warn" : "ok";
        return (
          <div key={s.field + i} className={`sig-card ${lv}`} tabIndex={0} title={tr("pdf.sigCardTitle")}
            onClick={() => onPick(s)} onDoubleClick={() => onOpen(s)}
            onKeyDown={(e) => rowKey(e, { Enter: () => onOpen(s) })}>
            <div className="sig-card-head">
              <SigIcon status={s.status} warn={!!s.unsafeChanges} />
              <b className="ellipsis">{s.kind === "timestamp" ? tr("pdf.docTimestamp") : s.signer ?? s.field}</b>
            </div>
            <div className="sig-card-state">{sigStateText(s)}</div>
            <div className="sig-card-lines">
              <div>{tr("pdf.signedAt", { time: fmtTime(s.timeUsed) })}</div>
              {provider && <div>{tr("pdf.provider", { name: provider })}</div>}
              {s.reason && <div>{tr("pdf.reason", { text: s.reason })}</div>}
              {s.location && <div>{tr("pdf.location", { text: s.location })}</div>}
              {s.tsTime != null && s.kind !== "timestamp" && <div>{tr(s.tsVerified ? "pdf.hasTs" : "pdf.hasTsUnchecked")}</div>}
              {s.modifiedAfter && !s.unsafeChanges && <div><FileClock className="inline-ic" />{tr("pdf.updatedAfter")}</div>}
            </div>
            <button className="link-btn small" onClick={(e) => { e.stopPropagation(); onOpen(s); }}><Info />{tr("pdf.details")}</button>
          </div>
        );
      })}
      <div className="muted small pdf-sig-tip">
        {tr(allOk ? "pdf.tipAllOk" : anyUntrusted ? "pdf.tipUntrusted" : "pdf.tipWhy")}
      </div>
    </div>
  );
}
