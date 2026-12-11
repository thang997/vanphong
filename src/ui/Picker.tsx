import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Check, ChevronDown } from "lucide-react";
import { createPortal } from "react-dom";

export interface PickerItem {
  id: string;
  label: string;
  hint?: string;
  selected?: boolean;
  disabled?: boolean;
}

/**
 * Danh sách chọn tự vẽ thay cho <select>: bấm nút mở bảng chọn (portal, không bị khung cuộn cắt), đánh dấu mục đang
 * chọn. Bàn phím: ↓/↑ trên nút mở bảng; trong bảng ↑/↓/Home/End, Enter chọn, Esc/Tab đóng và trả focus về nút.
 * Bảng tự đóng khi bấm ra ngoài (nghe `mousedown` ở capture phase — modal chặn bubble).
 */
export function Picker({ label, items, onPick, title, disabled, className }: {
  label: ReactNode;
  items: PickerItem[];
  onPick: (id: string) => void;
  title?: string;
  disabled?: boolean;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ left: number; top?: number; bottom?: number; width: number; maxHeight: number } | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const btn = useRef<HTMLButtonElement>(null);
  const [hi, setHi] = useState<string | null>(null);

  const place = () => {
    const r = box.current?.getBoundingClientRect();
    if (!r) return;
    const w = Math.max(r.width, 160);
    const below = window.innerHeight - r.bottom - 8;
    const above = r.top - 8;
    const up = below < 240 && above > below;
    setPos({
      left: Math.max(4, Math.min(r.left, window.innerWidth - w - 8)),
      ...(up ? { bottom: window.innerHeight - r.top + 4 } : { top: r.bottom + 4 }),
      width: w,
      maxHeight: Math.max(120, Math.min(420, (up ? above : below) - 4)),
    });
  };

  useEffect(() => {
    if (!open) return;
    place();
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!box.current?.contains(t) && !menu.current?.contains(t)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") { e.preventDefault(); setOpen(false); btn.current?.focus(); } };
    const onScroll = (e: Event) => {
      if (menu.current && e.target instanceof Node && menu.current.contains(e.target)) return;
      setOpen(false);
    };
    window.addEventListener("mousedown", onDown, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("resize", onScroll);
    window.addEventListener("scroll", onScroll, true);
    return () => {
      window.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("resize", onScroll);
      window.removeEventListener("scroll", onScroll, true);
    };
  }, [open]);

  const usable = useMemo(() => items.filter((i) => !i.disabled), [items]);
  useEffect(() => {
    if (open) setHi((usable.find((i) => i.selected) ?? usable[0])?.id ?? null);
  }, [open, usable]);
  useEffect(() => { if (open && pos) menu.current?.focus(); }, [open, pos]);

  const choose = (it: PickerItem) => {
    if (it.disabled) return;
    setOpen(false);
    btn.current?.focus();
    onPick(it.id);
  };
  const navKey = (e: React.KeyboardEvent) => {
    if (!usable.length) return;
    const at = usable.findIndex((i) => i.id === hi);
    const go = (i: number) => { e.preventDefault(); setHi(usable[(i + usable.length) % usable.length].id); };
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at < 0 ? usable.length - 1 : at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(usable.length - 1);
    else if (e.key === "Enter" || e.key === " ") { const it = usable[at >= 0 ? at : 0]; if (it) { e.preventDefault(); choose(it); } }
    else if (e.key === "Tab") setOpen(false);
    // Esc chỉ đóng bảng chọn, không đóng luôn hộp thoại chứa nó.
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setOpen(false); btn.current?.focus(); }
  };

  // Bề rộng nút theo mục dài nhất (kẹp 28 ký tự) → chọn mục khác không làm nút co giãn.
  const minCh = useMemo(() => Math.min(28, items.reduce((m, it) => Math.max(m, it.label.length), 0)), [items]);

  return (
    <div className={`picker ${className ?? ""}`} ref={box}>
      <button
        className={`picker-btn ${open ? "open" : ""}`}
        style={minCh ? { minWidth: `calc(${minCh}ch + 30px)` } : undefined}
        ref={btn}
        title={title}
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => { if (!open && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); setOpen(true); } }}
      >
        <span className="ellipsis grow">{label}</span>
        <ChevronDown className="picker-caret" />
      </button>
      {open && pos && createPortal(
        <div ref={menu} className="picker-menu" role="listbox" tabIndex={-1} onKeyDown={navKey}
          style={{ position: "fixed", left: pos.left, top: pos.top, bottom: pos.bottom, minWidth: pos.width, maxHeight: pos.maxHeight }}>
          {items.map((it) => (
            <div key={it.id} role="option" aria-selected={!!it.selected} aria-disabled={it.disabled || undefined}
              className={`picker-item ${it.selected ? "on" : ""} ${it.disabled ? "disabled" : ""} ${hi === it.id ? "hi" : ""}`}
              onMouseMove={() => { if (!it.disabled && hi !== it.id) setHi(it.id); }}
              onClick={() => choose(it)}>
              <span className="picker-check">{it.selected ? <Check /> : null}</span>
              <span className="grow ellipsis">{it.label}</span>
              {it.hint && <span className="muted small">{it.hint}</span>}
            </div>
          ))}
        </div>,
        document.body,
      )}
    </div>
  );
}
