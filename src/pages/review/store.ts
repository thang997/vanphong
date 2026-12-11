import { create } from "zustand";
import { addRecent, baseName } from "../../store/recent";
import { t } from "../../store/lang";
import {
  analyze, closeDoc, DEFAULT_PROFILE, errText, fileToBase64, saveReviewed,
  type Profile, type Report, type SaveResult, type Source,
} from "./api";

export type Decision = "fix" | "skip";

export interface Doc {
  key: string;
  name: string;
  path?: string;
  /** File kéo-thả (không có đường dẫn) — giữ để thử lại khi lỗi. */
  file?: File;
  report?: Report;
  loading: boolean;
  error?: string;
  decisions: Record<string, Decision>;
  /** Lỗi đang chọn (tô sáng ở trang xem trước + danh sách). */
  sel?: string;
  saving?: boolean;
  saved?: SaveResult;
  saveError?: string;
}

const PROFILE_KEY = "vanphong.review.profile";

function loadProfile(): Profile {
  try {
    const p = JSON.parse(localStorage.getItem(PROFILE_KEY) ?? "null") as Partial<Profile> | null;
    // mẫu mặc định lưu từ bản cũ → dùng thông số mặc định mới; mẫu riêng của người dùng giữ nguyên
    if (!p || (p.name === DEFAULT_PROFILE.name && p.rev !== DEFAULT_PROFILE.rev)) return DEFAULT_PROFILE;
    return { ...DEFAULT_PROFILE, ...p };
  } catch {
    return DEFAULT_PROFILE;
  }
}

interface ReviewState {
  docs: Doc[];
  active: string | null;
  profile: Profile;
}

export const useReview = create<ReviewState>(() => ({ docs: [], active: null, profile: loadProfile() }));

const get = () => useReview.getState();
const patch = (key: string, p: Partial<Doc> | ((d: Doc) => Partial<Doc>)) =>
  useReview.setState((s) => ({
    docs: s.docs.map((d) => (d.key === key ? { ...d, ...(typeof p === "function" ? p(d) : p) } : d)),
  }));

let seq = 0;

async function run(key: string, source: Source) {
  patch(key, { loading: true, error: undefined });
  try {
    const report = await analyze(source, get().profile);
    patch(key, { report, loading: false, name: report.name });
    return true;
  } catch (e) {
    patch(key, { loading: false, error: errText(e) });
    return false;
  }
}

/** Mở file theo đường dẫn (hộp thoại chọn file, Trang chủ, Explorer). Lỗi → ném ra để Trang chủ bỏ khỏi "gần đây". */
export async function openPath(path: string) {
  const open = get().docs.find((d) => d.path?.toLowerCase() === path.toLowerCase());
  if (open) {
    useReview.setState({ active: open.key });
    if (!open.error) return;
    const ok = await run(open.key, { path });
    if (!ok) throw new Error(get().docs.find((d) => d.key === open.key)?.error);
    return;
  }
  const key = `k${++seq}`;
  useReview.setState((s) => ({
    docs: [...s.docs, { key, name: baseName(path), path, loading: true, decisions: {} }],
    active: key,
  }));
  const ok = await run(key, { path });
  if (!ok) throw new Error(get().docs.find((d) => d.key === key)?.error);
  addRecent(path, "docx");
}

/** File kéo-thả vào cửa sổ: WebView không cho biết đường dẫn → gửi nội dung. */
export async function openDroppedFile(file: File) {
  const key = `k${++seq}`;
  useReview.setState((s) => ({
    docs: [...s.docs, { key, name: file.name, file, loading: true, decisions: {} }],
    active: key,
  }));
  try {
    const data = await fileToBase64(file);
    await run(key, { data, name: file.name });
  } catch (e) {
    patch(key, { loading: false, error: errText(e) });
  }
}

export async function retry(key: string) {
  const d = get().docs.find((x) => x.key === key);
  if (!d) return;
  if (d.report) await run(key, { id: d.report.id, path: d.path });
  else if (d.path) await run(key, { path: d.path });
  else if (d.file) await run(key, { data: await fileToBase64(d.file), name: d.file.name });
}

export function closeTab(key: string) {
  const s = get();
  const i = s.docs.findIndex((d) => d.key === key);
  if (i < 0) return;
  const d = s.docs[i];
  if (d.report) void closeDoc(d.report.id);
  const docs = s.docs.filter((x) => x.key !== key);
  const active = s.active === key ? (docs[i] ?? docs[i - 1])?.key ?? null : s.active;
  useReview.setState({ docs, active });
}

export const setActive = (key: string) => useReview.setState({ active: key });
export const select = (key: string, id: string | undefined) => patch(key, { sel: id });

export function decide(key: string, id: string, d: Decision | null) {
  patch(key, (doc) => {
    const decisions = { ...doc.decisions };
    if (d) decisions[id] = d;
    else delete decisions[id];
    return { decisions, saved: undefined, saveError: undefined };
  });
}

/** "Sửa tất cả": mọi lỗi chưa duyệt mà sửa tự động được. */
export function fixAll(key: string) {
  patch(key, (doc) => {
    const decisions = { ...doc.decisions };
    for (const is of doc.report?.issues ?? []) if (is.fixable && !decisions[is.id]) decisions[is.id] = "fix";
    return { decisions, saved: undefined, saveError: undefined };
  });
}

/** Đổi mẫu → lưu lại và soát lại mọi file đang mở (lỗi chính tả giữ nguyên quyết định vì nội dung không đổi). */
export async function setProfile(p: Profile) {
  useReview.setState({ profile: p });
  try { localStorage.setItem(PROFILE_KEY, JSON.stringify(p)); } catch { /* bỏ qua */ }
  await Promise.all(get().docs.filter((d) => d.report || d.path).map((d) => retry(d.key)));
}

/** Tên gợi ý khi lưu: `<tên>-da-soat.docx` cạnh file gốc. */
export function suggestedOut(d: Doc) {
  const src = d.path ?? d.name;
  return src.replace(/\.docx$/i, "") + "-da-soat.docx";
}

export async function saveDoc(key: string) {
  const d = get().docs.find((x) => x.key === key);
  if (!d?.report || d.saving) return;
  const { save } = await import("@tauri-apps/plugin-dialog");
  const out = await save({
    title: t("review.saveReviewed"),
    defaultPath: suggestedOut(d),
    filters: [{ name: "Word", extensions: ["docx"] }],
  });
  if (!out) return;
  const target = /\.docx$/i.test(out) ? out : `${out}.docx`;
  if (d.path && target.toLowerCase() === d.path.toLowerCase()) {
    patch(key, { saveError: t("review.noOverwrite"), saved: undefined });
    return;
  }
  const accept = Object.entries(d.decisions).filter(([, v]) => v === "fix").map(([k]) => k);
  patch(key, { saving: true, saveError: undefined, saved: undefined });
  try {
    const saved = await saveReviewed(d.report.id, target, get().profile, accept);
    patch(key, { saving: false, saved });
  } catch (e) {
    patch(key, { saving: false, saveError: errText(e) });
  }
}
