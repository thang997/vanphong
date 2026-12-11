import { useCallback, useEffect, useState, type DragEvent, type KeyboardEvent as ReactKeyboardEvent } from "react";
import {
  CircleCheck, FileCheck2, FileText, FolderOpen, Plus, RefreshCw, Save, SlidersHorizontal, TriangleAlert, Upload, X,
} from "lucide-react";
import { openDropped, openFile, pickFiles, registerDropper, registerOpener, useNav } from "../../store/nav";
import { removeRecent, useRecent } from "../../store/recent";
import { rich, useT } from "../../store/lang";
import { confirmDialog } from "../../ui/confirm";
import { EmptyHero } from "../../ui/EmptyHero";
import { RecentList } from "../../ui/RecentList";
import { errText, openPath as osOpen, profileLine, profileName } from "./api";
import { ProfileModal } from "./Dialogs";
import { Panel } from "./Panel";
import { Paper } from "./Paper";
import {
  closeTab, openDroppedFile, openPath, retry, saveDoc, select, setActive, setProfile, useReview, type Doc,
} from "./store";
import "./review.css";

// Trang nạp lười: đăng ký ngay khi module nạp — file chờ sẵn (mở từ Trang chủ / Explorer) được giao luôn.
registerOpener("docx", openPath);
registerDropper("docx", openDroppedFile);

/** Còn lỗi đã duyệt mà chưa lưu → đóng thì mất. */
const unsaved = (d: Doc) => !d.saved && Object.keys(d.decisions).length > 0;

function SavedBanner({ d }: { d: Doc }) {
  const tr = useT();
  const [err, setErr] = useState<string>();
  const s = d.saved!;
  const name = s.path.slice(Math.max(s.path.lastIndexOf("\\"), s.path.lastIndexOf("/")) + 1);
  return (
    <>
      <div className="banner ok rv-banner">
        <CircleCheck />
        <span className="grow">
          {tr("review.saved", { name, detail: tr(s.fixed > 0 ? "review.savedTrack" : "review.savedFormatted") })}
        </span>
        <button className="small" onClick={() => osOpen(s.path, false).catch((e) => setErr(errText(e)))}><FileText />{tr("common.openFile")}</button>
        <button className="small" onClick={() => osOpen(s.path, true).catch((e) => setErr(errText(e)))}><FolderOpen />{tr("common.openFolder")}</button>
      </div>
      {s.failed > 0 && (
        <div className="banner warn rv-banner"><TriangleAlert />{tr("review.failedFix", { count: s.failed })}</div>
      )}
      {err && <div className="banner bad rv-banner"><TriangleAlert />{err}</div>}
    </>
  );
}

function Workspace({ d }: { d: Doc }) {
  const tr = useT();
  const profile = useReview((s) => s.profile);
  const [editProfile, setEditProfile] = useState(false);
  const pick = useCallback((id: string) => select(d.key, id), [d.key]);

  // chọn lỗi ở danh sách → cuộn tới chỗ đó trên trang
  useEffect(() => {
    if (!d.sel) return;
    const el = document.querySelector<HTMLElement>(`.rv-page mark[data-issue="${CSS.escape(d.sel)}"]`);
    const wrap = el?.closest(".rv-paper-wrap");
    if (!el || !wrap) return;
    const a = el.getBoundingClientRect();
    const b = wrap.getBoundingClientRect();
    // đã nhìn thấy (vd. vừa bấm vào chính chỗ đó) thì không cuộn
    if (a.top < b.top + 8 || a.bottom > b.bottom - 8) el.scrollIntoView({ block: "center", behavior: "smooth" });
  }, [d.sel]);

  const r = d.report;
  return (
    <div className="rv-work">
      <div className="rv-top">
        <div className="rv-title">
          <div className="rv-fname" title={d.path ?? d.name}>{d.name}</div>
          <div className="muted small">{tr("review.templateLine", { name: profileName(profile), detail: profileLine(profile) })}</div>
        </div>
        <span className="grow" />
        <button onClick={() => setEditProfile(true)} disabled={d.loading}><SlidersHorizontal />{tr("review.changeTemplate")}</button>
        <button className="primary" onClick={() => void saveDoc(d.key)} disabled={!r || d.loading || d.saving}>
          {d.saving ? <span className="spinner" /> : <Save />}{d.saving ? tr("common.saving") : tr("review.saveReviewed")}
        </button>
      </div>
      {d.saved && <SavedBanner d={d} />}
      {d.saveError && <div className="banner bad rv-banner"><TriangleAlert />{d.saveError}</div>}

      {d.error ? (
        <div className="rv-center">
          <div className="card rv-msg">
            <div className="error-box">{d.error}</div>
            <div className="rv-msg-actions">
              <button onClick={() => void retry(d.key)}><RefreshCw />{tr("common.retry")}</button>
              <button onClick={() => closeTab(d.key)}><X />{tr("common.close")}</button>
            </div>
          </div>
        </div>
      ) : !r ? (
        <div className="rv-center"><span className="spinner" />{tr("review.checking")}</div>
      ) : (
        <div className="rv-body">
          <div className="rv-paper-wrap" onClick={() => select(d.key, undefined)}>
            {d.loading && <div className="rv-reloading"><span className="spinner" />{tr("review.applying")}</div>}
            <Paper blocks={r.blocks} issues={r.issues} decisions={d.decisions} sel={d.sel} profile={profile} onPick={pick} />
          </div>
          <Panel docKey={d.key} report={r} decisions={d.decisions} sel={d.sel} profile={profile} />
        </div>
      )}
      {editProfile && (
        <ProfileModal value={profile} onClose={() => setEditProfile(false)}
          onSave={(p) => { setEditProfile(false); void setProfile(p); }} />
      )}
    </div>
  );
}

