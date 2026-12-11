//! File mở từ Explorer (PDF + Word) và vài lệnh file dùng chung.
//!
//! - Lúc khởi động: tham số dòng lệnh là file .pdf / .docx có thật → hàng đợi `FileQueue`.
//! - App đang chạy mà người dùng mở thêm file (double-click trong Explorer) → `tauri-plugin-single-instance` gọi
//!   `on_second_instance` trong tiến trình ĐANG chạy → xếp hàng + đưa cửa sổ lên trước + phát `open-files` tới cửa sổ
//!   `main`. UI (`src/fileOpen.ts`, nạp cùng bundle chính) lấy hàng đợi bằng `open_files_take` rồi gọi `openFile(path)`
//!   (chọn trang theo đuôi file).
//! - File tạm của hộp thoại "chọn app mặc định" (`pdf::CHOOSER_FILE`) luôn bị bỏ qua.

use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Default)]
pub struct FileQueue {
    pending: Mutex<Vec<String>>,
}

/// Lọc các tham số dòng lệnh là file .pdf / .docx có thật (tương đối thì tính theo `cwd`).
pub fn file_args<I: IntoIterator<Item = String>>(args: I, cwd: Option<&std::path::Path>) -> Vec<String> {
    args.into_iter()
        .filter(|a| {
            let l = a.to_ascii_lowercase();
            !a.starts_with('-') && (l.ends_with(".pdf") || l.ends_with(".docx")) && !crate::pdf::is_chooser_file(a)
        })
        .map(|a| {
            let p = std::path::PathBuf::from(&a);
            match (p.is_absolute(), cwd) {
                (false, Some(c)) => c.join(p),
                _ => p,
            }
        })
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Lúc khởi động: file trong tham số dòng lệnh → hàng đợi (UI lấy khi nạp xong).
pub fn init(app: &tauri::AppHandle) {
    let cwd = std::env::current_dir().ok();
    let files = file_args(std::env::args().skip(1), cwd.as_deref());
    if !files.is_empty() {
        app.state::<FileQueue>().pending.lock().unwrap().extend(files);
    }
    // Bản cài: giữ Văn Phòng trong danh sách app mở được PDF (Open with / Settings → Default apps). Bản dev KHÔNG làm
    // (sẽ trỏ đăng ký tới exe debug). Chạy nền — đọc/ghi registry không chặn lúc mở app.
    #[cfg(all(windows, not(debug_assertions)))]
    std::thread::spawn(|| {
        if let Ok(exe) = crate::pdf::exe_path() {
            crate::pdf::winreg::ensure_registered(&exe);
        }
    });
}

/// Tiến trình thứ hai được mở (double-click file khi app đang chạy) → chạy trong tiến trình ĐANG chạy.
/// Có file → xếp hàng + báo cửa sổ main; luôn đưa cửa sổ lên trước (trừ khi là file tạm chọn app mặc định).
#[cfg_attr(debug_assertions, allow(dead_code))] // chỉ dùng ở bản cài (single-instance)
pub fn on_second_instance(app: &tauri::AppHandle, argv: Vec<String>, cwd: String) {
    // Mở từ hộp thoại chọn app mặc định (file tạm) → không mở file, không đưa cửa sổ lên.
    if argv.iter().skip(1).any(|a| crate::pdf::is_chooser_file(a)) {
        return;
    }
    let files = file_args(argv.into_iter().skip(1), Some(std::path::Path::new(&cwd)));
    let Some(w) = app.get_webview_window("main") else { return };
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    if files.is_empty() {
        return;
    }
    app.state::<FileQueue>().pending.lock().unwrap().extend(files);
    let _ = app.emit_to("main", "open-files", ());
}

/// Lấy (và xoá) các file đang chờ mở.
#[tauri::command]
pub fn open_files_take(state: tauri::State<'_, FileQueue>) -> Vec<String> {
    std::mem::take(&mut *state.pending.lock().unwrap())
}

/// Mở thư mục chứa file trong Explorer (chọn sẵn file đó).
#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let full = std::path::PathBuf::from(&path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // raw_arg: đưa nguyên văn /select,"đường dẫn" để explorer không hiểu sai khi có dấu cách.
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", full.display()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg("-R").arg(&full).spawn().map_err(|e| e.to_string())?;
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let dir = full.parent().map(std::path::Path::to_path_buf).unwrap_or(full);
        std::process::Command::new("xdg-open").arg(dir).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Ghi chữ ra file (người dùng đã chọn đường dẫn qua hộp thoại Lưu) — vd. lưu chứng thư .cer.
#[tauri::command]
pub fn save_text_file(path: String, content: String) -> Result<(), String> {
    std::fs::write(&path, content).map_err(|e| format!("Không ghi được {path}: {e}"))
}

/// Màu nền cửa sổ theo theme (khớp `--bg` trong styles.css).
fn theme_bg(dark: bool) -> tauri::window::Color {
    if dark { tauri::window::Color(0x16, 0x19, 0x1f, 255) } else { tauri::window::Color(0xf5, 0xf6, 0xf8, 255) }
}

fn theme_file() -> std::path::PathBuf {
    crate::pdf::data_dir().join("theme")
}

/// Lúc mở app (setup): áp theme đã lưu vào cửa sổ trước khi trang kịp vẽ → theme tối không nháy nền sáng.
pub fn apply_saved_theme(app: &tauri::AppHandle) {
    let dark = std::fs::read_to_string(theme_file()).map(|s| s.trim() == "dark").unwrap_or(false);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_background_color(Some(theme_bg(dark)));
        if dark {
            let _ = w.set_theme(Some(tauri::Theme::Dark));
        }
    }
}

