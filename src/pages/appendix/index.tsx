import { useEffect, useState, type DragEvent, type ReactNode } from "react";
import {
  ArrowLeftRight, CircleCheck, ClipboardPaste, FilePlus2, FileSpreadsheet, FileText, FolderOpen, Plus, RotateCcw, Save,
  TriangleAlert, Upload, X,
} from "lucide-react";
import { useT, type TKey } from "../../store/lang";
import { EmptyHero } from "../../ui/EmptyHero";
import { Modal } from "../../ui/Modal";
import { Picker } from "../../ui/Picker";
import { errText, openPath as osOpen } from "../review/api";
import { amount, blankItem, money, parseNum, qtyText, totals, type Draft, type Item, type Party } from "./api";
import {
  dropFiles, edit, pasteSheet, pickContract, pickSheet, reset, save, startBlank, useAppx, valueAfter,
} from "./store";
import "./appendix.css";

/* ───────── ô nhập dùng chung ───────── */

/** Ô số: hiện "1.882.000", gõ tự do, rời ô thì đọc lại. */
function NumInput({ value, onChange, fmt = money, label, className }: {
  value: number; onChange: (n: number) => void; fmt?: (n: number) => string; label: string; className?: string;
}) {
  const [text, setText] = useState<string | null>(null);
  const bad = text !== null && text.trim() !== "" && parseNum(text) === null;
  return (
    <input type="text" inputMode="decimal" className={`ax-num ${className ?? ""} ${bad ? "bad" : ""}`} aria-label={label}
      aria-invalid={bad || undefined} value={text ?? fmt(value)}
      onFocus={(e) => { setText(fmt(value)); e.currentTarget.select(); }}
      onChange={(e) => { setText(e.target.value); const n = parseNum(e.target.value); if (n !== null) onChange(n); }}
      onBlur={() => { if (text !== null && !text.trim()) onChange(0); setText(null); }} />
  );
}

function Field({ label, children, wide }: { label: string; children: ReactNode; wide?: boolean }) {
  return (
    <label className={`ax-field ${wide ? "wide" : ""}`}>
      <span className="ax-label">{label}</span>
      {children}
    </label>
  );
}

/** Danh sách đoạn văn sửa được (căn cứ, điều khoản chung): mỗi đoạn một ô, xoá / thêm. */
function LineList({ items, onChange, prefix, addLabel, removeLabel }: {
  items: string[]; onChange: (v: string[]) => void; prefix: (i: number) => string; addLabel: string; removeLabel: string;
}) {
  return (
    <div className="ax-lines">
      {items.map((s, i) => (
        <div className="ax-line" key={i}>
          <span className="ax-line-no">{prefix(i)}</span>
          <textarea rows={1} value={s} aria-label={`${prefix(i)} ${s.slice(0, 40)}`}
            onChange={(e) => onChange(items.map((x, j) => (j === i ? e.target.value : x)))} />
          <button className="icon-btn" title={removeLabel} aria-label={removeLabel}
            onClick={() => onChange(items.filter((_, j) => j !== i))}><X /></button>
        </div>
      ))}
      <div className="ax-line-add"><button className="small" onClick={() => onChange([...items, ""])}><Plus />{addLabel}</button></div>
    </div>
  );
}

function Card({ n, title, icon, children, extra }: { n: number; title: string; icon: ReactNode; children: ReactNode; extra?: ReactNode }) {
  return (
    <section className="card ax-card">
      <div className="card-head">
        <span className="ax-card-title"><span className="ax-step">{n}</span>{icon}{title}</span>
        {extra}
      </div>
      <div className="ax-card-body">{children}</div>
    </section>
  );
}

/* ───────── các phần ───────── */

