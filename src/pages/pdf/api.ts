import { Channel, invoke } from "@tauri-apps/api/core";

export interface CertOut {
  name: string;
  subject: string;
  issuer: string;
  serial: string;
  /** Unix giây. */
  notBefore: number;
  notAfter: number;
  sha256: string;
  selfSigned: boolean;
  isCa: boolean;
  userTrusted: boolean;
  /** DER base64. */
  der: string;
}

export type SigStatus = "valid" | "unknown" | "invalid";

export interface SigOut {
  field: string;
  kind: "pades" | "pkcs7" | "pkcs7sha1" | "timestamp" | "unknown";
  status: SigStatus;
  signer: string | null;
  reason: string | null;
  location: string | null;
  contact: string | null;
  nameField: string | null;
  pdfTime: number | null;
  cmsTime: number | null;
  tsTime: number | null;
  tsVerified: boolean;
  timeUsed: number;
  timeSource: "timestamp" | "signer" | "pdf" | "now";
  integrityOk: boolean;
  digestOk: boolean;
  cryptoOk: boolean;
  cryptoError: string | null;
  coversWhole: boolean;
  modifiedAfter: boolean;
  unsafeChanges: boolean | null;
  revEnd: number;
  trusted: boolean;
  trustSource: "app" | "system" | "windows" | null;
  chainError: "expired" | "notYetValid" | "untrustedRoot" | "chainIncomplete" | "issuerMismatch" | "error" | null;
  chainErrorText: string | null;
  chain: CertOut[];
  algorithm: string | null;
  padesLevel: string | null;
  issues: string[];
  /** Thuật toán băm yếu (vd. "SHA-1"). */
  weakHash: string | null;
  /** Thu hồi theo CRL/OCSP nhúng trong file. */
  revocation: { status: "revoked" | "good" | "unknown"; revokedAt: number | null; cert: string | null; source: "crl" | "ocsp" | null; checked: number; total: number };
  /** Bị thu hồi trước/đúng thời điểm ký. */
  revoked: boolean;
  /** Chữ ký chứng nhận: mức DocMDP /P. */
  docmdp: number | null;
  docmdpViolation: boolean;
  /** Kiểm bằng bộ kiểm riêng vì thư viện chính không hỗ trợ thuật toán. */
  fallback: boolean;
}

export interface VerifyOut {
  signatures: SigOut[];
  error: string | null;
}

export interface DefaultStatus {
  supported: boolean;
  registered: boolean;
  isDefault: boolean;
  /** Bản dev (npm run app:dev): đăng ký trỏ tới exe debug. */
  dev: boolean;
}

/** Gói MuPDF (che thông tin): nền tảng hỗ trợ, đã tải, dung lượng tải. */
export interface ToolStatus { supported: boolean; installed: boolean; size: number }
export interface RedactCount { chars: number; text: string; images: number }
export interface RedactResult { pages: { page: number; before: RedactCount; after: RedactCount }[] }

/* ── Sửa chữ (PDFium — src-tauri/src/pdftext.rs) ── */
/** Một dòng chữ sửa được. `rect` = [trái, dưới, phải, trên] toạ độ PDF. */
export interface TextLine { text: string; rect: [number, number, number, number]; size: number; font: string; bold: boolean; italic: boolean; serif: boolean }
/** Một lần sửa: trang 0-based, khung + chữ cũ (để tìm lại dòng), chữ mới (rỗng = xoá dòng). */
export interface TextEdit { page: number; rect: [number, number, number, number]; old: string; text: string }
export interface EditOutcome { keptFont: boolean; font: string; otherFamily: boolean; wider: boolean }
export interface EditApplied { path: string; edits: EditOutcome[]; signed: boolean }

export const pdfApi = {
  read: (path: string) => invoke<ArrayBuffer>("pdf_read", { path }),
  /** Gửi byte thô (không base64). */
  verify: (bytes: Uint8Array) => invoke<VerifyOut>("pdf_verify", bytes),
  /** Kiểm theo đường dẫn — Rust tự đọc file (không gửi cả file qua IPC). */
  verifyPath: (path: string) => invoke<VerifyOut>("pdf_verify_path", { path }),
  openUrl: (url: string) => invoke<void>("pdf_open_url", { url }),
  trustList: () => invoke<CertOut[]>("pdf_trust_list"),
  trustAdd: (der: string) => invoke<void>("pdf_trust_add", { der }),
  trustRemove: (sha256: string) => invoke<void>("pdf_trust_remove", { sha256 }),
  defaultStatus: () => invoke<DefaultStatus>("pdf_default_status"),
  /** Đăng ký + mở hộp thoại "Open with" của Windows (chặn tới khi người dùng đóng), trả trạng thái sau đó. */
  registerDefault: (file?: string) => invoke<DefaultStatus>("pdf_register_default", { file: file ?? null }),
  unregisterDefault: () => invoke<void>("pdf_unregister_default"),
  openSettings: () => invoke<void>("pdf_open_settings"),
  reveal: (path: string) => invoke<void>("reveal_in_explorer", { path }),
  writeText: (path: string, content: string) => invoke<void>("save_text_file", { path, content }),
  /* ── Che thông tin (MuPDF) ── */
  toolStatus: () => invoke<ToolStatus>("mupdf_status"),
  downloadTool: (id: string, onProgress: (done: number, total: number) => void) => {
    const ch = new Channel<[number, number]>();
    ch.onmessage = ([d, total]) => onProgress(d, total);
    return invoke<void>("mupdf_download", { id, onProgress: ch });
  },
  /** Ghi byte (file kéo-thả, không có đường dẫn) ra file tạm cho MuPDF đọc. */
  tempBytes: (bytes: Uint8Array) => invoke<string>("pdf_temp_bytes", bytes),
  redact: (args: { id: string; input: string; output: string; imageMethod: string; lineArt: boolean; marks: { page: number; rect: [number, number, number, number] }[] }) =>
    invoke<RedactResult>("pdf_redact", args),
  /* ── Sửa chữ ── */
  textLines: (path: string, page: number) => invoke<TextLine[]>("pdf_text_lines", { path, page }),
  /** Áp mọi dòng đã sửa lên file gốc `source`. `out` null → file tạm xem trước; `prev` = file tạm lần trước (xoá). */
  textApply: (args: { source: string; edits: TextEdit[]; out: string | null; prev: string | null }) =>
    invoke<EditApplied>("pdf_text_apply", args),
};
