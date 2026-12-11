import { useState } from "react";
import { Check, RotateCcw, X } from "lucide-react";
import { DEFAULT_PROFILE, profileName, vn, type Profile } from "./api";
import { t, useT, type TKey } from "../../store/lang";
import { Modal } from "../../ui/Modal";
import { Picker } from "../../ui/Picker";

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
  const spacingLabel = (s: number) => (s === 0 ? tr("review.keepAsIs") : vn(s));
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
          <input type="text" autoFocus value={p.name} onChange={(e) => set("name", e.target.value)} />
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
        <div className="rv-field">
          <span>{tr("review.fSpacing")}</span>
          <Picker className="rv-picker" label={spacingLabel(p.lineSpacing)} title={tr("review.fSpacing")}
            items={SPACINGS.map((s) => ({ id: String(s), label: spacingLabel(s), selected: s === p.lineSpacing }))}
            onPick={(id) => set("lineSpacing", Number(id))} />
        </div>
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