function ContractCard({ d }: { d: Draft }) {
  const tr = useT();
  const contract = useAppx((s) => s.contract);
  const busy = useAppx((s) => s.busy);
  const set = (p: Partial<Draft>) => edit((x) => ({ ...x, ...p }));
  const missing = contract?.missing ?? [];
  return (
    <Card n={1} title={tr("appx.contract")} icon={<FileText className="ax-ic-word" />}
      extra={
        <button className="small" onClick={() => void pickContract()} disabled={!!busy}>
          {busy === "contract" ? <span className="spinner" /> : <FolderOpen />}
          {tr(contract ? "appx.changeContract" : "appx.pickContract")}
        </button>
      }>
      <div className="ax-src muted small">
        {contract ? tr("appx.readFrom", { name: contract.name }) : tr("appx.noContract")}
      </div>
      {missing.length > 0 && (
        <div className="ax-note warn"><TriangleAlert />
          {tr("appx.missing", { list: missing.map((m) => tr(`appx.miss.${m}` as TKey)).join(", ") })}
        </div>
      )}
      <div className="ax-grid">
        <Field label={tr("appx.number")}>
          <input type="text" value={d.number} onChange={(e) => set({ number: e.target.value })} />
        </Field>
        <Field label={tr("appx.kind")}>
          <input type="text" value={d.contractKind} onChange={(e) => set({ contractKind: e.target.value })} />
        </Field>
        <Field label={tr("appx.contractNo")}>
          <input type="text" value={d.contractNo} onChange={(e) => set({ contractNo: e.target.value })} />
        </Field>
        <Field label={tr("appx.date")}>
          <input type="text" value={d.date} onChange={(e) => set({ date: e.target.value })} />
        </Field>
      </div>
    </Card>
  );
}

const ITEM_COLS: { k: keyof Item; label: TKey; cls: string }[] = [
  { k: "name", label: "appx.colName", cls: "c-name" },
  { k: "code", label: "appx.colCode", cls: "c-code" },
  { k: "maker", label: "appx.colMaker", cls: "c-maker" },
  { k: "origin", label: "appx.colOrigin", cls: "c-origin" },
  { k: "unit", label: "appx.colUnit", cls: "c-unit" },
];

