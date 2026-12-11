import { useEffect, useRef, useState, type ReactNode } from "react";
import { Check, RotateCcw, X } from "lucide-react";
import { DEFAULT_PROFILE, type Profile } from "./api";

/** Hộp thoại đơn giản của trang Soát văn bản: nền mờ, Esc đóng, giữ Tab trong hộp, trả focus khi đóng. */
export function Modal({ title, onClose, children, footer, width = 520 }: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
  width?: number;
}) {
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
          <button className="icon-btn" onClick={onClose} title="Đóng" aria-label="Đóng"><X /></button>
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
  return (
    <Modal title={title} onClose={onCancel} width={440} footer={
      <>
        <span className="grow" />
        <button onClick={onCancel}><X />Huỷ</button>
        <button className="primary" onClick={onOk}>{ok}</button>
      </>
    }>
      <p className="rv-confirm-text">{text}</p>
    </Modal>
  );
}

const FONTS = ["Times New Roman", "Arial", "Calibri", "Tahoma", "Cambria", "Verdana"];
const SPACINGS = [0, 1, 1.15, 1.2, 1.3, 1.5, 2];

/** "Đổi mẫu": sửa mẫu định dạng (lưu lại cho lần sau). */
export function ProfileModal({ value, onSave, onClose }: { value: Profile; onSave: (p: Profile) => void; onClose: () => void }) {
  const [p, setP] = useState<Profile>(value);
  const set = <K extends keyof Profile>(k: K, v: Profile[K]) => setP((x) => ({ ...x, [k]: v }));
  const num = (k: "size" | "marginTop" | "marginBottom" | "marginLeft" | "marginRight", min: number, max: number, step = 1) => (
    <input type="number" min={min} max={max} step={step} value={p[k]}
      onChange={(e) => {
        const v = Number(e.target.value.replace(",", "."));
        if (Number.isFinite(v)) set(k, v);
      }} />
  );
  const check = (k: "paperA4" | "justify" | "normalizeSize" | "unifyFonts" | "removeColors" | "removeHighlight", label: string) => (
    <label className="rv-check">
      <input type="checkbox" checked={p[k]} onChange={(e) => set(k, e.target.checked)} />
      <span>{label}</span>
    </label>
  );
  const valid = p.font.trim() !== "" && p.size >= 6 && p.size <= 72
    && [p.marginTop, p.marginBottom, p.marginLeft, p.marginRight].every((m) => m >= 0 && m <= 80);
  return (
    <Modal title="Đổi mẫu định dạng" onClose={onClose} width={560} footer={
      <>
        <button className="ghost" onClick={() => setP(DEFAULT_PROFILE)}><RotateCcw />Về mẫu "Hợp đồng chung"</button>
        <span className="grow" />
        <button onClick={onClose}><X />Huỷ</button>
        <button className="primary" disabled={!valid} onClick={() => onSave({ ...p, font: p.font.trim(), name: p.name.trim() || "Mẫu riêng" })}>
          <Check />Áp dụng
        </button>
      </>
    }>
      <div className="rv-form">
        <label className="rv-field wide">
          <span>Tên mẫu</span>
          <input type="text" value={p.name} onChange={(e) => set("name", e.target.value)} />
        </label>
        <label className="rv-field">
          <span>Font chữ</span>
          <input type="text" list="rv-fonts" value={p.font} onChange={(e) => set("font", e.target.value)} />
          <datalist id="rv-fonts">{FONTS.map((f) => <option key={f} value={f} />)}</datalist>
        </label>
        <label className="rv-field">
          <span>Cỡ chữ thân bài (pt)</span>
          {num("size", 6, 72, 0.5)}
        </label>
        <label className="rv-field">
          <span>Giãn dòng</span>
          <select value={p.lineSpacing} onChange={(e) => set("lineSpacing", Number(e.target.value))}>
            {SPACINGS.map((s) => <option key={s} value={s}>{s === 0 ? "Giữ nguyên" : String(s).replace(".", ",")}</option>)}
          </select>
        </label>
        <div className="rv-field">
          <span>Lề (mm)</span>
          <div className="rv-margins">
            <label>Trên {num("marginTop", 0, 80)}</label>
            <label>Dưới {num("marginBottom", 0, 80)}</label>
            <label>Trái {num("marginLeft", 0, 80)}</label>
            <label>Phải {num("marginRight", 0, 80)}</label>
          </div>
        </div>
        <div className="rv-field wide rv-checks">
          {check("paperA4", "Đổi khổ giấy sang A4 (giữ hướng dọc / ngang)")}
          {check("justify", "Căn đều hai bên đoạn văn (giữ nguyên đoạn căn giữa, căn phải như tiêu đề, chữ ký)")}
          {check("normalizeSize", "Đưa cỡ chữ thân bài về cỡ trên (giữ cỡ chữ tiêu đề và trong bảng)")}
          {check("unifyFonts", "Gộp toàn bộ về một font (trừ font ký hiệu như Wingdings)")}
          {check("removeColors", "Bỏ màu chữ (về màu đen)")}
          {check("removeHighlight", "Bỏ tô nền, tô sáng chữ")}
        </div>
        <p className="muted small wide">Mẫu chỉ đổi cách trình bày, không đổi chữ nào trong văn bản. Mẫu được nhớ cho lần sau.</p>
      </div>
    </Modal>
  );
}
