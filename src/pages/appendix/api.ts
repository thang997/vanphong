import { invoke } from "@tauri-apps/api/core";

/** Một dòng hàng hoá / công việc (Điều 1). */
export interface Item {
  name: string;
  code: string;
  maker: string;
  origin: string;
  unit: string;
  qty: number;
  price: number;
}

export interface Party { head: string; name: string; lines: string[] }

/** Nội dung phụ lục — khớp `Draft` phía Rust (docx/appendix.rs). */
export interface Draft {
  number: string;
  contractKind: string;
  contractNo: string;
  contractDate: string;
  date: string;
  bases: string[];
  parties: Party[];
  lead: string;
  decrease: boolean;
  items: Item[];
  vat: number;
  valueBefore: number;
  terms: string[];
  sign: string[];
}

export interface Lead { text: string; decrease: boolean }
export interface Defaults { draft: Draft; quick: string[]; leads: Lead[] }
export interface Contract { draft: Draft; quick: string[]; name: string; path: string | null; missing: string[] }
export interface Sheet { items: Item[]; vat: number | null; total: number | null; sheet: string }
export type Source = { path?: string; data?: string; name?: string };

export const getDefaults = () => invoke<Defaults>("appendix_defaults");
export const readContract = (source: Source) => invoke<Contract>("appendix_contract", { source });
export const readSheet = (source: Source) => invoke<Sheet>("appendix_sheet", { source });
export const readPaste = (text: string) => invoke<Sheet>("appendix_paste", { text });
export const saveAppendix = (draft: Draft, out: string, contract: string | null) =>
  invoke<void>("appendix_save", { draft, out, contract });

/* ── Tính tiền: giống hệt phía Rust (amount / totals) ── */
export const amount = (it: Item) => Math.round(it.qty * it.price);
export function totals(items: Item[], vat: number) {
  const sum = items.reduce((s, it) => s + amount(it), 0);
  const tax = Math.round((sum * vat) / 100);
  return { sum, tax, grand: sum + tax };
}

/** Số tiền kiểu Việt: 18277000 → "18.277.000" (văn bản hợp đồng luôn viết kiểu Việt). */
export const money = (n: number) => {
  const s = Math.abs(Math.round(n)).toString().replace(/\B(?=(\d{3})+(?!\d))/g, ".");
  return n < 0 ? `-${s}` : s;
};

/** Khối lượng: 2.5 → "2,5". */
export const qtyText = (q: number) => {
  const [i, d] = String(Math.round(q * 1000) / 1000).split(".");
  return d ? `${money(Number(i))},${d}` : money(Number(i));
};

/** Đọc số người dùng gõ: "1.882.000", "1,882,000", "2,5", "2.5". Không đọc được → null. */
export function parseNum(s: string): number | null {
  const t = s.replace(/[\s₫đ]|vnđ|vnd/gi, "");
  if (!t || !/^-?[\d.,]+$/.test(t) || !/\d/.test(t)) return null;
  const dots = (t.match(/\./g) ?? []).length;
  const commas = (t.match(/,/g) ?? []).length;
  const grouped = (sep: string) => t.split(sep).slice(1).every((g) => g.length === 3);
  let c: string;
  if (dots && commas) {
    const [thou, dec] = t.lastIndexOf(".") > t.lastIndexOf(",") ? [",", "."] : [".", ","];
    c = t.split(thou).join("").replace(dec, ".");
  } else if (dots) c = dots > 1 || grouped(".") ? t.split(".").join("") : t;
  else if (commas) c = commas > 1 || grouped(",") ? t.split(",").join("") : t.replace(",", ".");
  else c = t;
  const n = Number(c);
  return Number.isFinite(n) ? n : null;
}

export const blankItem = (): Item => ({ name: "", code: "", maker: "", origin: "", unit: "", qty: 1, price: 0 });
