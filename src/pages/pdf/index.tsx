import { memo, useEffect, useState, type DragEvent, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { BadgeCheck, FileText, FolderOpen, Plus, Settings, Star, TriangleAlert, Unlink, X } from "lucide-react";
import "./pdf.css";
import { openDropped, registerDropper, registerOpener, useNav } from "../../store/nav";
import { removeRecent, useRecent, when } from "../../store/recent";
import { confirmDialog } from "../../ui/confirm";
import { toast } from "../../ui/toast";
import { Spinner } from "../../ui/Loading";
import { Swap } from "../../ui/Swap";
import { listNav, rowKey } from "../../ui/listNav";
import { pdfApi, type DefaultStatus } from "./api";
import { PdfTab } from "./PdfView";
import { TrustManagerModal } from "./SigDetails";
import { DEV_DEFAULT_NOTE, defaultDoneSeen, openDroppedFile, openPdfDialog, openPdfPath, setDefaultPdfApp, useDefaultFlow, useTabs, type PdfTabInfo } from "./store";

// Trang PDF nạp xong → nhận file từ khung chung (Trang chủ, Explorer, kéo-thả, file gần đây).
registerOpener("pdf", openPdfPath);
registerDropper("pdf", (f) => openDroppedFile(f).catch((e) => toast(`Không mở được ${f.name}`, "bad", String(e))));

/** Thẻ "App mở PDF mặc định" (Windows): đăng ký + hộp thoại chọn app của Windows + hướng dẫn khi Windows chưa lưu. */
function DefaultCard() {
  const [st, setSt] = useState<DefaultStatus | null>(null);
  const flow = useDefaultFlow();
  const reload = () => void pdfApi.defaultStatus().then((s) => { setSt(s); if (s.isDefault) defaultDoneSeen(); }).catch(() => setSt(null));
  useEffect(() => {
    reload();
    // Người dùng chọn xong trong hộp thoại Windows rồi quay lại app → đọc lại trạng thái.
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, []);
  if (!st?.supported) return null;
  const register = async () => {
    const r = await setDefaultPdfApp();
    if (r) setSt(r); else reload();
  };
  const unregister = async () => {
    if (!(await confirmDialog({ title: "Gỡ đăng ký app PDF", message: "Gỡ Văn Phòng khỏi danh sách app mở được file PDF?", confirmLabel: "Gỡ đăng ký", icon: <Unlink /> }))) return;
    try { await pdfApi.unregisterDefault(); reload(); }
    catch (e) { toast("Không gỡ đăng ký được", "bad", String(e)); }
  };
  return (
    <div className="card pdf-card">
      <div className="card-head"><span className="pdf-card-title"><Star />App mở PDF mặc định</span></div>
      <div className="pdf-card-body">
        <div className={st.isDefault ? "pdf-default-ok" : "muted"}>
          {st.isDefault ? "Văn Phòng đang là app mặc định mở file PDF." : st.registered ? "Đã đăng ký, nhưng app khác vẫn đang là mặc định cho file PDF." : "Văn Phòng chưa được đăng ký để mở file PDF."}
        </div>
        <div className="pdf-row-wrap">
          {!st.isDefault && (
            <button className="primary" disabled={flow.busy} onClick={() => void register()}>
              <Swap on={flow.busy} a={<><Spinner />Đang chờ hộp thoại Windows…</>} b={<><Star />Đặt làm app mở PDF mặc định</>} />
            </button>
          )}
          {st.registered && <button onClick={() => void pdfApi.openSettings()}><Settings />Mở cài đặt app mặc định của Windows</button>}
          {st.registered && <button onClick={() => void unregister()}><Unlink />Gỡ đăng ký</button>}
        </div>
        {!st.isDefault && !flow.guide && <div className="muted small">Bấm nút, rồi trong hộp thoại của Windows chọn Văn Phòng và tick "Always use this app to open .pdf files" (Luôn dùng app này).</div>}
        {!st.isDefault && flow.guide && (
          <div className="pdf-guide">
            <b>Windows chưa lưu lựa chọn — làm tiếp trong Cài đặt (vừa mở):</b>
            <ol>
              <li>Kéo xuống, bấm "Choose default apps by file type" (Chọn app mặc định theo loại file).</li>
              <li>Tìm dòng .pdf, bấm vào app đang hiện bên cạnh (vd. Adobe Acrobat).</li>
              <li>Chọn Văn Phòng trong danh sách.</li>
            </ol>
            <div className="muted">Quay lại đây — thẻ này tự cập nhật. Biểu tượng file trong Explorer đổi sau vài giây.</div>
          </div>
        )}
        {st.dev && <div className="small pdf-dev-note"><TriangleAlert />{DEV_DEFAULT_NOTE}</div>}
      </div>
    </div>
  );
}

/** Màn hình trống (chưa mở file nào). */
function Empty() {
  const recent = useRecent().filter((r) => r.kind === "pdf");
  const [trustOpen, setTrustOpen] = useState(false);
  const openRecent = (path: string) => void openPdfPath(path).catch(() => removeRecent(path));
  return (
    <div className="pdf-empty">
      <div className="pdf-empty-inner">
        <div className="card pdf-hero">
          <div className="task-ic pdf"><FileText /></div>
          <div className="grow">
            <h2>Xem & kiểm chữ ký PDF</h2>
            <p className="muted">Mở file PDF để xem, kiểm tra chữ ký số có hợp lệ không, in hoặc che thông tin nhạy cảm.</p>
            <div className="pdf-row-wrap">
              <button className="primary" onClick={() => void openPdfDialog()}><FolderOpen />Mở file PDF</button>
              <button onClick={() => setTrustOpen(true)}><BadgeCheck />Quản lý chứng thư tin cậy</button>
            </div>
            <div className="muted small pdf-hero-tip">Mẹo: kéo thả file PDF vào cửa sổ này. Ctrl+O để mở file, Ctrl+F để tìm chữ.</div>
          </div>
        </div>
        {recent.length > 0 && (
          <div className="card">
            <div className="card-head"><span>File PDF mở gần đây</span></div>
            <div className="recent-list" onKeyDown={(e) => listNav(e, { row: ".recent-row" })}>
              {recent.map((r) => (
                <div key={r.path} className="recent-row" role="button" tabIndex={0} title={r.path}
                  onClick={() => openRecent(r.path)}
                  onKeyDown={(e) => rowKey(e, { Enter: () => openRecent(r.path), Delete: () => removeRecent(r.path) })}>
                  <span className="ftag pdf">PDF</span>
                  <span className="recent-name">{r.name}</span>
                  <span className="recent-dir">{r.path.slice(0, r.path.length - r.name.length - 1)}</span>
                  <span className="recent-when">{when(r.ts)}</span>
                  <button className="icon-btn" title="Bỏ khỏi danh sách" aria-label="Bỏ khỏi danh sách"
                    onClick={(e) => { e.stopPropagation(); removeRecent(r.path); }}><X /></button>
                </div>
              ))}
            </div>
          </div>
        )}
        <DefaultCard />
      </div>
      {trustOpen && <TrustManagerModal onClose={() => setTrustOpen(false)} />}
    </div>
  );
}

/** Một tab — memo: chuyển tab không vẽ lại nội dung các tab khác; tab ẩn vẫn giữ trong DOM (content-visibility). */
const TabHost = memo(function TabHost({ tab, active }: { tab: PdfTabInfo; active: boolean }) {
  return (
    <div className="pdf-tabhost" hidden={!active}>
      <PdfTab tab={tab} />
    </div>
  );
});

function TabStrip() {
  const tabs = useTabs((s) => s.tabs);
  const active = useTabs((s) => s.active);
  const { setActive, close } = useTabs.getState();
  const onKey = (e: ReactKeyboardEvent) => {
    if (e.target !== e.currentTarget && !(e.target as HTMLElement).matches(".pdf-tabbtn")) return;
    const i = tabs.findIndex((t) => t.id === active);
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      e.preventDefault();
      const n = tabs[(i + (e.key === "ArrowRight" ? 1 : -1) + tabs.length) % tabs.length];
      if (n) { setActive(n.id); requestAnimationFrame(() => (document.querySelector(`.pdf-tabs [data-id="${CSS.escape(n.id)}"]`) as HTMLElement | null)?.focus()); }
    } else if (e.key === "Delete" && active) { e.preventDefault(); close(active); }
  };
  return (
    <div className="pdf-tabs" role="tablist" aria-label="File đang mở" onKeyDown={onKey}>
      {tabs.map((t) => (
        <div key={t.id} data-id={t.id} role="tab" aria-selected={t.id === active} tabIndex={t.id === active ? 0 : -1}
          className={`pdf-tabbtn ${t.id === active ? "on" : ""}`} title={t.path || t.title}
          onClick={() => setActive(t.id)}
          onMouseDown={(e) => { if (e.button === 1) { e.preventDefault(); close(t.id); } }}>
          <FileText />
          <span className="ellipsis">{t.title}</span>
          <button className="icon-btn" title="Đóng file (Ctrl+W)" aria-label={`Đóng ${t.title}`} tabIndex={-1}
            onClick={(e) => { e.stopPropagation(); close(t.id); }}><X /></button>
        </div>
      ))}
      <button className="icon-btn pdf-tab-add" title="Mở file PDF (Ctrl+O)" aria-label="Mở file PDF" onClick={() => void openPdfDialog()}><Plus /></button>
    </div>
  );
}

export default function PdfPage() {
  const tabs = useTabs((s) => s.tabs);
  const active = useTabs((s) => s.active);
  const [drag, setDrag] = useState(false);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (useNav.getState().page !== "pdf" || document.querySelector(".modal-backdrop")) return;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === "o") { e.preventDefault(); void openPdfDialog(); }
      else if (mod && e.key.toLowerCase() === "w") {
        const a = useTabs.getState().active;
        if (a) { e.preventDefault(); useTabs.getState().close(a); }
      } else if (mod && (e.key === "Tab" || e.key === "PageDown" || e.key === "PageUp")) {
        const st = useTabs.getState();
        if (st.tabs.length < 2) return;
        e.preventDefault();
        const back = e.key === "PageUp" || (e.key === "Tab" && e.shiftKey);
        const i = st.tabs.findIndex((t) => t.id === st.active);
        st.setActive(st.tabs[(i + (back ? -1 : 1) + st.tabs.length) % st.tabs.length].id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files");
  return (
    <div className={`pdf-page ${drag ? "file-drop" : ""}`}
      onDragOver={(e) => { if (hasFiles(e)) { e.preventDefault(); setDrag(true); } }}
      onDragLeave={(e) => { if (e.currentTarget === e.target) setDrag(false); }}
      onDrop={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setDrag(false);
        // PDF → trang này (từ byte); Word → trang Soát văn bản (khung chung chọn theo đuôi file).
        openDropped(e.dataTransfer.files);
      }}>
      {tabs.length > 0 && <TabStrip />}
      {tabs.length === 0 ? <Empty /> : (
        <div className="pdf-tabhosts">
          {tabs.map((t) => <TabHost key={t.id} tab={t} active={t.id === active} />)}
        </div>
      )}
    </div>
  );
}
