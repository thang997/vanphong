import { useSyncExternalStore } from "react";
import { Check, CircleX, Info, TriangleAlert } from "lucide-react";
import { t } from "../store/lang";

/**
 * Thông báo nhỏ góc dưới cửa sổ (một cái một lúc, `<ToastHost/>` đặt ở App): kết quả "đã copy", "đã lưu…", lỗi
 * không gắn với chỗ nào cụ thể. Lỗi thuộc về một khung (mở file, kiểm chữ ký…) thì hiện tại chỗ, không dùng toast.
 */
export type ToastKind = "ok" | "warn" | "bad" | "info";
interface Toast { id: number; kind: ToastKind; text: string; detail?: string }

let current: Toast | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let seq = 0;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

export function toast(text: string, kind: ToastKind = "ok", detail?: string) {
  current = { id: ++seq, kind, text, detail };
  emit();
  clearTimeout(timer);
  timer = setTimeout(() => { current = null; emit(); }, kind === "ok" || kind === "info" ? 2600 : 6000);
}

/** Đoạn xem trước gọn một dòng. */
function preview(s: string): string {
  const one = s.replace(/\s+/g, " ").trim();
  return one.length > 60 ? `${one.slice(0, 57)}…` : one;
}

/** Copy vào clipboard + hiện thông báo "Đã copy" (hoặc lỗi). Dùng cho MỌI nút/menu Copy. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    toast(t("common.copied"), "ok", preview(text));
    return true;
  } catch {
    toast(t("common.copyFailed"), "bad");
    return false;
  }
}

export function ToastHost() {
  const cur = useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => current);
  if (!cur) return null;
  const icon = cur.kind === "ok" ? <Check /> : cur.kind === "bad" ? <CircleX /> : cur.kind === "warn" ? <TriangleAlert /> : <Info />;
  return (
    <div key={cur.id} className={`toast ${cur.kind}`} role="status" onClick={() => { current = null; emit(); }}>
      {icon}
      <span className="toast-text">{cur.text}</span>
      {cur.detail && <span className="toast-detail">{cur.detail}</span>}
    </div>
  );
}
