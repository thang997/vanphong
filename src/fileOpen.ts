import { invoke, isTauri } from "@tauri-apps/api/core";
import { openFile } from "./store/nav";

/**
 * File mở từ Explorer (PDF / Word): tham số dòng lệnh lúc khởi động + mở thêm khi app đang chạy
 * (`tauri-plugin-single-instance` → Rust `files::on_second_instance` xếp hàng rồi phát `open-files`).
 * Nằm ở bundle chính (KHÔNG trong trang PDF nạp lười) vì file Word cũng đi qua đây; `openFile` chọn trang theo đuôi.
 */
async function takePending() {
  const list = await invoke<string[]>("open_files_take").catch(() => [] as string[]);
  for (const p of list) await openFile(p).catch(() => {});
}

export function initFileOpen() {
  if (!isTauri()) return;
  void takePending();
  void import("@tauri-apps/api/webviewWindow")
    .then(({ getCurrentWebviewWindow }) => getCurrentWebviewWindow().listen("open-files", () => void takePending()))
    .catch(() => {});
}
