import { memo, useMemo, type ReactNode } from "react";
import type { Block, Issue, PPara, Profile } from "./api";
import type { Decision } from "./store";

/** Trạng thái lỗi trong một đoạn, gói thành chuỗi để hàng memo so sánh nhanh. */
const stateOf = (d: Decision | undefined) => d ?? "pending";

interface ParaProps {
  para: PPara;
  issues: Issue[] | undefined;
  /** "fix,pending,…" theo thứ tự `issues`. */
  states: string;
  /** Id lỗi đang chọn nếu nằm trong đoạn này. */
  sel: string;
  bodySize: number;
  onPick: (id: string) => void;
}

const clean = (s: string) => s.replace(/￼/g, "");

const ParaView = memo(function ParaView({ para, issues, states, sel, bodySize, onPick }: ParaProps) {
  const st = states ? states.split(",") : [];
  const out: ReactNode[] = [];
  let pos = 0;
  let k = 0;
  const list = issues ?? [];
  para.runs.forEach((r) => {
    const rs = pos;
    const re = pos + r.t.length;
    pos = re;
    const style = {
      fontWeight: r.b ? 700 : undefined,
      fontStyle: r.i ? "italic" : undefined,
      textDecoration: r.u ? "underline" : undefined,
      textTransform: r.c ? "uppercase" : undefined,
      fontSize: r.sz && Math.abs(r.sz - bodySize) > 0.01 ? `${r.sz / bodySize}em` : undefined,
    } as const;
    // cắt run tại ranh giới các lỗi
    const cuts = new Set([rs, re]);
    for (const is of list) {
      if (is.start > rs && is.start < re) cuts.add(is.start);
      if (is.end > rs && is.end < re) cuts.add(is.end);
    }
    const pts = [...cuts].sort((a, b) => a - b);
    for (let j = 0; j + 1 < pts.length; j++) {
      const a = pts[j];
      const b = pts[j + 1];
      const text = clean(r.t.slice(a - rs, b - rs));
      const n = list.findIndex((is) => is.start <= a && is.end >= b && is.start < is.end);
      if (n < 0) {
        if (text) out.push(<span key={k++} style={style}>{text}</span>);
        continue;
      }
      const is = list[n];
      const s = st[n] ?? "pending";
      out.push(
        <mark key={k++} data-issue={is.id} className={`rv-mark ${s} ${sel === is.id ? "on" : ""}`} style={style}
          onClick={(e) => { e.stopPropagation(); onPick(is.id); }}>{text}</mark>,
      );
      if (b === is.end && s === "fix" && is.suggestion != null) {
        out.push(<span key={k++} className="rv-ins" style={style}>{is.suggestion}</span>);
      }
    }
  });
  const empty = out.length === 0;
  return (
    <p className={`rv-p a-${para.align} ${para.list ? "li" : ""}`}>
      {empty ? " " : out}
    </p>
  );
});

interface Props {
  blocks: Block[];
  issues: Issue[];
  decisions: Record<string, Decision>;
  sel?: string;
  profile: Profile;
  onPick: (id: string) => void;
}

/** Trang giấy xem trước (khổ A4, lề theo mẫu), lỗi chính tả tô ngay trong chữ. */
export function Paper({ blocks, issues, decisions, sel, profile, onPick }: Props) {
  const byPara = useMemo(() => {
    const m = new Map<number, Issue[]>();
    for (const is of issues) {
      const l = m.get(is.para);
      if (l) l.push(is);
      else m.set(is.para, [is]);
    }
    return m;
  }, [issues]);
  const selPara = issues.find((x) => x.id === sel)?.para;
  const pct = (mm: number) => `${(Math.max(mm, 5) / 210) * 100}%`;
  const ls = profile.lineSpacing > 0 ? profile.lineSpacing : 1.1;
  const para = (p: PPara) => {
    const l = byPara.get(p.i);
    return (
      <ParaView key={p.i} para={p} issues={l} bodySize={profile.size}
        states={l ? l.map((x) => stateOf(decisions[x.id])).join(",") : ""}
        sel={selPara === p.i && sel ? sel : ""} onPick={onPick} />
    );
  };
  return (
    <div className="rv-paper" style={{ fontFamily: `"${profile.font}", "Times New Roman", serif` }}>
      <div className="rv-page" style={{
        margin: `${pct(profile.marginTop)} ${pct(profile.marginRight)} ${pct(profile.marginBottom)} ${pct(profile.marginLeft)}`,
        fontSize: `calc(${profile.size} / 595.3 * 100cqw)`,
        lineHeight: 1.17 * ls,
      }}>
        {blocks.map((b, i) =>
          b.type === "p" ? para(b) : (
            <table key={`t${i}`} className={`rv-tbl ${b.borders ? "" : "nb"}`}>
              {b.cols.length > 0 && <colgroup>{b.cols.map((w, ci) => <col key={ci} style={{ width: `${w}%` }} />)}</colgroup>}
              <tbody>
                {b.rows.map((row, ri) => (
                  <tr key={ri}>{row.map((cell, ci) => <td key={ci}>{cell.map(para)}</td>)}</tr>
                ))}
              </tbody>
            </table>
          ),
        )}
      </div>
    </div>
  );
}
