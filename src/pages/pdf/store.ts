import { useSyncExternalStore } from "react";
import { create } from "zustand";
import { addRecent, baseName } from "../../store/recent";
import { toast } from "../../ui/toast";
import { pdfApi } from "./api";

/* ── Tab: mỗi file một tab (thanh tab nhẹ phía trên tài liệu) ── */
export interface PdfTabInfo { id: string; title: string; path: string }
interface Tabs {
  tabs: PdfTabInfo[];
  active: string | null;
  open: (t: PdfTabInfo) => void;
  close: (id: string) => void;
  setActive: (id: string) => void;
}
export const useTabs = create<Tabs>((set) => ({
  tabs: [],
  active: null,
  open: (t) => set((s) => ({ tabs: s.tabs.some((x) => x.id === t.id) ? s.tabs : [...s.tabs, t], active: t.id })),
  close: (id) => set((s) => {
    const i = s.tabs.findIndex((x) => x.id === id);
    if (i < 0) return s;
    const tabs = s.tabs.filter((x) => x.id !== id);
    const active = s.active === id ? (tabs[i] ?? tabs[i - 1])?.id ?? null : s.active;
    return { tabs, active };
  }),
  setActive: (id) => set({ active: id }),
}));

/** Nội dung file của từng tab. */
export interface PdfDoc {
  /** Byte của file. File CÓ đường dẫn: chỉ giữ tới khi pdf.js nhận (chuyển hẳn sang worker, không chép) — sau đó
   *  undefined, cần lại thì đọc từ đĩa (`docBytes`). File kéo-thả: giữ suốt (không có nơi đọc lại). */
  bytes?: Uint8Array;
  name: string;
  /** Đường dẫn trên đĩa (file kéo-thả không có). */
  path?: string;
}
const docs = new Map<string, PdfDoc>();
export const getDoc = (tabId: string) => docs.get(tabId);

// Đóng tab → bỏ byte của file khỏi RAM.
useTabs.subscribe((s, prev) => {
  if (s.tabs === prev.tabs) return;
  const open = new Set(s.tabs.map((x) => x.id));
  for (const id of [...docs.keys()]) if (!open.has(id)) docs.delete(id);
});

/** Byte của tài liệu: còn trong RAM thì dùng, không thì đọc lại từ đĩa. */
export async function docBytes(d: PdfDoc): Promise<Uint8Array> {
  if (d.bytes) return d.bytes;
  if (!d.path) throw new Error("Không còn dữ liệu file");
  return new Uint8Array(await pdfApi.read(d.path));
}

/** Kiểm chữ ký: file có đường dẫn → Rust đọc thẳng từ đĩa; kéo-thả → gửi byte. */
export const verifyDoc = (d: PdfDoc) => (d.path ? pdfApi.verifyPath(d.path) : pdfApi.verify(d.bytes ?? new Uint8Array()));

const uid = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 6);

/** Mở một file đã có byte (đọc từ đĩa, kéo-thả, hoặc "bản lúc ký"). */
export function openPdfBytes(bytes: Uint8Array, name: string, path?: string) {
  const st = useTabs.getState();
  const id = path ? `pdf:${path.toLowerCase()}` : `pdf:mem:${uid()}`;
  // Tab cùng file đã mở → đóng rồi mở lại để nạp nội dung mới (file có thể đã đổi trên đĩa).
  if (st.tabs.some((x) => x.id === id)) st.close(id);
  docs.set(id, { bytes, name, path });
  if (path) addRecent(path, "pdf");
  // Tab giữ cùng id → PdfTab thấy `doc` mới và tự nạp lại (huỷ tài liệu pdf.js cũ).
  useTabs.getState().open({ id, title: name, path: path ?? "" });
}

export async function openPdfPath(path: string) {
  try {
    const buf = await pdfApi.read(path);
    openPdfBytes(new Uint8Array(buf), baseName(path), path);
  } catch (e) {
    toast(`Không mở được ${baseName(path)}`, "bad", String(e));
    throw e;
  }
}

