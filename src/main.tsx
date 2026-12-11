import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./styles.css";
import "./ui/ui.css";
import { initFileOpen } from "./fileOpen";
import { initTheme } from "./store/theme";
import { loadLang } from "./store/lang";

// Theme đã lưu áp trước lần vẽ đầu (public/theme-init.js đã đặt sẵn data-theme; đây thêm thanh tiêu đề native).
initTheme();

// File mở từ Explorer (lúc khởi động + khi app đang chạy) → openFile theo đuôi file.
initFileOpen();

// Thả file ra ngoài vùng nhận → chặn WebView tự mở/điều hướng tới file.
for (const ev of ["dragover", "drop"] as const) {
  window.addEventListener(ev, (e) => {
    if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
  });
}

// Nạp file ngôn ngữ đã chọn (tiếng Anh tải lười) rồi mới vẽ → không nháy chữ tiếng Việt.
void loadLang().finally(() => {
  ReactDOM.createRoot(document.getElementById("root")!).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
});
