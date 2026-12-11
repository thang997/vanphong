import { invoke, isTauri } from "@tauri-apps/api/core";
import { confirmDialog } from "./confirm";
import { locale, t } from "../store/lang";

/**
 * Xuất / nhập cài đặt (Cài đặt → Dữ liệu): toàn bộ localStorage ra file JSON — chuyển sang máy khác, hoặc giữa bản
 * dev (localhost:1440) và bản cài (tauri.localhost) vốn có localStorage riêng. Gồm: theme, ngôn ngữ, file gần đây,
 * mẫu soát văn bản, kích thước khung… (KHÔNG gồm chứng thư tin cậy — lưu phía Rust) Hộp thoại Lưu/Mở do Rust tự mở (`files::config_export/import`).
 */

interface ConfigFile {
  app: "VanPhong";
  format: 1;
  exportedAt: string;
  data: Record<string, string>;
}

const stamp = () => new Date().toISOString().slice(0, 10).replace(/-/g, "");

/** Trả về đường dẫn đã lưu, hoặc null nếu huỷ. */
export async function exportConfig(): Promise<string | null> {
  if (!isTauri()) throw new Error(t("settings.onlyInApp"));
  const data: Record<string, string> = {};
  for (let i = 0; i < localStorage.length; i++) {
    const k = localStorage.key(i);
    if (k != null) data[k] = localStorage.getItem(k) ?? "";
  }
  const file: ConfigFile = { app: "VanPhong", format: 1, exportedAt: new Date().toISOString(), data };
  return invoke<string | null>("config_export", {
    content: JSON.stringify(file, null, 2),
    fileName: `vanphong-cai-dat-${stamp()}.json`,
    title: t("settings.exportTitle"),
  });
}

/** Nhập file cài đặt → hỏi lại → ghi đè các mục trùng khoá rồi tải lại app. Trả về false nếu huỷ. */
export async function importConfig(): Promise<boolean> {
  if (!isTauri()) throw new Error(t("settings.onlyInApp"));
  const text = await invoke<string | null>("config_import", { title: t("settings.importTitle") });
  if (text == null) return false;
  let file: ConfigFile;
  try { file = JSON.parse(text); } catch { throw new Error(t("settings.notJson")); }
  if (file?.app !== "VanPhong" || typeof file.data !== "object" || !file.data) throw new Error(t("settings.notConfig"));
  const keys = Object.keys(file.data);
  const ok = await confirmDialog({
    title: t("settings.importConfirmTitle"),
    confirmLabel: t("settings.importConfirm"),
    danger: false,
    message: t("settings.importConfirmMsg", { count: keys.length, date: new Date(file.exportedAt).toLocaleString(locale()) }),
  });
  if (!ok) return false;
  for (const k of keys) localStorage.setItem(k, String(file.data[k]));
  location.reload();
  return true;
}
