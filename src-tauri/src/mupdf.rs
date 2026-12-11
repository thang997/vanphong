//! Gói **MuPDF** (AGPL, Artifex) cho "Che thông tin" (xoá thật nội dung PDF — `pdfedit.rs`). Chạy như CHƯƠNG TRÌNH
//! RIÊNG (`mutool run pdf_redact.js`), KHÔNG liên kết vào app (liên kết AGPL = cả app phải công bố mã nguồn).
//! Tải lần đầu khi cần: zip chính thức 94 MB, kiểm SHA-256, chỉ giữ `mutool.exe` (46 MB) + giấy phép.
//! Chép từ hệ thống gói `stt.rs` của DevStation (chỉ phần gói mupdf + tải / giải nén / kiểm SHA-256 / huỷ).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::ipc::Channel;

#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
struct Pack {
    url: &'static str,
    sha256: &'static str,
    size: u64,
    /// Thư mục đích (trong `<data>/tools/`).
    dir: &'static str,
    /// Zip lớn mà chỉ cần vài file → chỉ giải nén các file này (tên file, không kể thư mục).
    keep: &'static [&'static str],
}

#[cfg(all(windows, target_arch = "x86_64"))]
const MUPDF: Option<Pack> = Some(Pack {
    url: "https://mupdf.com/downloads/archive/mupdf-1.28.0-windows.zip",
    sha256: "a0ee869bf38ee66b19cd30c281d04e91215f812f0cb20177cd1f69c74c33eb22",
    size: 94_238_502,
    dir: "mupdf-1.28.0",
    keep: &["mutool.exe", "COPYING.txt"],
});
#[cfg(not(all(windows, target_arch = "x86_64")))]
const MUPDF: Option<Pack> = None;

fn base_dir() -> PathBuf {
    crate::pdf::data_dir().join("tools")
}

/// Đã tải + giải nén xong (có mốc `.ok`).
fn installed(p: &Pack) -> bool {
    base_dir().join(p.dir).join(".ok").is_file()
}

/// Đường dẫn `mutool.exe` khi đã cài gói MuPDF.
pub(crate) fn mutool_path() -> Option<PathBuf> {
    let p = MUPDF.as_ref()?;
    let exe = base_dir().join(p.dir).join("mutool.exe");
    (installed(p) && exe.is_file()).then_some(exe)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    /// Nền tảng có gói MuPDF tải sẵn (hiện Windows x64).
    supported: bool,
    installed: bool,
    /// Dung lượng tải (byte).
    size: u64,
}

#[tauri::command]
pub fn mupdf_status() -> ToolStatus {
    match MUPDF.as_ref() {
        Some(p) => ToolStatus { supported: true, installed: installed(p), size: p.size },
        None => ToolStatus { supported: false, installed: false, size: 0 },
    }
}

// ───────────────────────── huỷ ─────────────────────────

fn jobs() -> &'static Mutex<std::collections::HashMap<String, Arc<AtomicBool>>> {
    static J: OnceLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    J.get_or_init(Default::default)
}

pub(crate) fn job_start(id: &str) -> Arc<AtomicBool> {
    let f = Arc::new(AtomicBool::new(false));
    jobs().lock().unwrap().insert(id.to_string(), f.clone());
    f
}

pub(crate) fn job_end(id: &str) {
    jobs().lock().unwrap().remove(id);
}

/// Huỷ việc đang chạy (tải MuPDF / che thông tin) theo id.
#[tauri::command]
pub fn mupdf_cancel(id: String) {
    if let Some(f) = jobs().lock().unwrap().get(&id) {
        f.store(true, Ordering::Relaxed);
    }
}

// ───────────────────────── tải + giải nén ─────────────────────────

fn http() -> &'static reqwest::Client {
    static H: OnceLock<reqwest::Client> = OnceLock::new();
    H.get_or_init(|| {
        reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(20))
            .read_timeout(std::time::Duration::from_secs(60))
            .user_agent("VanPhong")
            .build()
            .unwrap_or_default()
    })
}

