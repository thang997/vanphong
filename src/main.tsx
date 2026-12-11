import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./styles.css";
import "./ui/ui.css";
import { initFileOpen } from "./fileOpen";

// File mở từ Explorer (lúc khởi động + khi app đang chạy) → openFile theo đuôi file.
initFileOpen();

// Thả file ra ngoài vùng nhận → chặn WebView tự mở/điều hướng tới file.
for (const ev of ["dragover", "drop"] as const) {
  window.addEventListener(ev, (e) => {
    if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
  });
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
