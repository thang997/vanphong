import { useState, type DragEvent } from "react";
import { FileCheck2, FilePlus2, FileText, FolderOpen, Trash2, Upload } from "lucide-react";
import { openDropped, openFile, pickFiles, useNav } from "../store/nav";
import { clearRecent, removeRecent, useRecent } from "../store/recent";
import { useT, type TKey } from "../store/lang";
import { RecentList } from "../ui/RecentList";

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
          <div className="task-card">
            <div className="task-ic appx"><FilePlus2 /></div>
            <h3>{tr("home.appxTitle")}</h3>
            <p className="muted">{tr("home.appxDesc")}</p>
            <button className="primary" onClick={() => useNav.getState().go("appendix")}><FilePlus2 />{tr("home.appxOpen")}</button>
          </div>
        </div>

        <div className="drop-hint"><Upload />{tr("home.dropHint")}</div>

        {recent.length > 0 && (
          <div className="card">
            <div className="card-head">
              <span>{tr("home.recent")}</span>
              <button className="ghost small" onClick={clearRecent}><Trash2 />{tr("home.clearRecent")}</button>
            </div>
            <RecentList items={recent} onOpen={(p) => void openFile(p).catch(() => removeRecent(p))} />
          </div>
        )}
      </div>
    </div>
  );
}
