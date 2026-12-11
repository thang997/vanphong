import { useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";

/** Lựa chọn của người dùng: Sáng / Tối / Theo Windows. */
export type ThemePref = "light" | "dark" | "system";
/** Theme đang áp thật sự. */
export type Theme = "light" | "dark";

const KEY = "vanphong.theme";

function read(): ThemePref {
  try {
    const v = globalThis.localStorage?.getItem(KEY);
    return v === "dark" || v === "system" ? v : "light";
  } catch {
    return "light";
  }
}

const media = globalThis.matchMedia?.("(prefers-color-scheme: dark)");
let pref: ThemePref = read();
const resolve = (p: ThemePref): Theme => (p === "system" ? (media?.matches ? "dark" : "light") : p);
let theme: Theme = resolve(pref);
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

/** Áp theme vào DOM (biến CSS qua data-theme) + thanh tiêu đề native + màu nền cửa sổ. */
function apply(t: Theme) {
  const root = document.documentElement;
  root.dataset.theme = t;
  root.style.colorScheme = t;
  if (isTauri()) {
    // Lỗi quyền thì bỏ qua, giao diện vẫn đổi.
    void import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) => getCurrentWindow().setTheme(t))
      .catch(() => {});
    // Màu nền cửa sổ (khớp --bg) + nhớ phía Rust → lần mở sau cửa sổ có đúng nền ngay từ đầu, không nháy.
    void invoke("ui_theme_set", { theme: t }).catch(() => {});
  }
}

function update() {
  const next = resolve(pref);
  if (next !== theme) { theme = next; apply(theme); }
  emit();
}

/** Gọi một lần ở main.tsx TRƯỚC lần render đầu (không nháy theme). */
export function initTheme() {
  apply(theme);
  // "Theo Windows": Windows đổi sáng/tối → app đổi theo ngay.
  media?.addEventListener("change", () => { if (pref === "system") update(); });
}

export function setThemePref(p: ThemePref) {
  pref = p;
  try {
    globalThis.localStorage?.setItem(KEY, p);
  } catch {
    /* hết chỗ — vẫn đổi trong phiên */
  }
  update();
}

const subscribe = (cb: () => void) => { subs.add(cb); return () => { subs.delete(cb); }; };
export const useThemePref = (): ThemePref => useSyncExternalStore(subscribe, () => pref);
export const useTheme = (): Theme => useSyncExternalStore(subscribe, () => theme);
