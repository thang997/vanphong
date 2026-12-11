import type { ReactNode } from "react";
import { useT } from "../store/lang";

/** Vòng xoay — trong nút dùng thay icon. */
export function Spinner({ className }: { className?: string }) {
  return <span className={`spinner ${className ?? ""}`} aria-hidden />;
}

/**
 * "Đang tải" dùng chung: `center` (giữa khung), `row` (một dòng trong danh sách), `inline` (cùng dòng chữ).
 */
export function Loading({ label, variant = "center" }: { label?: ReactNode; variant?: "center" | "row" | "inline" }) {
  const tr = useT();
  const text = label ?? tr("common.loading");
  const cls = `loading loading-${variant}`;
  if (variant === "inline") return <span className={cls}><Spinner /><span>{text}</span></span>;
  return <div className={cls}><Spinner /><span>{text}</span></div>;
}
