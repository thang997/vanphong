// Áp theme đã lưu TRƯỚC lần vẽ đầu (script đồng bộ trong <head>; CSP chặn script inline nên để file riêng).
// Logic khớp src/store/theme.ts (khoá "vanphong.theme": light | dark | system).
(function () {
  try {
    var p = localStorage.getItem("vanphong.theme");
    var dark = p === "dark" || (p === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
    var t = dark ? "dark" : "light";
    document.documentElement.dataset.theme = t;
    document.documentElement.style.colorScheme = t;
    document.documentElement.lang = localStorage.getItem("vanphong.lang") === "en" ? "en" : "vi";
  } catch (e) {}
})();