function ItemsCard({ d }: { d: Draft }) {
  const tr = useT();
  const busy = useAppx((s) => s.busy);
  const sheet = useAppx((s) => s.sheet);
  const leads = useAppx((s) => s.defaults?.leads ?? []);
  const [paste, setPaste] = useState(false);
  const setItem = (i: number, p: Partial<Item>) => edit((x) => ({ ...x, items: x.items.map((it, j) => (j === i ? { ...it, ...p } : it)) }));
  const { sum, tax, grand } = totals(d.items, d.vat);
  const diff = sheet?.total != null && Math.abs(sheet.total - sum) >= 1;
  return (
    <Card n={2} title={tr("appx.items")} icon={<FileSpreadsheet className="ax-ic-sheet" />}
      extra={
        <span className="ax-head-actions">
          <button className="small" onClick={() => void pickSheet()} disabled={!!busy}>
            {busy === "sheet" ? <span className="spinner" /> : <FileSpreadsheet />}{tr("appx.pickExcel")}
          </button>
          <button className="small" onClick={() => setPaste(true)} disabled={!!busy}><ClipboardPaste />{tr("appx.paste")}</button>
        </span>
      }>
      {sheet && <div className="ax-src muted small">{tr("appx.sheetFrom", { name: sheet.name, sheet: sheet.sheet || "—" })}</div>}
      <div className="ax-row">
        <Field label={tr("appx.lead")} wide>
          <div className="ax-lead">
            <input type="text" value={d.lead} onChange={(e) => edit((x) => ({ ...x, lead: e.target.value }))} />
            <Picker label={tr("appx.leadPick")} title={tr("appx.leadPick")}
              items={leads.map((l, i) => ({ id: String(i), label: l.text, selected: l.text === d.lead }))}
              onPick={(id) => { const l = leads[Number(id)]; if (l) edit((x) => ({ ...x, lead: l.text, decrease: l.decrease })); }} />
          </div>
        </Field>
        <Field label={tr("appx.direction")}>
          <div className="seg" role="radiogroup">
            <button className={!d.decrease ? "on" : ""} role="radio" aria-checked={!d.decrease}
              onClick={() => edit((x) => ({ ...x, decrease: false }))}>{tr("appx.increase")}</button>
            <button className={d.decrease ? "on" : ""} role="radio" aria-checked={d.decrease}
              onClick={() => edit((x) => ({ ...x, decrease: true }))}>{tr("appx.decrease")}</button>
          </div>
        </Field>
        <Field label={tr("appx.vat")}>
          <div className="ax-vat">
            <div className="seg" role="radiogroup">
              {[8, 10].map((v) => (
                <button key={v} className={d.vat === v ? "on" : ""} role="radio" aria-checked={d.vat === v}
                  onClick={() => edit((x) => ({ ...x, vat: v }))}>{v}%</button>
              ))}
            </div>
            <NumInput className="ax-vat-in" label={tr("appx.vat")} value={d.vat} fmt={qtyText}
              onChange={(n) => edit((x) => ({ ...x, vat: n }))} />
            <span className="muted">%</span>
          </div>
        </Field>
      </div>

      <div className="ax-table-wrap">
        <table className="ax-table">
          <thead>
            <tr>
              <th className="c-tt">{tr("appx.colTt")}</th>
              {ITEM_COLS.map((c) => <th key={c.k} className={c.cls}>{tr(c.label)}</th>)}
              <th className="c-qty">{tr("appx.colQty")}</th>
              <th className="c-price">{tr("appx.colPrice")}</th>
              <th className="c-amount">{tr("appx.colAmount")}</th>
              <th className="c-del" aria-label={tr("appx.removeRow")} />
            </tr>
          </thead>
          <tbody>
            {d.items.map((it, i) => (
              <tr key={i}>
                <td className="c-tt">{i + 1}</td>
                {ITEM_COLS.map((c) => (
                  <td key={c.k} className={c.cls}>
                    {c.k === "name" ? (
                      <textarea rows={1} value={it.name} aria-label={`${tr(c.label)} ${i + 1}`}
                        onChange={(e) => setItem(i, { name: e.target.value })} />
                    ) : (
                      <input type="text" value={String(it[c.k])} aria-label={`${tr(c.label)} ${i + 1}`}
                        onChange={(e) => setItem(i, { [c.k]: e.target.value } as Partial<Item>)} />
                    )}
                  </td>
                ))}
                <td className="c-qty"><NumInput label={`${tr("appx.colQty")} ${i + 1}`} value={it.qty} fmt={qtyText} onChange={(n) => setItem(i, { qty: n })} /></td>
                <td className="c-price"><NumInput label={`${tr("appx.colPrice")} ${i + 1}`} value={it.price} onChange={(n) => setItem(i, { price: n })} /></td>
                <td className="c-amount">{money(amount(it))}</td>
                <td className="c-del">
                  <button className="icon-btn" title={tr("appx.removeRow")} aria-label={tr("appx.removeRow")}
                    onClick={() => edit((x) => ({ ...x, items: x.items.filter((_, j) => j !== i) }))}><X /></button>
                </td>
              </tr>
            ))}
            {d.items.length === 0 && (
              <tr><td colSpan={10} className="ax-empty-row muted">{tr("appx.noRows")}</td></tr>
            )}
          </tbody>
        </table>
      </div>
      <div className="ax-under">
        <button className="small" onClick={() => edit((x) => ({ ...x, items: [...x.items, blankItem()] }))}><Plus />{tr("appx.addRow")}</button>
        <span className="grow" />
        <dl className="ax-totals">
          <dt>{tr("appx.sum")}</dt><dd>{money(sum)}</dd>
          <dt>{tr("appx.tax", { pct: qtyText(d.vat) })}</dt><dd>{money(tax)}</dd>
          <dt className="strong">{tr("appx.grand")}</dt><dd className="strong">{money(grand)}</dd>
        </dl>
      </div>
      {diff && (
        <div className="ax-note warn"><TriangleAlert />{tr("appx.totalDiff", { file: money(sheet!.total!), now: money(sum) })}</div>
      )}
      {paste && <PasteModal onClose={() => setPaste(false)} />}
    </Card>
  );
}

function PasteModal({ onClose }: { onClose: () => void }) {
  const tr = useT();
  const [text, setText] = useState("");
  const [err, setErr] = useState<string>();
  const busy = useAppx((s) => s.busy);
  const go = async () => {
    setErr(undefined);
    const r = await pasteSheet(text);
    if (r === true) onClose();
    else if (typeof r === "string") setErr(r);
  };
  return (
    <Modal title={tr("appx.pasteTitle")} onClose={onClose} width={720}
      footer={<>
        <span className="grow" />
        <button onClick={onClose}>{tr("common.cancel")}</button>
        <button className="primary" disabled={!text.trim() || !!busy} onClick={() => void go()}>
          {busy ? <span className="spinner" /> : <ClipboardPaste />}{tr("appx.pasteDo")}
        </button>
      </>}>
      <p className="muted ax-paste-hint">{tr("appx.pasteHint")}</p>
      <textarea className="ax-paste" autoFocus value={text} onChange={(e) => setText(e.target.value)}
        placeholder={tr("appx.pastePlaceholder")} aria-label={tr("appx.pasteTitle")} />
      {err && <div className="error-box ax-paste-err" role="alert">{err}</div>}
    </Modal>
  );
}