function Empty() {
  const tr = useT();
  const recent = useRecent().filter((r) => r.kind === "docx").slice(0, 8);
  const profile = useReview((s) => s.profile);
  const [editProfile, setEditProfile] = useState(false);
  return (
    <div className="empty-page">
      <div className="empty-inner">
        <EmptyHero kind="word" icon={<FileCheck2 />} title={tr("home.wordTitle")} desc={tr("review.emptyDesc")}
          actions={<>
            <button className="primary" onClick={() => void pickFiles(["docx"])}><FolderOpen />{tr("home.pickWord")}</button>
            <button onClick={() => setEditProfile(true)}><SlidersHorizontal />{tr("review.changeTemplate")}</button>
          </>}>
          <div className="muted small">{tr("review.templateInUse", { name: profileName(profile), detail: profileLine(profile) })}</div>
          <div className="drop-hint"><Upload />{tr("review.dropHint")}</div>
        </EmptyHero>
        {recent.length > 0 && (
          <div className="card">
            <div className="card-head"><span>{tr("review.recent")}</span></div>
            <RecentList items={recent} onOpen={(p) => void openFile(p).catch(() => removeRecent(p))} />
          </div>
        )}
      </div>
      {editProfile && (
        <ProfileModal value={profile} onClose={() => setEditProfile(false)}
          onSave={(p) => { setEditProfile(false); void setProfile(p); }} />
      )}
    </div>
  );
}

/** Trang "Soát văn bản": nhiều file mở cùng lúc, mỗi file một thẻ. */
export default function ReviewPage() {
  const tr = useT();
  const docs = useReview((s) => s.docs);
  const active = useReview((s) => s.active);
  const [drag, setDrag] = useState(false);
  const cur = docs.find((d) => d.key === active) ?? null;

  // Ctrl+O mở file Word, Ctrl+S lưu bản đã soát (chỉ khi đang ở trang này)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (useNav.getState().page !== "review" || !(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (document.querySelector(".modal-backdrop")) return;
      const k = e.key.toLowerCase();
      if (k === "o") {
        e.preventDefault();
        void pickFiles(["docx"]);
      } else if (k === "s") {
        e.preventDefault();
        const a = useReview.getState();
        if (a.active) void saveDoc(a.active);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const tryClose = async (d: Doc) => {
    if (unsaved(d) && !(await confirmDialog({
      title: tr("review.closeTitle"),
      message: rich(tr("review.closeText"), { name: <b>{d.name}</b> }),
      confirmLabel: tr("review.closeNoSave"),
      icon: <X />,
    }))) return;
    closeTab(d.key);
  };
  // ←/→ chuyển thẻ (giống trang PDF), Delete đóng thẻ đang chọn.
  const onTabsKey = (e: ReactKeyboardEvent) => {
    if (!(e.target as HTMLElement).matches(".file-tab")) return;
    const i = docs.findIndex((d) => d.key === active);
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      e.preventDefault();
      const n = docs[(i + (e.key === "ArrowRight" ? 1 : -1) + docs.length) % docs.length];
      if (n) { setActive(n.key); requestAnimationFrame(() => (document.querySelector(`.rv-tabs [data-key="${CSS.escape(n.key)}"]`) as HTMLElement | null)?.focus()); }
    } else if (e.key === "Delete" && cur) { e.preventDefault(); void tryClose(cur); }
  };
  const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files");

  return (
    <div className={`rv ${drag ? "file-drop" : ""}`}
      onDragOver={(e) => { if (hasFiles(e)) { e.preventDefault(); setDrag(true); } }}
      onDragLeave={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDrag(false); }}
      onDrop={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setDrag(false);
        openDropped(e.dataTransfer.files);
      }}>
      {docs.length > 0 && (
        <div className="file-tabs docx rv-tabs" role="tablist" aria-label={tr("review.openFiles")} onKeyDown={onTabsKey}>
          {docs.map((d) => (
            <div key={d.key} data-key={d.key} role="tab" tabIndex={d.key === active ? 0 : -1} aria-selected={d.key === active}
              className={`file-tab ${d.key === active ? "on" : ""}`} title={d.path ?? d.name}
              onClick={() => setActive(d.key)}
              onMouseDown={(e) => { if (e.button === 1) { e.preventDefault(); void tryClose(d); } }}>
              {d.loading ? <span className="spinner" /> : d.error ? <TriangleAlert className="file-tab-bad" /> : <FileText />}
              <span className="file-tab-name">{d.name}</span>
              <button className="icon-btn" title={tr("common.close")} aria-label={tr("review.closeNamed", { name: d.name })} tabIndex={-1}
                onClick={(e) => { e.stopPropagation(); void tryClose(d); }}><X /></button>
            </div>
          ))}
          <button className="ghost small file-tab-add" onClick={() => void pickFiles(["docx"])} title={tr("review.openMoreTitle")}>
            <Plus />{tr("review.openMore")}
          </button>
        </div>
      )}
      {cur ? <Workspace key={cur.key} d={cur} /> : <Empty />}
    </div>
  );
}
