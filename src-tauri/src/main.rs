// Ẩn cửa sổ console ở bản release trên Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod docx;
mod files;
mod mupdf;
mod pdf;
mod pdfedit;
mod pdfsig;
mod pdftext;
mod procjob;
mod update;

use tauri::Manager;

fn main() {
    // Vừa tắt app để cài bản cập nhật mà mở lại ngay khi trình cài chưa xong → chờ ngầm rồi mở bản mới (không nháy cửa sổ).
    #[cfg(all(windows, not(debug_assertions)))]
    update::defer_if_installing();
    let builder = tauri::Builder::default();
    // Phải đăng ký ĐẦU TIÊN: mở file khi app đang chạy → chuyển cho tiến trình đang chạy.
    // Chỉ ở bản cài: bản dev (`app:dev`) cùng identifier → đang mở bản cài thì bản dev bị chuyển sang đó rồi tự thoát.
    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| files::on_second_instance(app, argv, cwd)));
    builder
        .plugin(tauri_plugin_dialog::init())
        // Tự cập nhật: đọc latest.json trên GitHub Releases, kiểm chữ ký bằng pubkey trong tauri.conf.json.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(files::FileQueue::default())
        .manage(update::UpdState::default())
        .setup(|app| {
            files::init(app.handle());
            files::apply_saved_theme(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            docx::docx_analyze,
            docx::docx_save,
            docx::docx_close,
            docx::docx_default_profile,
            docx::docx_open_path,
            docx::appendix::appendix_defaults,
            docx::appendix::appendix_contract,
            docx::appendix::appendix_sheet,
            docx::appendix::appendix_paste,
            docx::appendix::appendix_save,
            // File mở từ Explorer + lệnh file dùng chung (files.rs).
            files::open_files_take,
            files::reveal_in_explorer,
            files::save_text_file,
            files::ui_theme_set,
            files::config_export,
            files::config_import,
            // Tự cập nhật (update.rs).
            update::update_status,
            update::update_check,
            update::update_install,
            // PDF (pdf.rs): đọc, kiểm chữ ký, danh sách tin cậy, app PDF mặc định.
            pdf::pdf_read,
            pdf::pdf_verify,
            pdf::pdf_verify_path,
            pdf::pdf_open_url,
            pdf::pdf_trust_list,
            pdf::pdf_trust_add,
            pdf::pdf_trust_remove,
            pdf::pdf_default_status,
            pdf::pdf_register_default,
            pdf::pdf_unregister_default,
            pdf::pdf_open_settings,
            // Che thông tin (pdfedit.rs) bằng MuPDF tải lần đầu (mupdf.rs).
            pdfedit::pdf_redact,
            pdfedit::pdf_temp_bytes,
            pdftext::pdf_text_lines,
            pdftext::pdf_text_apply,
            mupdf::mupdf_status,
            mupdf::mupdf_download,
            mupdf::mupdf_cancel,
        ])
        .build(tauri::generate_context!())
        .expect("không khởi động được Văn Phòng")
        .run(|app, ev| {
            // Đã tải sẵn bản mới mà chọn "Để sau" → tắt hẳn app là cài luôn (không mở lại app).
            if let tauri::RunEvent::Exit = ev {
                update::install_on_exit(&app.state::<update::UpdState>());
            }
        });
}
