import { X } from "lucide-react";
import { useEffect, useId, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useT } from "../store/lang";

/** Modal trên cùng (mở sau) — Esc chỉ đóng modal này, không đóng cả modal bên dưới. */
const isTopmost = (el: HTMLElement | null) => {
  const all = document.querySelectorAll(".modal-backdrop");
  return !!el && all[all.length - 1] === el.parentElement;
};

/**
 * Hộp thoại nổi: nền mờ, đóng khi bấm ra ngoài / Esc / nút X. Portal vào `document.body` (một cửa sổ duy nhất).
 * Mở: đưa focus vào hộp thoại; Tab / Shift+Tab xoay vòng bên trong; đóng thì trả focus về chỗ cũ.
 */
export function Modal({ title, onClose, children, footer, width = 560 }: {
  title: ReactNode;
  onClose: () => void;
  children: ReactNode;
  /** Hàng nút cố định dưới đáy hộp (không cuộn theo nội dung). Nút chính đặt cuối. */
  footer?: ReactNode;
  width?: number;
}) {
  const tr = useT();
  const boxRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const t = setTimeout(() => {
      const el = boxRef.current;
      if (el && !el.contains(document.activeElement)) el.focus();
    }, 0);
    return () => { clearTimeout(t); if (prev && prev.isConnected) prev.focus(); };
  }, []);
  const trapTab = (e: React.KeyboardEvent) => {
    if (e.key !== "Tab") return;
    const el = boxRef.current;
    if (!el) return;
    const f = Array.from(el.querySelectorAll<HTMLElement>('button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'))
      .filter((x) => x.offsetParent !== null);
    if (!f.length) { e.preventDefault(); return; }
    const first = f[0], last = f[f.length - 1];
    if (e.shiftKey && (document.activeElement === first || document.activeElement === el)) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented || !isTopmost(boxRef.current)) return;
      onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return createPortal(
    <div className="modal-backdrop" onMouseDown={onClose}>
      <div className="modal" ref={boxRef} role="dialog" aria-modal="true" aria-labelledby={titleId} tabIndex={-1}
        style={{ width }} onMouseDown={(e) => e.stopPropagation()} onKeyDown={trapTab}>
        <div className="modal-head">
          <span className="grow" id={titleId}>{title}</span>
          <button className="icon-btn" title={tr("common.closeEsc")} aria-label={tr("common.close")} onClick={onClose}><X /></button>
        </div>
        <div className="modal-body">{children}</div>
        {footer && <div className="modal-foot">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}
