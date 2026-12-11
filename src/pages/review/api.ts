import { invoke } from "@tauri-apps/api/core";
import { getLang, t } from "../../store/lang";

/** Mẫu định dạng — khớp `docx::format::Profile` phía Rust. */
/** conform = giữ kiểu của văn bản, chỉ sửa chỗ lệch; template = đưa cả văn bản về đúng mẫu. */
export type ProfileMode = "conform" | "template";

export interface Profile {
  /** Phiên bản thông số mẫu mặc định (đổi khi quy chuẩn mặc định đổi → mẫu mặc định đã lưu được làm mới). */
  rev?: number;
  mode: ProfileMode;
  name: string;
  paperA4: boolean;
  font: string;
  /** Cỡ chữ thân bài (pt). */
  size: number;
  /** Lề (mm). */
  marginTop: number;
  marginBottom: number;
  marginLeft: number;
  marginRight: number;
  justify: boolean;
  /** Giãn dòng (bội số); 0 = giữ nguyên. */
  lineSpacing: number;
  removeColors: boolean;
  removeHighlight: boolean;
  unifyFonts: boolean;
  normalizeSize: boolean;
  /** Khoảng cách trước / sau đoạn thân bài (pt). */
  spaceBefore: number;
  spaceAfter: number;
  /** Cỡ chữ tên văn bản (pt); 0 = giữ nguyên. */
  titleSize: number;
  /** Nhận dạng bố cục hợp đồng (quốc hiệu, tên hợp đồng, các bên, điều khoản, bảng chữ ký) + soát đánh số. */
  contractLayout: boolean;
  /** Số trang tự động ở chân trang. */
  pageNumbers: boolean;
}

export const DEFAULT_PROFILE: Profile = {
  rev: 2,
  mode: "template",
  name: "Hợp đồng chung",
  paperA4: true,
  font: "Times New Roman",
  size: 13,
  marginTop: 20,
  marginBottom: 20,
  marginLeft: 30,
  marginRight: 20,
  justify: true,
  lineSpacing: 1,
  removeColors: true,
  removeHighlight: true,
  unifyFonts: true,
  normalizeSize: true,
  spaceBefore: 0,
  spaceAfter: 6,
  titleSize: 16,
  contractLayout: true,
  pageNumbers: false,
};

/** Run xem trước: `c` = hiện chữ hoa. */
export interface PRun { t: string; b: boolean; i: boolean; u: boolean; c: boolean; sz: number }
export interface PPara { i: number; align: "left" | "center" | "right" | "both"; heading: boolean; list: boolean; runs: PRun[] }
/** Bảng: `borders` = có kẻ viền (bảng ẩn viền dùng để dàn trang thì không); `cols` = độ rộng cột (%). */
/** Ô bảng: `span` cột gộp, `rows` dòng gộp (0 = ô bị gộp vào ô phía trên, không vẽ), `fill` màu nền, `valign` canh dọc. */
export interface CellInfo { span: number; rows: number; fill: string | null; valign: "center" | "bottom" | null }
/** `section`: mở một phần trang (bề rộng giấy mm, hướng, lề trên / phải / dưới / trái mm). */
export type Block =
  | ({ type: "p" } & PPara)
  | { type: "table"; rows: PPara[][][]; borders: boolean; cols: number[]; cells: CellInfo[][] }
  | { type: "section"; width: number; landscape: boolean; margins: [number, number, number, number] };

export interface Issue {
  id: string;
  /** Số thứ tự đoạn (khớp `PPara.i`). */
  para: number;
  /** Vị trí (đơn vị chuỗi JS) trong chữ của đoạn = ghép `runs[].t`. */
  start: number;
  end: number;
  wrong: string;
  suggestion: string | null;
  kind: "pair" | "telex" | "tone" | "syllable" | "dup" | "space" | "num";
  reason: string;
  /** Sửa tự động được (ghi Track Changes). */
  fixable: boolean;
}

export interface Report {
  id: string;
  name: string;
  path: string | null;
  blocks: Block[];
  changes: { label: string; count: number }[];
  formatTotal: number;
  issues: Issue[];
  notes: string[];
}

export interface SaveResult { path: string; fixed: number; failed: number; formatTotal: number }

export type Source = { id?: string; path?: string; data?: string; name?: string };

export const analyze = (source: Source, profile: Profile) => invoke<Report>("docx_analyze", { source, profile });

export const saveReviewed = (id: string, out: string, profile: Profile, accept: string[]) =>
  invoke<SaveResult>("docx_save", { id, out, profile, accept });

export const closeDoc = (id: string) => invoke("docx_close", { id }).catch(() => {});

export const openPath = (path: string, reveal: boolean) => invoke("docx_open_path", { path, reveal });

/** Đọc file kéo-thả thành base64 (không qua mảng số JSON → nhanh với file lớn). */
export function fileToBase64(f: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => {
      const s = String(r.result ?? "");
      resolve(s.slice(s.indexOf(",") + 1));
    };
    r.onerror = () => reject(r.error ?? new Error(t("common.readFailed")));
    r.readAsDataURL(f);
  });
}

/** 1.15 → "1,15" (tiếng Việt) / "1.15" (tiếng Anh). */
export const vn = (n: number) => {
  const s = String(Math.round(n * 100) / 100);
  return getLang() === "vi" ? s.replace(".", ",") : s;
};

/** Tên mẫu để hiện: mẫu mặc định "Hợp đồng chung" hiện theo ngôn ngữ. */
export const profileName = (p: Profile) => (p.name === DEFAULT_PROFILE.name ? t("review.defaultName") : p.name);

export function profileLine(p: Profile) {
  if (p.mode === "conform") return `${p.paperA4 ? "A4" : t("review.keepPaper")} · ${t("review.modeConform")}`;
  return `${p.paperA4 ? "A4" : t("review.keepPaper")} · ${p.font} ${vn(p.size)}`;
}

export function profileSummary(p: Profile) {
  if (p.mode === "conform") return t("review.sumConform");
  const parts = [t("review.sumMargins", { m: [p.marginTop, p.marginBottom, p.marginLeft, p.marginRight].map(vn).join("/") })];
  if (p.justify) parts.push(t("review.sumJustify"));
  parts.push(p.lineSpacing > 0 ? t("review.sumSpacing", { n: vn(p.lineSpacing) }) : t("review.sumKeepSpacing"));
  parts.push(t("review.sumParaSpacing", { b: vn(p.spaceBefore), a: vn(p.spaceAfter) }));
  return parts.join(" · ");
}

/** Lỗi trả về từ Rust (chuỗi) hoặc Error → chữ hiển thị. */
export const errText = (e: unknown) => (typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
