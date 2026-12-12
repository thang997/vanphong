// Tải thư viện PDFium (dùng cho "Sửa chữ" trong PDF — `src-tauri/src/pdftext.rs`) về `src-tauri/pdfium/`.
// Bản dựng sẵn của bblanchon/pdfium-binaries (giấy phép BSD/Apache, chép kèm LICENSE), kiểm SHA-256 trước khi giải nén.
// Phiên bản phải khớp tính năng `pdfium_8179` của crate pdfium-render trong Cargo.toml.
// Chạy tự động trước `tauri dev` / `tauri build` và sau `npm install`; đã có đúng bản thì bỏ qua.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync, copyFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";

const VERSION = "8179";
const URL = `https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/${VERSION}/pdfium-win-x64.tgz`;
const SHA256 = "836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const dest = join(root, "src-tauri", "pdfium");
const mark = join(dest, "VERSION");

if (process.platform !== "win32") {
  console.log("[pdfium] chỉ tải sẵn cho Windows x64 — bỏ qua");
  process.exit(0);
}
if (existsSync(join(dest, "pdfium.dll")) && existsSync(mark) && readFileSync(mark, "utf8").trim() === VERSION) process.exit(0);

console.log(`[pdfium] tải PDFium ${VERSION}…`);
const res = await fetch(URL);
if (!res.ok) throw new Error(`[pdfium] tải lỗi: HTTP ${res.status}`);
const buf = Buffer.from(await res.arrayBuffer());
const got = createHash("sha256").update(buf).digest("hex");
if (got !== SHA256) throw new Error(`[pdfium] sai SHA-256: ${got}`);

const work = join(tmpdir(), `vp-pdfium-${Date.now()}`);
mkdirSync(work, { recursive: true });
try {
  const tgz = join(work, "pdfium.tgz");
  writeFileSync(tgz, buf);
  // tar.exe của Windows 10+ (gọi đúng đường dẫn: `tar` của Git Bash hiểu "C:" là máy chủ từ xa).
  const tar = join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe");
  execFileSync(tar, ["-xzf", "pdfium.tgz", "bin/pdfium.dll", "LICENSE", "licenses"], { cwd: work, stdio: "inherit" });
  mkdirSync(dest, { recursive: true });
  copyFileSync(join(work, "bin", "pdfium.dll"), join(dest, "pdfium.dll"));
  // Gộp giấy phép của PDFium + các thư viện bên trong (FreeType, libpng…) thành một file đi kèm bản cài.
  const lic = join(work, "licenses");
  const parts = [`pdfium-binaries (build)\n\n${readFileSync(join(work, "LICENSE"), "utf8")}`];
  for (const f of readdirSync(lic).sort()) parts.push(`${f.replace(/\.txt$/, "")}\n\n${readFileSync(join(lic, f), "utf8")}`);
  writeFileSync(join(dest, "LICENSE.txt"), parts.join(`\n\n${"=".repeat(72)}\n\n`));
  writeFileSync(mark, VERSION);
  console.log(`[pdfium] xong → ${dest}`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
