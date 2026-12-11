import { useState, type DragEvent } from "react";
import { FileCheck2, FileText, FolderOpen, Trash2, Upload, X } from "lucide-react";
import { openDropped, openFile, pickFiles } from "../store/nav";
import { clearRecent, removeRecent, useRecent, when } from "../store/recent";
import { useT, type TKey } from "../store/lang";

function greeting(): TKey {
  const h = new Date().getHours();
  return h < 11 ? "home.morning" : h < 14 ? "home.noon" : h < 18 ? "home.afternoon" : "home.evening";
}

export function Home() {
  const tr = useT();
  const recent = useRecent();
  const [drag, setDrag] = useState(false);
  const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files");
  const onDrop = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    setDrag(false);
    openDropped(e.dataTransfer.files);
  };
  return (
    <div className={`home ${drag ? "file-drop" : ""}`}
      onDragOver={(e) => { if (hasFiles(e)) { e.preventDefault(); setDrag(true); } }}
      onDragLeave={(e) => { if (e.currentTarget === e.target) setDrag(false); }}
      onDrop={onDrop}>
      <div className="home-inner">
        <h1>{tr(greeting())}</h1>
        <p className="muted">{tr("home.question")}</p>

        <div className="task-cards">
          <div className="task-card">
            <div className="task-ic pdf"><FileText /></div>
            <h3>{tr("home.pdfTitle")}</h3>
            <p className="muted">{tr("home.pdfDesc")}</p>
            <button className="primary" onClick={() => void pickFiles(["pdf"])}><FolderOpen />{tr("home.openPdf")}</button>
          </div>
          <div className="task-card">
            <div className="task-ic word"><FileCheck2 /></div>
            <h3>{tr("home.wordTitle")}</h3>
            <p className="muted">{tr("home.wordDesc")}</p>
            <button className="primary" onClick={() => void pickFiles(["docx"])}><FolderOpen />{tr("home.pickWord")}</button>
          </div>
        </div>

        <div className="drop-hint"><Upload />{tr("home.dropHint")}</div>

        {recent.length > 0 && (
          <div className="card">
            <div className="card-head">
              <span>{tr("home.recent")}</span>
              <button className="ghost small" onClick={clearRecent}><Trash2 />{tr("home.clearRecent")}</button>
            </div>
            <div className="recent-list">
              {recent.map((r) => (
                <div key={r.path} className="recent-row" role="button" tabIndex={0} title={r.path}
                  onClick={() => void openFile(r.path).catch(() => removeRecent(r.path))}
                  onKeyDown={(e) => { if (e.key === "Enter") void openFile(r.path).catch(() => removeRecent(r.path)); }}>
                  <span className={`ftag ${r.kind}`}>{r.kind === "pdf" ? "PDF" : "DOCX"}</span>
                  <span className="recent-name">{r.name}</span>
                  <span className="recent-dir">{r.path.slice(0, r.path.length - r.name.length - 1)}</span>
                  <span className="recent-when">{when(r.ts, tr)}</span>
                  <button className="icon-btn" title={tr("home.removeRecent")} aria-label={tr("home.removeRecent")}
                    onClick={(e) => { e.stopPropagation(); removeRecent(r.path); }}><X /></button>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
