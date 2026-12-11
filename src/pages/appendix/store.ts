import { create } from "zustand";
import { t } from "../../store/lang";
import { confirmDialog } from "../../ui/confirm";
import { errText, fileToBase64 } from "../review/api";
import {
  getDefaults, readContract, readPaste, readSheet, saveAppendix, totals,
  type Defaults, type Draft, type Sheet, type Source,
} from "./api";

export interface SheetInfo { name: string; sheet: string; total: number | null; vat: number | null }

interface St {
  defaults?: Defaults;
  /** Chưa có → màn hình bắt đầu. */
  draft?: Draft;
  contract?: { name: string; path: string | null; missing: string[] };
  quick: string[];
  sheet?: SheetInfo;
  busy?: "contract" | "sheet";
  error?: string;
  saving: boolean;
  saved?: string;
  saveError?: string;
}

export const useAppx = create<St>(() => ({ quick: [], saving: false }));
const get = useAppx.getState;
const set = useAppx.setState;

async function defaults() {
  const d = get().defaults ?? (await getDefaults());
  if (!get().defaults) set({ defaults: d });
  return d;
}

/** Sửa bản nháp (mọi thay đổi xoá thông báo "đã lưu" cũ). */
export function edit(fn: (d: Draft) => Draft) {
  const d = get().draft;
  if (d) set({ draft: fn(d), saved: undefined, saveError: undefined });
}

export async function startBlank() {
  const d = await defaults();
  set({ draft: structuredClone(d.draft), quick: d.quick, contract: undefined, error: undefined });
}

const xlsxRe = /\.xlsx$/i;
const docxRe = /\.docx$/i;

async function loadContract(source: Source) {
  set({ busy: "contract", error: undefined });
  try {
    const c = await readContract(source);
    const old = get().draft;
    // bảng hàng hoá đã nhập trước đó (từ Excel) giữ nguyên
    const draft = old && old.items.length ? { ...c.draft, items: old.items, vat: get().sheet?.vat ?? c.draft.vat } : c.draft;
    set({ draft, quick: c.quick, contract: { name: c.name, path: c.path, missing: c.missing }, busy: undefined, saved: undefined });
  } catch (e) {
    set({ busy: undefined, error: errText(e) });
  }
}

/** Nạp bảng hàng hoá. `inline`: lỗi trả về cho nơi gọi (hộp thoại dán) thay vì hiện dải báo lỗi. */
async function applySheet(load: () => Promise<Sheet>, name: string, inline = false): Promise<true | false | string> {
  const cur = get().draft;
  if (cur && cur.items.some((it) => it.name.trim())) {
    const ok = await confirmDialog({
      title: t("appx.replaceTitle"),
      message: t("appx.replaceText", { count: cur.items.length }),
      confirmLabel: t("appx.replace"),
      danger: false,
    });
    if (!ok) return false;
  }
  set({ busy: "sheet", error: undefined });
  try {
    const s = await load();
    if (!get().draft) await startBlank();
    edit((d) => ({ ...d, items: s.items, vat: s.vat ?? d.vat }));
    set({ busy: undefined, sheet: { name, sheet: s.sheet, total: s.total, vat: s.vat } });
    return true;
  } catch (e) {
    set({ busy: undefined, error: inline ? undefined : errText(e) });
    return inline ? errText(e) : false;
  }
}

export async function pickContract() {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({ title: t("appx.pickContract"), filters: [{ name: "Word", extensions: ["docx"] }] });
  if (typeof p === "string") await loadContract({ path: p });
}

export async function pickSheet() {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({ title: t("appx.pickExcel"), filters: [{ name: "Excel", extensions: ["xlsx"] }] });
  if (typeof p === "string") await applySheet(() => readSheet({ path: p }), p.slice(Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/")) + 1));
}

export const pasteSheet = (text: string) => applySheet(() => readPaste(text), t("appx.pasted"), true);

/** File kéo-thả vào trang: .docx = hợp đồng, .xlsx = bảng khối lượng. Trả về false nếu không có file dùng được. */
export async function dropFiles(files: FileList) {
  const list = Array.from(files);
  const doc = list.find((f) => docxRe.test(f.name));
  const xl = list.find((f) => xlsxRe.test(f.name));
  if (!doc && !xl) {
    set({ error: t("appx.dropWrong") });
    return;
  }
  if (doc) await loadContract({ data: await fileToBase64(doc), name: doc.name });
  if (xl) {
    const data = await fileToBase64(xl);
    await applySheet(() => readSheet({ data, name: xl.name }), xl.name);
  }
}

/** Làm lại từ đầu (hỏi trước — mất mọi chỗ đã nhập). */
export async function reset() {
  const ok = await confirmDialog({ title: t("appx.resetTitle"), message: t("appx.resetText"), confirmLabel: t("appx.reset") });
  if (ok) set({ draft: undefined, contract: undefined, sheet: undefined, error: undefined, saved: undefined, saveError: undefined });
}

export const valueAfter = (d: Draft) => {
  const { grand } = totals(d.items, d.vat);
  return d.decrease ? d.valueBefore - grand : d.valueBefore + grand;
};

function suggested(): string {
  const { contract, draft } = get();
  const n = (draft?.number || "01").replace(/[\\/:*?"<>|]/g, "-");
  const p = contract?.path;
  const base = (contract?.name || t("appx.defaultFile")).replace(/\.docx$/i, "");
  if (!p) return `${base}-PL${n}.docx`;
  const dir = p.slice(0, Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/")) + 1);
  return `${dir}${base}-PL${n}.docx`;
}

export async function save() {
  const d = get().draft;
  if (!d || get().saving) return;
  if (!d.items.some((it) => it.name.trim())) {
    set({ saveError: t("appx.noItems"), saved: undefined });
    return;
  }
  const { save: dlg } = await import("@tauri-apps/plugin-dialog");
  const out = await dlg({ title: t("appx.save"), defaultPath: suggested(), filters: [{ name: "Word", extensions: ["docx"] }] });
  if (!out) return;
  const target = /\.docx$/i.test(out) ? out : `${out}.docx`;
  const src = get().contract?.path ?? null;
  if (src && src.toLowerCase() === target.toLowerCase()) {
    set({ saveError: t("appx.noOverwrite"), saved: undefined });
    return;
  }
  set({ saving: true, saveError: undefined, saved: undefined });
  try {
    const clean: Draft = { ...d, items: d.items.filter((it) => it.name.trim()) };
    await saveAppendix(clean, target, src);
    set({ saving: false, saved: target });
  } catch (e) {
    set({ saving: false, saveError: errText(e) });
  }
}

// nạp sẵn mẫu (câu dẫn Điều 1, căn cứ hay dùng) khi trang mở
void defaults().catch(() => {});