export async function openPdfDialog() {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
  const list = Array.isArray(picked) ? picked : picked ? [picked] : [];
  for (const p of list) await openPdfPath(p).catch(() => {});
}

/** File kéo-thả (WebView không cho biết đường dẫn → giữ byte trong RAM). */
export async function openDroppedFile(f: File) {
  if (!/\.pdf$/i.test(f.name) && f.type !== "application/pdf") return;
  openPdfBytes(new Uint8Array(await f.arrayBuffer()), f.name);
}

/* ── Luồng "đặt làm app mở PDF mặc định" (dùng chung thẻ ở màn hình trống + menu của tab) ── */
/** `busy` = đang chờ hộp thoại Windows; `guide` = hộp thoại đóng mà chưa là mặc định → đã mở Settings, hiện hướng dẫn. */
export interface DefaultFlow { busy: boolean; guide: boolean }
let flow: DefaultFlow = { busy: false, guide: false };
const flowSubs = new Set<() => void>();
const setFlow = (f: Partial<DefaultFlow>) => { flow = { ...flow, ...f }; flowSubs.forEach((fn) => fn()); };
export const useDefaultFlow = () =>
  useSyncExternalStore((cb) => { flowSubs.add(cb); return () => { flowSubs.delete(cb); }; }, () => flow);
/** Đã thành mặc định (đọc lại khi quay về app) → tắt hướng dẫn. */
export const defaultDoneSeen = () => { if (flow.guide) setFlow({ guide: false }); };

export const DEV_DEFAULT_NOTE = "Đang chạy bản thử nghiệm (npm run app:dev): đăng ký trỏ tới bản chạy thử, chỉ mở được khi bản này còn chạy. Hãy đặt mặc định từ bản đã cài.";

/** Đặt Văn Phòng làm app mở PDF: đăng ký + hộp thoại "How do you want to open" của Windows (OpenWith.exe, chờ đóng).
 *  Chưa thành mặc định (bấm ra ngoài / không tick "Always") → mở Settings → Default apps + hiện hướng dẫn từng bước. */
export async function setDefaultPdfApp(file?: string) {
  if (flow.busy) return null;
  setFlow({ busy: true });
  try {
    const st = await pdfApi.registerDefault(file);
    if (st.isDefault) {
      setFlow({ busy: false, guide: false });
      toast("Văn Phòng đã là app mặc định mở file PDF.");
    } else {
      setFlow({ busy: false, guide: true });
      toast("Chưa đổi app mở PDF mặc định", "warn", "Đã mở Cài đặt của Windows — làm theo hướng dẫn trong thẻ \"App mở PDF mặc định\".");
      await pdfApi.openSettings().catch(() => {});
    }
    if (st.dev) toast("Bản thử nghiệm", "warn", DEV_DEFAULT_NOTE);
    return st;
  } catch (e) {
    setFlow({ busy: false });
    toast("Không đặt được app mặc định", "bad", String(e));
    return null;
  }
}

/* ── Danh sách tin cậy thay đổi → mọi tab kiểm lại chữ ký ── */
let trustVer = 0;
const trustSubs = new Set<() => void>();
export const bumpTrust = () => { trustVer++; trustSubs.forEach((f) => f()); };
export const useTrustVersion = () =>
  useSyncExternalStore((cb) => { trustSubs.add(cb); return () => { trustSubs.delete(cb); }; }, () => trustVer);

/** Chứng thư DER base64 → PEM (để lưu .cer). */
export function derToPem(b64: string) {
  return `-----BEGIN CERTIFICATE-----\n${b64.match(/.{1,64}/g)?.join("\n") ?? b64}\n-----END CERTIFICATE-----\n`;
}

export const fmtTime = (sec: number | null | undefined) =>
  sec ? new Date(sec * 1000).toLocaleString("vi-VN", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" }) : "—";
