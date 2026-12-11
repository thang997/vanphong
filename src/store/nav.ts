import { create } from "zustand";

export type Page = "home" | "pdf" | "review" | "appendix" | "settings";

interface Nav {
  page: Page;
  /** Trang đã từng mở (giữ trong DOM để không mất trạng thái khi chuyển trang). */
  mounted: Page[];
  go: (p: Page) => void;
}

export const useNav = create<Nav>((set) => ({
  page: "home",
  mounted: ["home"],
  go: (page) => set((s) => ({ page, mounted: s.mounted.includes(page) ? s.mounted : [...s.mounted, page] })),
}));

/* ── Mở file theo loại: mỗi trang đăng ký hàm mở của nó khi nạp ── */
export type FileKind = "pdf" | "docx";
type Opener = (path: string) => Promise<void>;
const openers: Partial<Record<FileKind, Opener>> = {};
const waiting: Partial<Record<FileKind, string[]>> = {};

export function registerOpener(kind: FileKind, fn: Opener) {
  openers[kind] = fn;
  const q = waiting[kind];
  if (q?.length) { waiting[kind] = []; for (const p of q) void fn(p).catch(() => {}); }
}

export const kindOf = (path: string): FileKind | null =>
  /\.pdf$/i.test(path) ? "pdf" : /\.docx$/i.test(path) ? "docx" : null;

const pageOf: Record<FileKind, Page> = { pdf: "pdf", docx: "review" };

/** Mở một file: chuyển sang đúng trang; trang chưa nạp thì xếp hàng chờ nó đăng ký. */
export async function openFile(path: string) {
  const kind = kindOf(path);
  if (!kind) return;
  useNav.getState().go(pageOf[kind]);
  const fn = openers[kind];
  if (fn) await fn(path);
  else (waiting[kind] ??= []).push(path);
}

/* ── File kéo-thả: WebView không cho biết đường dẫn → trang mở từ byte (File) ── */
type Dropper = (file: File) => Promise<void>;
const droppers: Partial<Record<FileKind, Dropper>> = {};
const dropWaiting: Partial<Record<FileKind, File[]>> = {};

export function registerDropper(kind: FileKind, fn: Dropper) {
  droppers[kind] = fn;
  const q = dropWaiting[kind];
  if (q?.length) { dropWaiting[kind] = []; for (const f of q) void fn(f).catch(() => {}); }
}

/** Nhận danh sách file thả vào cửa sổ: chuyển sang trang của file đầu tiên, mỗi file giao cho trang tương ứng. */
export function openDropped(files: FileList | File[]) {
  let first = true;
  for (const f of Array.from(files)) {
    const kind = kindOf(f.name);
    if (!kind) continue;
    if (first) { useNav.getState().go(pageOf[kind]); first = false; }
    const fn = droppers[kind];
    if (fn) void fn(f).catch(() => {});
    else (dropWaiting[kind] ??= []).push(f);
  }
}

/** Hộp thoại chọn file (PDF / Word / cả hai). */
export async function pickFiles(kinds: FileKind[] = ["pdf", "docx"]) {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const filters = [
    ...(kinds.length > 1 ? [{ name: "PDF, Word", extensions: kinds.map((k) => k) }] : []),
    ...(kinds.includes("pdf") ? [{ name: "PDF", extensions: ["pdf"] }] : []),
    ...(kinds.includes("docx") ? [{ name: "Word", extensions: ["docx"] }] : []),
  ];
  const picked = await open({ multiple: true, filters });
  const list = Array.isArray(picked) ? picked : picked ? [picked] : [];
  for (const p of list) await openFile(p).catch(() => {});
}
