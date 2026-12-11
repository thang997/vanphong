import { useSyncExternalStore, type ReactNode } from "react";
import { Check, Trash2, X } from "lucide-react";
import { Modal } from "./Modal";
import { t, useT } from "../store/lang";

interface Req {
  title: string;
  message: ReactNode;
  confirmLabel: string;
  danger: boolean;
  icon?: ReactNode;
  resolve: (ok: boolean) => void;
}

let current: Req | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());

/** Hỏi xác nhận (dùng chung). Trả về Promise<boolean>. `<ConfirmHost/>` đặt một lần ở App. */
export function confirmDialog(opts: {
  title?: string;
  /** Chuỗi, hoặc phần tử có chữ đậm dựng bằng `rich(tr(...), {...})`. */
  message: ReactNode;
  confirmLabel?: string;
  danger?: boolean;
  /** Icon nút xác nhận (mặc định: Trash2 khi danger, Check khi không). */
  icon?: ReactNode;
}): Promise<boolean> {
  return new Promise<boolean>((resolve) => {
    // Hộp cũ chưa trả lời → coi như huỷ.
    current?.resolve(false);
    current = {
      title: opts.title ?? t("common.confirm"),
      message: opts.message,
      confirmLabel: opts.confirmLabel ?? t("common.delete"),
      danger: opts.danger ?? true,
      icon: opts.icon,
      resolve,
    };
    emit();
  });
}

function close(ok: boolean) {
  const c = current;
  current = null;
  emit();
  c?.resolve(ok);
}

export function ConfirmHost() {
  const req = useSyncExternalStore((cb) => { subs.add(cb); return () => { subs.delete(cb); }; }, () => current);
  const tr = useT();
  if (!req) return null;
  return (
    <Modal title={req.title} width={460} onClose={() => close(false)}>
      <div className="confirm-body">
        <div className="confirm-msg">{req.message}</div>
        <div className="modal-actions">
          <button onClick={() => close(false)}><X />{tr("common.cancel")}</button>
          <button className={req.danger ? "danger primary" : "primary"} autoFocus onClick={() => close(true)}>
            {req.icon ?? (req.danger ? <Trash2 /> : <Check />)}{req.confirmLabel}
          </button>
        </div>
      </div>
    </Modal>
  );
}