/// Tải `p.url` về `<base>/<dir>.zip.part` (tải tiếp nếu đã có một phần), kiểm SHA-256. `progress`: [đã tải, tổng].
async fn download(p: &Pack, cancel: &AtomicBool, progress: &Channel<[u64; 2]>) -> Result<PathBuf, String> {
    let base = base_dir();
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let part = base.join(format!("{}.zip.part", p.dir));
    let mut tries = 0;
    loop {
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have >= p.size {
            break;
        }
        let res = async {
            let mut req = http().get(p.url);
            if have > 0 {
                req = req.header(reqwest::header::RANGE, format!("bytes={have}-"));
            }
            let mut resp = req.send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            if !status.is_success() {
                return Err(format!("HTTP {status}"));
            }
            // Máy chủ bỏ qua Range (200 thay vì 206) → ghi lại từ đầu.
            let append = have > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(append)
                .truncate(!append)
                .open(&part)
                .map_err(|e| e.to_string())?;
            let mut done = if append { have } else { 0 };
            while let Some(c) = resp.chunk().await.map_err(|e| e.to_string())? {
                if cancel.load(Ordering::Relaxed) {
                    return Err("__CANCELLED__".into());
                }
                f.write_all(&c).map_err(|e| e.to_string())?;
                done += c.len() as u64;
                let _ = progress.send([done, p.size]);
            }
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {}
            Err(e) if e == "__CANCELLED__" => return Err(e),
            Err(e) => {
                tries += 1;
                if tries >= 4 {
                    return Err(format!("Tải {} lỗi: {e}", p.url));
                }
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            }
        }
        if std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0) >= p.size {
            break;
        }
    }
    // Kiểm SHA-256 (file sai = xoá để lần sau tải lại từ đầu).
    let part2 = part.clone();
    let expect = p.sha256;
    let ok = tauri::async_runtime::spawn_blocking(move || sha256_file(&part2).map(|got| got == expect))
        .await
        .map_err(|e| e.to_string())??;
    if !ok {
        let _ = std::fs::remove_file(&part);
        return Err("__BAD_HASH__".into());
    }
    Ok(part)
}

fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Giải nén zip vào `<base>/<dir>`: chỉ giữ các file tên trong `keep` (ở mọi độ sâu, đặt thẳng vào thư mục gói),
/// ghi mốc `.ok`.
fn extract(base: &Path, zip_path: &Path, dir: &str, keep: &[&str]) -> Result<(), String> {
    let tmp = base.join(format!("{dir}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| format!("File zip hỏng: {e}"))?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = e.enclosed_name() else { continue };
        let name = rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if e.is_dir() || !keep.contains(&name.as_str()) {
            continue;
        }
        let mut w = std::fs::File::create(tmp.join(&name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut w).map_err(|e| e.to_string())?;
    }
    std::fs::write(tmp.join(".ok"), b"ok").map_err(|e| e.to_string())?;
    let dst = base.join(dir);
    let _ = std::fs::remove_dir_all(&dst);
    std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(zip_path);
    Ok(())
}

/// Tải + cài gói MuPDF. `on_progress`: [đã tải, tổng] byte. Huỷ bằng `mupdf_cancel(id)`.
#[tauri::command]
pub async fn mupdf_download(id: String, on_progress: Channel<[u64; 2]>) -> Result<(), String> {
    let p = MUPDF.as_ref().ok_or("Che thông tin hiện chỉ có trên Windows 64-bit.")?;
    if installed(p) {
        return Ok(());
    }
    let cancel = job_start(&id);
    let res = async {
        let zip = download(p, &cancel, &on_progress).await?;
        let (dir, keep) = (p.dir, p.keep);
        tauri::async_runtime::spawn_blocking(move || extract(&base_dir(), &zip, dir, keep)).await.map_err(|e| e.to_string())?
    }
    .await;
    job_end(&id);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Giải nén chỉ giữ file trong `keep` (bỏ thư mục gốc chung + thư mục con), có mốc `.ok`, xoá zip.
    #[test]
    fn extract_keeps_only_listed() {
        let base = std::env::temp_dir().join(format!("vp-mupdf-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let zp = base.join("t.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for (n, b) in [("root/bin/mutool.exe", "exe"), ("root/COPYING.txt", "lic"), ("root/other.dll", "x")] {
                z.start_file(n, o).unwrap();
                z.write_all(b.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        extract(&base, &zp, "pack", &["mutool.exe", "COPYING.txt"]).unwrap();
        let d = base.join("pack");
        assert_eq!(std::fs::read_to_string(d.join("mutool.exe")).unwrap(), "exe");
        assert!(d.join("COPYING.txt").is_file() && d.join(".ok").is_file());
        assert!(!d.join("other.dll").exists() && !zp.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sha256_of_file() {
        let p = std::env::temp_dir().join(format!("vp-sha-test-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let _ = std::fs::remove_file(&p);
    }
}
