import { useSyncExternalStore } from "react";
import type { FileKind } from "./nav";

/** File mở gần đây (dùng chung PDF + Word) — hiện ở Trang chủ. */
export interface Recent { path: string; name: string; kind: FileKind; ts: number }

const KEY = "vanphong.recent";
const read = (): Recent[] => {
  try { return JSON.parse(localStorage.getItem(KEY) ?? "[]"); } catch { return []; }
};
let list = read();
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

function save(next: Recent[]) {
  list = next.slice(0, 30);
  try { localStorage.setItem(KEY, JSON.stringify(list)); } catch { /* bỏ qua */ }
  emit();
}

export const baseName = (p: string) => p.slice(Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/")) + 1);

export function addRecent(path: string, kind: FileKind) {
  save([{ path, name: baseName(path), kind, ts: Date.now() }, ...list.filter((r) => r.path.toLowerCase() !== path.toLowerCase())]);
}
export const removeRecent = (path: string) => save(list.filter((r) => r.path !== path));
export const clearRecent = () => save([]);
export const useRecent = () =>
  useSyncExternalStore((cb) => { subs.add(cb); return () => { subs.delete(cb); }; }, () => list);

/** "Hôm nay", "Hôm qua", "3 ngày trước", hoặc ngày. */
export function when(ts: number) {
  const day = (t: number) => Math.floor((t - new Date(t).getTimezoneOffset() * 60000) / 86400000);
  const d = day(Date.now()) - day(ts);
  if (d <= 0) return "Hôm nay";
  if (d === 1) return "Hôm qua";
  if (d < 7) return `${d} ngày trước`;
  return new Date(ts).toLocaleDateString("vi-VN");
}
