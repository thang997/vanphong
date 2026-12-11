import { useEffect, useRef, useState, type ReactNode } from "react";
import { Check, RotateCcw, X } from "lucide-react";
import { DEFAULT_PROFILE, profileName, vn, type Profile } from "./api";
import { t, useT, type TKey } from "../../store/lang";

/** Hộp thoại đơn giản của trang Soát văn bản: nền mờ, Esc đóng, giữ Tab trong hộp, trả focus khi đóng. */
export function Modal({ title, onClose, children, footer, width = 520 }: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
  width?: number;
}) {
  const tr = useT();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const first = box.current?.querySelector<HTMLElement>("input, select, button.primary, button");
    first?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.preventDefault(); onClose(); }
      if (e.key === "Tab" && box.current) {
        const f = [...box.current.querySelectorAll<HTMLElement>("input, select, button, [tabindex]")].filter((x) => !x.hasAttribute("disabled"));
        if (!f.length) return;
        const i = f.indexOf(document.activeElement as HTMLElement);
        if (e.shiftKey && i <= 0) { e.preventDefault(); f[f.length - 1].focus(); }
        else if (!e.shiftKey && i === f.length - 1) { e.preventDefault(); f[0].focus(); }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => { window.removeEventListener("keydown", onKey, true); prev?.focus?.(); };
  }, [onClose]);
  return (
    <div className="rv-modal-back" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div ref={box} className="rv-modal" role="dialog" aria-modal="true" aria-label={title} style={{ width }}>
        <div className="rv-modal-head">
          <h3>{title}</h3>
          <button className="icon-btn" onClick={onClose} title={tr("common.close")} aria-label={tr("common.close")}><X /></button>
        </div>
        <div className="rv-modal-body">{children}</div>
        <div className="rv-modal-foot">{footer}</div>
      </div>
    </div>
  );
}

/** Hỏi xác nhận (đóng file khi còn lỗi đã duyệt chưa lưu…). */
export function Confirm({ title, text, ok, onOk, onCancel }: {
  title: string; text: ReactNode; ok: ReactNode; onOk: () => void; onCancel: () => void;
}) {
  const tr = useT();
  return (
    <Modal title={title} onClose={onCancel} width={440} footer={
      <>
        <span className="grow" />
        <button onClick={onCancel}><X />{tr("common.cancel")}</button>
        <button className="primary" onClick={onOk}>{ok}</button>
      </>
    }>
      <p className="rv-confirm-text">{text}</p>
    </Modal>
  );
}

/** Tên mẫu để lưu: bỏ trống → "Mẫu riêng"; tên mẫu chung đã dịch → giữ tên gốc (hiện theo ngôn ngữ). */
const storedName = (name: string) => {
  const n = name.trim();
  if (!n) return t("review.customName");
  return n === profileName(DEFAULT_PROFILE) ? DEFAULT_PROFILE.name : n;
};

const FONTS = ["Times New Roman", "Arial", "Calibri", "Tahoma", "Cambria", "Verdana"];
const SPACINGS = [0, 1, 1.15, 1.2, 1.3, 1.5, 2];

/** "Đổi mẫu": sửa mẫu định dạng (lưu lại cho lần sau). */
export function ProfileModal({ value, onSave, onClose }: { value: Profile; onSave: (p: Profile) => void; onClose: () => void }) {
  const tr = useT();
  const [p, setP] = useState<Profile>(() => ({ ...value, name: profileName(value) }));
  const set = <K extends keyof Profile>(k: K, v: Profile[K]) => setP((x) => ({ ...x, [k]: v }));
  const num = (k: "size" | "marginTop" | "marginBottom" | "marginLeft" | "marginRight", min: number, max: number, step = 1) => (
    <input type="number" min={min} max={max} step={step} value={p[k]}
      onChange={(e) => {
        const v = Number(e.target.value.replace(",", "."));
        if (Number.isFinite(v)) set(k, v);
      }} />
  );
  const check = (k: "paperA4" | "justify" | "normalizeSize" | "unifyFonts" | "removeColors" | "removeHighlight", label: TKey) => (
    <label className="rv-check">
      <input type="checkbox" checked={p[k]} onChange={(e) => set(k, e.target.checked)} />
      <span>{tr(label)}</span>
    </label>
  );
  const valid = p.font.trim() !== "" && p.size >= 6 && p.size <= 72
    && [p.marginTop, p.marginBottom, p.marginLeft, p.marginRight].every((m) => m >= 0 && m <= 80);
  return (
    <Modal title={tr("review.profileTitle")} onClose={onClose} width={560} footer={
      <>
        <button className="ghost" onClick={() => setP({ ...DEFAULT_PROFILE, name: profileName(DEFAULT_PROFILE) })}><RotateCcw />{tr("review.resetProfile", { name: profileName(DEFAULT_PROFILE) })}</button>
        <span className="grow" />
        <button onClick={onClose}><X />{tr("common.cancel")}</button>
        <button className="primary" disabled={!valid} onClick={() => onSave({ ...p, font: p.font.trim(), name: storedName(p.name) })}>
          <Check />{tr("common.apply")}
        </button>
      </>
    }>
      <div className="rv-form">
        <label className="rv-field wide">
          <span>{tr("review.fName")}</span>
          <input type="text" value={p.name} onChange={(e) => set("name", e.target.value)} />
        </label>
        <label className="rv-field">
          <span>{tr("review.fFont")}</span>
          <input type="text" list="rv-fonts" value={p.font} onChange={(e) => set("font", e.target.value)} />
          <datalist id="rv-fonts">{FONTS.map((f) => <option key={f} value={f} />)}</datalist>
        </label>
        <label className="rv-field">
          <span>{tr("review.fSize")}</span>
          {num("size", 6, 72, 0.5)}
        </label>
        <label className="rv-field">
          <span>{tr("review.fSpacing")}</span>
          <select value={p.lineSpacing} onChange={(e) => set("lineSpacing", Number(e.target.value))}>
            {SPACINGS.map((s) => <option key={s} value={s}>{s === 0 ? tr("review.keepAsIs") : vn(s)}</option>)}
          </select>
        </label>
        <div className="rv-field">
          <span>{tr("review.fMargins")}</span>
          <div className="rv-margins">
            <label>{tr("review.mTop")} {num("marginTop", 0, 80)}</label>
            <label>{tr("review.mBottom")} {num("marginBottom", 0, 80)}</label>
            <label>{tr("review.mLeft")} {num("marginLeft", 0, 80)}</label>
            <label>{tr("review.mRight")} {num("marginRight", 0, 80)}</label>
          </div>
        </div>
        <div className="rv-field wide rv-checks">
          {check("paperA4", "review.cA4")}
          {check("justify", "review.cJustify")}
          {check("normalizeSize", "review.cSize")}
          {check("unifyFonts", "review.cFonts")}
          {check("removeColors", "review.cColors")}
          {check("removeHighlight", "review.cHighlight")}
        </div>
        <p className="muted small wide">{tr("review.profileNote")}</p>
      </div>
    </Modal>
  );
}
