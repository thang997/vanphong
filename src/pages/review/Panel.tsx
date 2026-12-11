import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Check, CheckCheck, ChevronDown, ChevronRight, Info, Undo2, X } from "lucide-react";
import { profileSummary, type Issue, type Profile, type Report } from "./api";
import { decide, fixAll, select, type Decision } from "./store";

/** Hiện dấu cách thành chấm mờ (lỗi khoảng trắng mới nhìn ra). */
function showSpaces(s: string, on: boolean): ReactNode {
  if (!on) return s;
  return s.split("").map((c, i) =>
    c === " " || c === " " ? <span key={i} className="rv-sp">{"·"}</span> : c,
  );
}

const KIND: Record<Issue["kind"], string> = {
  pair: "sai chính tả",
  telex: "lỗi gõ",
  tone: "dấu thanh",
  syllable: "chính tả",
  dup: "lặp từ",
  space: "dấu cách",
};

interface CardProps {
  docKey: string;
  is: Issue;
  state: Decision | undefined;
  sel: boolean;
}

const IssueCard = memo(function IssueCard({ docKey, is, state, sel }: CardProps) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (sel) ref.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [sel]);
  const sp = is.kind === "space";
  return (
    <div ref={ref} className={`rv-issue ${state ?? "pending"} ${sel ? "on" : ""}`} tabIndex={0}
      onClick={() => select(docKey, is.id)}
      onKeyDown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) select(docKey, is.id); }}>
      <div className="rv-issue-text">
        <span className="rv-wrong">{showSpaces(is.wrong, sp)}</span>
        {is.suggestion != null && (
          <>
            <span className="rv-arrow">→</span>
            <span className="rv-right">{is.suggestion === "" ? "(bỏ)" : showSpaces(is.suggestion, sp)}</span>
          </>
        )}
        <span className="rv-reason">({is.reason || KIND[is.kind]})</span>
      </div>
      {!is.fixable && !state && (
        <div className="rv-issue-note">Không sửa tự động được — sau khi lưu, hãy sửa chỗ này trong Word.</div>
      )}
      <div className="rv-issue-actions" onClick={(e) => e.stopPropagation()}>
        {state ? (
          <>
            <span className={`rv-chip ${state}`}>{state === "fix" ? <><Check />Sẽ sửa</> : "Đã bỏ qua"}</span>
            <button className="ghost small" onClick={() => decide(docKey, is.id, null)}><Undo2 />Hoàn tác</button>
          </>
        ) : (
          <>
            {is.fixable && <button className="small rv-fix" onClick={() => decide(docKey, is.id, "fix")}><Check />Sửa</button>}
            <button className="small" onClick={() => decide(docKey, is.id, "skip")}><X />Bỏ qua</button>
          </>
        )}
      </div>
    </div>
  );
});

interface Props {
  docKey: string;
  report: Report;
  decisions: Record<string, Decision>;
  sel?: string;
  profile: Profile;
}

/** Cột phải "Kết quả soát": số chỗ chỉnh định dạng, lỗi chính tả chờ duyệt, danh sách lỗi. */
export function Panel({ docKey, report, decisions, sel, profile }: Props) {
  const [showFmt, setShowFmt] = useState(false);
  const pending = useMemo(() => report.issues.filter((i) => !decisions[i.id]), [report.issues, decisions]);
  const fixable = pending.filter((i) => i.fixable).length;
  const total = report.issues.length;
  return (
    <aside className="rv-panel">
      <div className="rv-panel-head">Kết quả soát</div>
      <div className="rv-stats">
        <div className="rv-stat ok">
          <b>{report.formatTotal.toLocaleString("vi-VN")}</b>
          {report.formatTotal ? "chỗ định dạng đã chỉnh" : "định dạng đã đúng mẫu"}
        </div>
        <div className={`rv-stat ${pending.length ? "bad" : "ok"}`}>
          <b>{pending.length.toLocaleString("vi-VN")}</b>
          {total === 0 ? "không thấy lỗi chính tả" : pending.length ? "lỗi chính tả chờ bạn duyệt" : "lỗi chính tả đã duyệt xong"}
        </div>
      </div>

      <div className="rv-fmt">
        <button className="rv-fmt-toggle" onClick={() => setShowFmt((v) => !v)} aria-expanded={showFmt}>
          {showFmt ? <ChevronDown /> : <ChevronRight />}
          <span>{profileSummary(profile)} — <u>{showFmt ? "ẩn chi tiết" : "xem chi tiết"}</u></span>
        </button>
        {showFmt && (
          <ul className="rv-fmt-list">
            {report.changes.length === 0 && <li className="muted">Không cần chỉnh gì — văn bản đã đúng mẫu.</li>}
            {report.changes.map((c, i) => <li key={i}>{c.label}</li>)}
          </ul>
        )}
        {report.notes.map((n, i) => <div key={i} className="rv-note"><Info />{n}</div>)}
      </div>

      {total > 0 && (
        <div className="rv-list-head">
          <span>Lỗi chính tả ({total})</span>
          {fixable > 0 && (
            <button className="small" onClick={() => fixAll(docKey)} title="Đánh dấu sửa mọi lỗi chưa duyệt">
              <CheckCheck />Sửa tất cả ({fixable})
            </button>
          )}
        </div>
      )}
      <div className="rv-list">
        {report.issues.map((is) => (
          <IssueCard key={is.id} docKey={docKey} is={is} state={decisions[is.id]} sel={sel === is.id} />
        ))}
        {total === 0 && (
          <div className="rv-empty-list">
            <CheckCheck />Không thấy lỗi gõ, lặp từ hay dấu cách. Bạn có thể lưu bản đã soát.
          </div>
        )}
      </div>
    </aside>
  );
}
