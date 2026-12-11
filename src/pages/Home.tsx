import { useState, type DragEvent } from "react";
import { FileCheck2, FileText, FolderOpen, Trash2, Upload, X } from "lucide-react";
import { openDropped, openFile, pickFiles } from "../store/nav";
import { clearRecent, removeRecent, useRecent, when } from "../store/recent";

function greeting() {
  const h = new Date().getHours();
  return h < 11 ? "Chào buổi sáng" : h < 14 ? "Chào buổi trưa" : h < 18 ? "Chào buổi chiều" : "Chào buổi tối";
}

export function Home() {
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
        <h1>{greeting()}</h1>
        <p className="muted">Bạn muốn làm gì hôm nay?</p>

        <div className="task-cards">
          <div className="task-card">
            <div className="task-ic pdf"><FileText /></div>
            <h3>Xem & kiểm chữ ký PDF</h3>
            <p className="muted">Mở file PDF, xem chữ ký số có hợp lệ không, in hoặc che thông tin nhạy cảm.</p>
            <button className="primary" onClick={() => void pickFiles(["pdf"])}><FolderOpen />Mở file PDF</button>
          </div>
          <div className="task-card">
            <div className="task-ic word"><FileCheck2 /></div>
            <h3>Soát hợp đồng Word</h3>
            <p className="muted">Căn lề, font chữ, giãn dòng theo mẫu chung và tìm lỗi chính tả. Không sửa nội dung.</p>
            <button className="primary" onClick={() => void pickFiles(["docx"])}><FolderOpen />Chọn file Word</button>
          </div>
        </div>

        <div className="drop-hint"><Upload />Hoặc kéo file PDF / Word thả vào cửa sổ này</div>

        {recent.length > 0 && (
          <div className="card">
            <div className="card-head">
              <span>Mở gần đây</span>
              <button className="ghost small" onClick={clearRecent}><Trash2 />Xoá danh sách</button>
            </div>
            <div className="recent-list">
              {recent.map((r) => (
                <div key={r.path} className="recent-row" role="button" tabIndex={0} title={r.path}
                  onClick={() => void openFile(r.path).catch(() => removeRecent(r.path))}
                  onKeyDown={(e) => { if (e.key === "Enter") void openFile(r.path).catch(() => removeRecent(r.path)); }}>
                  <span className={`ftag ${r.kind}`}>{r.kind === "pdf" ? "PDF" : "DOCX"}</span>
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
      </div>
    </div>
  );
}