/// UI đổi theme (Sáng / Tối / Theo Windows → theme thật): đổi màu nền cửa sổ + nhớ cho lần mở sau.
#[tauri::command]
pub fn ui_theme_set(window: tauri::WebviewWindow, theme: String) {
    let dark = theme == "dark";
    let _ = window.set_background_color(Some(theme_bg(dark)));
    let f = theme_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, if dark { "dark" } else { "light" });
}

/// Xuất cấu hình (Cài đặt → Dữ liệu): Rust tự mở hộp thoại Lưu rồi ghi nội dung. Trả đường dẫn, None nếu huỷ.
#[tauri::command]
pub async fn config_export(app: tauri::AppHandle, content: String, file_name: String, title: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let name: String = file_name.chars().filter(|c| c.is_alphanumeric() || "-_.".contains(*c)).collect();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title(title)
            .set_file_name(if name.is_empty() { "vanphong-cai-dat.json".into() } else { name })
            .add_filter("JSON", &["json"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(p) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    std::fs::write(&p, content).map_err(|e| format!("Không ghi được {}: {e}", p.display()))?;
    Ok(Some(p.to_string_lossy().into_owned()))
}

/// Nhập cấu hình: hỏi file JSON rồi trả nội dung (≤ 50 MB). None nếu huỷ.
#[tauri::command]
pub async fn config_import(app: tauri::AppHandle, title: String) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tauri::async_runtime::spawn_blocking(move || app.dialog().file().set_title(title).add_filter("JSON", &["json"]).blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(p) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    if std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 50 << 20 {
        return Err("File quá lớn".into());
    }
    std::fs::read_to_string(&p).map(Some).map_err(|e| format!("Không đọc được {}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_filter() {
        let d = std::env::temp_dir().join("vp-file-args-test");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.PDF"), b"%PDF").unwrap();
        std::fs::write(d.join("hd.docx"), b"PK").unwrap();
        std::fs::write(d.join("b.txt"), b"x").unwrap();
        std::fs::write(d.join(crate::pdf::CHOOSER_FILE), b"%PDF").unwrap();
        let got = file_args(
            vec!["a.PDF".into(), "--flag".into(), "x.pdf".into(), "b.txt".into(), "hd.docx".into(), crate::pdf::CHOOSER_FILE.into()],
            Some(&d),
        );
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got[0].ends_with("a.PDF"));
        assert!(got[1].ends_with("hd.docx"));
    }
}