function ValueCard({ d }: { d: Draft }) {
  const tr = useT();
  const after = valueAfter(d);
  return (
    <Card n={3} title={tr("appx.value")} icon={<CircleCheck className="ax-ic-ok" />}>
      <div className="ax-grid">
        <Field label={tr("appx.before", { n: d.number || "…" })}>
          <div className="ax-money"><NumInput label={tr("appx.before", { n: d.number })} value={d.valueBefore}
            onChange={(n) => edit((x) => ({ ...x, valueBefore: Math.round(n) }))} /><span className="muted">VNĐ</span></div>
        </Field>
        <Field label={tr("appx.after", { n: d.number || "…" })}>
          <div className="ax-money ax-after"><b>{money(after)}</b><span className="muted">VNĐ</span></div>
        </Field>
      </div>
      <div className="muted small">{tr("appx.wordsNote")}</div>
    </Card>
  );
}

function BasesCard({ d }: { d: Draft }) {
  const tr = useT();
  const quick = useAppx((s) => s.quick);
  const left = quick.filter((q) => !d.bases.some((b) => b.trim() === q.trim()));
  return (
    <Card n={4} title={tr("appx.bases")} icon={<FileText className="ax-ic-muted" />}
      extra={left.length > 0 && (
        <Picker label={<><Plus />{tr("appx.quickBase")}</>} title={tr("appx.quickBase")} className="ax-quick"
          items={left.map((q, i) => ({ id: String(i), label: q.length > 110 ? `${q.slice(0, 110)}…` : q }))}
          onPick={(id) => edit((x) => ({ ...x, bases: [...x.bases, left[Number(id)]] }))} />
      )}>
      <LineList items={d.bases} prefix={() => "–"} addLabel={tr("appx.addBase")} removeLabel={tr("appx.removeBase")}
        onChange={(bases) => edit((x) => ({ ...x, bases }))} />
    </Card>
  );
}

function PartyBox({ p, i }: { p: Party; i: number }) {
  const tr = useT();
  const set = (q: Partial<Party>) => edit((x) => ({ ...x, parties: x.parties.map((y, j) => (j === i ? { ...y, ...q } : y)) }));
  return (
    <div className="ax-party">
      <div className="ax-grid two">
        <Field label={tr("appx.partyHead")}>
          <input type="text" value={p.head} onChange={(e) => set({ head: e.target.value })} />
        </Field>
        <Field label={tr("appx.partyName")}>
          <input type="text" value={p.name} onChange={(e) => set({ name: e.target.value })} />
        </Field>
      </div>
      <Field label={tr("appx.partyLines")}>
        <textarea className="ax-party-lines" value={p.lines.join("\n")}
          onChange={(e) => set({ lines: e.target.value.split("\n") })} />
      </Field>
    </div>
  );
}

function PartiesCard({ d }: { d: Draft }) {
  const tr = useT();
  return (
    <Card n={5} title={tr("appx.parties")} icon={<FileText className="ax-ic-muted" />}>
      <div className="ax-parties">
        {d.parties.map((p, i) => <PartyBox key={i} p={p} i={i} />)}
      </div>
      <div className="muted small">{tr("appx.partyHint")}</div>
    </Card>
  );
}

function TermsCard({ d }: { d: Draft }) {
  const tr = useT();
  const sign = (i: number, v: string) => edit((x) => ({ ...x, sign: [0, 1].map((j) => (j === i ? v : x.sign[j] ?? "")) }));
  return (
    <Card n={6} title={tr("appx.terms")} icon={<FileText className="ax-ic-muted" />}>
      <LineList items={d.terms} prefix={(i) => `3.${i + 1}`} addLabel={tr("appx.addTerm")} removeLabel={tr("appx.removeTerm")}
        onChange={(terms) => edit((x) => ({ ...x, terms }))} />
      <div className="ax-sign">
        <Field label={tr("appx.signLeft")}>
          <input type="text" value={d.sign[0] ?? ""} onChange={(e) => sign(0, e.target.value)} />
        </Field>
        <button className="icon-btn ax-swap" title={tr("appx.swapSign")} aria-label={tr("appx.swapSign")}
          onClick={() => edit((x) => ({ ...x, sign: [x.sign[1] ?? "", x.sign[0] ?? ""] }))}><ArrowLeftRight /></button>
        <Field label={tr("appx.signRight")}>
          <input type="text" value={d.sign[1] ?? ""} onChange={(e) => sign(1, e.target.value)} />
        </Field>
      </div>
    </Card>
  );
}

/* ───────── khung trang ───────── */

