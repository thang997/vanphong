import { memo, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Check, CheckCheck, ChevronDown, ChevronRight, Info, Undo2, X } from "lucide-react";
import { profileSummary, type Issue, type Profile, type Report } from "./api";
import { decide, fixAll, select, type Decision } from "./store";
import { locale, useT } from "../../store/lang";

/** Hiện dấu cách thành chấm mờ (lỗi khoảng trắng mới nhìn ra). */
function showSpaces(s: string, on: boolean): ReactNode {
  if (!on) return s;
  return s.split("").map((c, i) =>
    c === " " || c === " " ? <span key={i} className="rv-sp">{"·"}</span> : c,
  );
}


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
  const tr = useT();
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
            <span className="rv-right">{is.suggestion === "" ? tr("review.removeIt") : showSpaces(is.suggestion, sp)}</span>
          </>
        )}
        <span className="rv-reason">({is.reason || tr(`review.kind.${is.kind}`)})</span>
      </div>
      {!is.fixable && !state && (
        <div className="rv-issue-note">{tr("review.notAuto")}</div>
      )}
      <div className="rv-issue-actions" onClick={(e) => e.stopPropagation()}>
        {state ? (
          <>
            <span className={`rv-chip ${state}`}>{state === "fix" ? <><Check />{tr("review.willFix")}</> : tr("review.skipped")}</span>
            <button className="ghost small" onClick={() => decide(docKey, is.id, null)}><Undo2 />{tr("review.undo")}</button>
          </>
        ) : (
          <>
            {is.fixable && <button className="small rv-fix" onClick={() => decide(docKey, is.id, "fix")}><Check />{tr("review.fix")}</button>}
            <button className="small" onClick={() => decide(docKey, is.id, "skip")}><X />{tr("review.skip")}</button>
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
  const tr = useT();
  const [showFmt, setShowFmt] = useState(false);
  const pending = useMemo(() => report.issues.filter((i) => !decisions[i.id]), [report.issues, decisions]);
  const fixable = pending.filter((i) => i.fixable).length;
  const total = report.issues.length;
  return (
    <aside className="rv-panel">
      <div className="rv-panel-head">{tr("review.results")}</div>
      <div className="rv-stats">
        <div className="rv-stat ok">
          <b>{report.formatTotal.toLocaleString(locale())}</b>
          {tr(report.formatTotal ? "review.fmtFixed" : "review.fmtOk")}
        </div>
        <div className={`rv-stat ${pending.length ? "bad" : "ok"}`}>
          <b>{pending.length.toLocaleString(locale())}</b>
          {tr(total === 0 ? "review.noSpelling" : pending.length ? "review.pending" : "review.allReviewed")}
        </div>
      </div>

      <div className="rv-fmt">
        <button className="rv-fmt-toggle" onClick={() => setShowFmt((v) => !v)} aria-expanded={showFmt}>
          {showFmt ? <ChevronDown /> : <ChevronRight />}
          <span>{profileSummary(profile)} — <u>{tr(showFmt ? "review.hideDetails" : "review.showDetails")}</u></span>
        </button>
        {showFmt && (
          <ul className="rv-fmt-list">
            {report.changes.length === 0 && <li className="muted">{tr("review.noChanges")}</li>}
            {report.changes.map((c, i) => <li key={i}>{c.label}</li>)}
          </ul>
        )}
        {report.notes.map((n, i) => <div key={i} className="rv-note"><Info />{n}</div>)}
      </div>

      {total > 0 && (
        <div className="rv-list-head">
          <span>{tr("review.spellingCount", { count: total })}</span>
          {fixable > 0 && (
            <button className="small" onClick={() => fixAll(docKey)} title={tr("review.fixAllTitle")}>
              <CheckCheck />{tr("review.fixAll", { count: fixable })}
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
            <CheckCheck />{tr("review.noIssues")}
          </div>
        )}
      </div>
    </aside>
  );
}
