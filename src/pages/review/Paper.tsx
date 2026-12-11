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
  const ls = profile.lineSpacing > 0 ? profile.lineSpacing : 1.1;
  const para = (p: PPara) => {
    const l = byPara.get(p.i);
    return (
      <ParaView key={p.i} para={p} issues={l} bodySize={profile.size}
        states={l ? l.map((x) => stateOf(decisions[x.id])).join(",") : ""}
        sel={selPara === p.i && sel ? sel : ""} onPick={onPick} />
    );
  };
  // tách theo phần trang (trang dọc / trang ngang có lề riêng); file không có thông tin phần → một tờ A4 theo mẫu
  const pages = useMemo(() => {
    const out: { sec: Extract<Block, { type: "section" }>; blocks: Block[] }[] = [];
    for (const b of blocks) {
      if (b.type === "section") out.push({ sec: b, blocks: [] });
      else {
        if (!out.length) {
          const m = [profile.marginTop, profile.marginRight, profile.marginBottom, profile.marginLeft] as [number, number, number, number];
          out.push({ sec: { type: "section", width: 210, landscape: false, margins: m }, blocks: [] });
        }
        out[out.length - 1].blocks.push(b);
      }
    }
    return out.filter((p) => p.blocks.length > 0);
  }, [blocks, profile]);
  const table = (b: Extract<Block, { type: "table" }>, key: string) => (
    <table key={key} className={`rv-tbl ${b.borders ? "" : "nb"}`}>
      {b.cols.length > 0 && <colgroup>{b.cols.map((w, ci) => <col key={ci} style={{ width: `${w}%` }} />)}</colgroup>}
      <tbody>
        {b.rows.map((row, ri) => (
          <tr key={ri}>{row.map((cell, ci) => {
            const info = b.cells[ri]?.[ci];
            if (info?.rows === 0) return null;
            return (
              <td key={ci} colSpan={info && info.span > 1 ? info.span : undefined} rowSpan={info && info.rows > 1 ? info.rows : undefined}
                style={{ background: info?.fill ? `#${info.fill}` : undefined, verticalAlign: info?.valign === "center" ? "middle" : info?.valign ?? undefined }}>
                {cell.map(para)}
              </td>
            );
          })}</tr>
        ))}
      </tbody>
    </table>
  );
  return (
    <div className="rv-pages">
      {pages.map(({ sec, blocks: bs }, pi) => {
        const pct = (mm: number) => `${(Math.max(mm, 5) / sec.width) * 100}%`;
        const [mt, mr, mb, ml] = sec.margins;
        return (
          <div key={pi} className={`rv-paper ${sec.landscape ? "land" : ""}`} style={{ fontFamily: `"${profile.font}", "Times New Roman", serif` }}>
            <div className="rv-page" style={{
              margin: `${pct(mt)} ${pct(mr)} ${pct(mb)} ${pct(ml)}`,
              // cỡ chữ theo bề rộng giấy (pt): 1 mm = 72 / 25,4 pt
              fontSize: `calc(${profile.size} / ${(sec.width * 72) / 25.4} * 100cqw)`,
              lineHeight: 1.17 * ls,
            }}>
              {bs.map((b, i) => (b.type === "p" ? para(b) : b.type === "table" ? table(b, `t${pi}-${i}`) : null))}
            </div>
          </div>
        );
      })}
    </div>
  );
}