function Banners() {
  const tr = useT();
  const saved = useAppx((s) => s.saved);
  const saveError = useAppx((s) => s.saveError);
  const error = useAppx((s) => s.error);
  const [err, setErr] = useState<string>();
  useEffect(() => setErr(undefined), [saved]);
  const name = saved?.slice(Math.max(saved.lastIndexOf("\\"), saved.lastIndexOf("/")) + 1);
  return (
    <>
      {saved && (
        <div className="banner ok">
          <CircleCheck /><span className="grow">{tr("appx.saved", { name: name ?? "" })}</span>
          <button className="small" onClick={() => osOpen(saved, false).catch((e) => setErr(errText(e)))}><FileText />{tr("common.openFile")}</button>
          <button className="small" onClick={() => osOpen(saved, true).catch((e) => setErr(errText(e)))}><FolderOpen />{tr("common.openFolder")}</button>
        </div>
      )}
      {err && <div className="banner bad"><TriangleAlert />{err}</div>}
      {saveError && <div className="banner bad"><TriangleAlert />{saveError}</div>}
      {error && <div className="banner bad"><TriangleAlert /><span className="grow">{error}</span>
        <button className="icon-btn" title={tr("common.close")} aria-label={tr("common.close")}
          onClick={() => useAppx.setState({ error: undefined })}><X /></button></div>}
    </>
  );
}

function Editor({ d }: { d: Draft }) {
  const tr = useT();
  const saving = useAppx((s) => s.saving);
  const contract = useAppx((s) => s.contract);
  return (
    <div className="ax-work">
      <div className="ax-top">
        <div className="grow">
          <div className="ax-title">{tr("appx.title", { n: d.number || "…" })}</div>
          <div className="muted small ellipsis">{contract ? contract.name : tr("appx.noContract")}</div>
        </div>
        <button className="ghost" onClick={() => void reset()}><RotateCcw />{tr("appx.reset")}</button>
        <button className="primary" onClick={() => void save()} disabled={saving}>
          {saving ? <span className="spinner" /> : <Save />}{saving ? tr("common.saving") : tr("appx.save")}
        </button>
      </div>
      <Banners />
      <div className="ax-scroll">
        <div className="ax-inner">
          <ContractCard d={d} />
          <ItemsCard d={d} />
          <ValueCard d={d} />
          <BasesCard d={d} />
          <PartiesCard d={d} />
          <TermsCard d={d} />
        </div>
      </div>
    </div>
  );
}

function Start() {
  const tr = useT();
  const busy = useAppx((s) => s.busy);
  return (
    <div className="empty-page">
      <div className="empty-inner">
        <Banners />
        <EmptyHero kind="appx" icon={<FilePlus2 />} title={tr("appx.emptyTitle")} desc={tr("appx.emptyDesc")}
          actions={<>
            <button className="primary" onClick={() => void pickContract()} disabled={!!busy}>
              {busy === "contract" ? <span className="spinner" /> : <FolderOpen />}{tr("appx.pickContract")}
            </button>
            <button onClick={() => void pickSheet()} disabled={!!busy}>
              {busy === "sheet" ? <span className="spinner" /> : <FileSpreadsheet />}{tr("appx.pickExcel")}
            </button>
            <button className="ghost" onClick={() => void startBlank()} disabled={!!busy}><FilePlus2 />{tr("appx.blank")}</button>
          </>}>
          <div className="drop-hint"><Upload />{tr("appx.dropHint")}</div>
        </EmptyHero>
        <div className="card ax-steps">
          <div className="card-head"><span>{tr("appx.howTitle")}</span></div>
          <ol>
            <li>{tr("appx.how1")}</li>
            <li>{tr("appx.how2")}</li>
            <li>{tr("appx.how3")}</li>
          </ol>
        </div>
      </div>
    </div>
  );
}

export default function AppendixPage() {
  const draft = useAppx((s) => s.draft);
  const [drag, setDrag] = useState(false);
  const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files");
  return (
    <div className={`ax-page ${drag ? "file-drop" : ""}`}
      onDragOver={(e) => { if (hasFiles(e)) { e.preventDefault(); setDrag(true); } }}
      onDragLeave={(e) => { if (e.currentTarget === e.target) setDrag(false); }}
      onDrop={(e) => {
        if (!hasFiles(e)) return;
        e.preventDefault();
        setDrag(false);
        void dropFiles(e.dataTransfer.files);
      }}>
      {draft ? <Editor d={draft} /> : <Start />}
    </div>
  );
}
