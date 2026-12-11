import { useCallback, useEffect, useState, type DragEvent } from "react";
import {
  CircleCheck, FileCheck2, FileText, FolderOpen, Plus, RefreshCw, Save, SlidersHorizontal, TriangleAlert, Upload, X,
} from "lucide-react";
import { openDropped, openFile, pickFiles, registerDropper, registerOpener, useNav } from "../../store/nav";
import { removeRecent, useRecent, when } from "../../store/recent";
import { rich, useT } from "../../store/lang";
import { errText, openPath as osOpen, profileLine, profileName } from "./api";
import { Confirm, ProfileModal } from "./Dialogs";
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
    <div className="rv-empty">
      <div className="card rv-empty-card">
        <div className="task-ic word"><FileCheck2 /></div>
        <h2>{tr("home.wordTitle")}</h2>
        <p className="muted">{tr("review.emptyDesc")}</p>
        <div className="rv-empty-actions">
          <button className="primary" onClick={() => void pickFiles(["docx"])}><FolderOpen />{tr("home.pickWord")}</button>
          <button onClick={() => setEditProfile(true)}><SlidersHorizontal />{tr("review.changeTemplate")}</button>
        </div>
        <div className="muted small">{tr("review.templateInUse", { name: profileName(profile), detail: profileLine(profile) })}</div>
        <div className="drop-hint rv-drop-hint"><Upload />{tr("review.dropHint")}</div>
      </div>
      {recent.length > 0 && (
        <div className="card rv-recent">
          <div className="card-head"><span>{tr("review.recent")}</span></div>
          <div className="recent-list">
            {recent.map((r) => (
              <div key={r.path} className="recent-row" role="button" tabIndex={0} title={r.path}
                onClick={() => void openFile(r.path).catch(() => removeRecent(r.path))}
                onKeyDown={(e) => { if (e.key === "Enter") void openFile(r.path).catch(() => removeRecent(r.path)); }}>
                <span className="ftag docx">DOCX</span>
                <span className="recent-name">{r.name}</span>
                <span className="recent-dir">{r.path.slice(0, r.path.length - r.name.length - 1)}</span>
                <span className="recent-when">{when(r.ts, tr)}</span>
              </div>
            ))}
          </div>
        </div>
      )}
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
  const [asking, setAsking] = useState<Doc | null>(null);
  const cur = docs.find((d) => d.key === active) ?? null;

  // Ctrl+O mở file Word, Ctrl+S lưu bản đã soát (chỉ khi đang ở trang này)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (useNav.getState().page !== "review" || !(e.ctrlKey || e.metaKey) || e.altKey) return;
      if (document.querySelector(".rv-modal-back")) return;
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

  const tryClose = (d: Doc) => (unsaved(d) ? setAsking(d) : closeTab(d.key));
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
        <div className="rv-tabs" role="tablist">
          {docs.map((d) => (
            <div key={d.key} role="tab" tabIndex={0} aria-selected={d.key === active}
              className={`rv-tab ${d.key === active ? "on" : ""}`} title={d.path ?? d.name}
              onClick={() => setActive(d.key)}
              onKeyDown={(e) => { if (e.key === "Enter") setActive(d.key); if (e.key === "Delete") tryClose(d); }}
              onAuxClick={(e) => { if (e.button === 1) tryClose(d); }}>
              {d.loading ? <span className="spinner" /> : d.error ? <TriangleAlert className="rv-tab-bad" /> : <FileText />}
              <span className="rv-tab-name">{d.name}</span>
              <button className="icon-btn" title={tr("common.close")} aria-label={tr("common.close")}
                onClick={(e) => { e.stopPropagation(); tryClose(d); }}><X /></button>
            </div>
          ))}
          <button className="ghost small rv-tab-add" onClick={() => void pickFiles(["docx"])} title={tr("review.openMoreTitle")}>
            <Plus />{tr("review.openMore")}
          </button>
        </div>
      )}
      {cur ? <Workspace key={cur.key} d={cur} /> : <Empty />}
      {asking && (
        <Confirm title={tr("review.closeTitle")}
          text={rich(tr("review.closeText"), { name: <b>{asking.name}</b> })}
          ok={<><X />{tr("review.closeNoSave")}</>}
          onCancel={() => setAsking(null)}
          onOk={() => { closeTab(asking.key); setAsking(null); }} />
      )}
    </div>
  );
}
