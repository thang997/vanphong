// Ẩn cửa sổ console ở bản release trên Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod docx;
mod files;
mod mupdf;
mod pdf;
mod pdfedit;
mod pdfsig;
mod procjob;

fn main() {
    let builder = tauri::Builder::default();
    // Phải đăng ký ĐẦU TIÊN: mở file khi app đang chạy → chuyển cho tiến trình đang chạy.
    // Chỉ ở bản cài: bản dev (`app:dev`) cùng identifier → đang mở bản cài thì bản dev bị chuyển sang đó rồi tự thoát.
    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| files::on_second_instance(app, argv, cwd)));
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(files::FileQueue::default())
        .setup(|app| {
            files::init(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            docx::docx_analyze,
            docx::docx_save,
            docx::docx_close,
            docx::docx_default_profile,
            docx::docx_open_path,
            // File mở từ Explorer + lệnh file dùng chung (files.rs).
            files::open_files_take,
            files::reveal_in_explorer,
            files::save_text_file,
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
            mupdf::mupdf_status,
            mupdf::mupdf_download,
            mupdf::mupdf_cancel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
