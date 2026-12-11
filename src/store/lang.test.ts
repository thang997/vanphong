import { describe, expect, it } from "vitest";
import vi from "../locales/vi.json";
import en from "../locales/en.json";
import { loadLang, tIn, type TKey } from "./lang";

/** Mọi khoá lá dạng "a.b.c" → chuỗi. */
function leaves(o: unknown, prefix = ""): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(o as Record<string, unknown>)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (typeof v === "string") out[key] = v;
    else Object.assign(out, leaves(v, key));
  }
  return out;
}
const vars = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("locales", () => {
  const V = leaves(vi);
  const E = leaves(en);

  it("vi.json và en.json có cùng bộ khoá", () => {
    expect(Object.keys(E).filter((k) => !(k in V))).toEqual([]);
    expect(Object.keys(V).filter((k) => !(k in E))).toEqual([]);
  });

  it("mỗi khoá có cùng biến {tên} ở hai ngôn ngữ", () => {
    const bad = Object.keys(V).filter((k) => k in E && vars(V[k]).join() !== vars(E[k]).join());
    expect(bad).toEqual([]);
  });

  it("không có chuỗi rỗng", () => {
    expect(Object.entries({ ...V, ...E }).filter(([, s]) => !s.trim()).map(([k]) => k)).toEqual([]);
  });
});

describe("tIn / interpolation", () => {
  it("tiếng Việt có sẵn, chèn biến", () => {
    expect(tIn("vi", "common.daysAgo", { n: 3 })).toBe("3 ngày trước");
    expect(tIn("vi", "update.available", { version: "1.2.3" })).toBe("Có bản mới v1.2.3");
  });

  it("tiếng Anh nạp lười rồi chèn biến", async () => {
    await loadLang("en");
    expect(tIn("en", "common.daysAgo", { n: 2 })).toBe("2 days ago");
    expect(tIn("en", "pdf.redactDone", { chars: 5, images: 1 })).toContain("5 character(s) and 1 image(s)");
  });

  it("biến không truyền thì giữ nguyên, null thành rỗng", () => {
    expect(tIn("vi", "common.daysAgo")).toBe("{n} ngày trước");
    expect(tIn("vi", "common.daysAgo", { n: null })).toBe(" ngày trước");
  });

  it("khoá không tồn tại → hiện chính khoá", () => {
    expect(tIn("en", "nope.missing" as TKey)).toBe("nope.missing");
  });
});
