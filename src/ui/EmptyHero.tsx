import type { ReactNode } from "react";

/**
 * Thẻ mở đầu ở màn hình trống của trang làm việc (PDF, Soát văn bản): ô icon màu loại file bên trái, tiêu đề, mô tả,
 * hàng nút (một nút chính), rồi các dòng ghi chú nhỏ. Đặt trong `.empty-page > .empty-inner`.
 */
export function EmptyHero({ kind, icon, title, desc, actions, children }: {
  kind: "pdf" | "word" | "appx";
  icon: ReactNode;
  title: string;
  desc: string;
  actions: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="card empty-hero">
      <div className={`task-ic ${kind}`}>{icon}</div>
      <div className="grow">
        <h2>{title}</h2>
        <p className="muted">{desc}</p>
        <div className="empty-actions">{actions}</div>
        {children && <div className="empty-notes">{children}</div>}
      </div>
    </div>
  );
}
