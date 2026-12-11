import { useSyncExternalStore } from "react";
import { CircleCheck, Clock, Download, RotateCw, X } from "lucide-react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Modal } from "./Modal";
import { Spinner } from "./Loading";
import { t, useT } from "../store/lang";

/**
 * Tự cập nhật (port từ DevStation) — tải + giữ bản mới ở PHÍA RUST (`src-tauri/src/update.rs`):
 *   App kiểm tra latest.json 3s sau khi mở + mỗi 30 phút → có bản mới thì Rust TỰ TẢI NGẦM (kiểm chữ ký, không hiện gì)
 *   → xong phát `vp-update` → cuối menu trái hiện nút "Có bản mới vX" → bấm → hộp thoại ghi chú:
 *   "Khởi động lại ngay" = cài (NSIS quiet) + mở lại; "Để sau" = giữ bản đã tải, TẮT HẲN APP LÀ CÀI LUÔN.
 * Không chạy ở `app:dev` và ngoài Tauri.
 */

/** Thông tin bản mới (từ Rust `UpdInfo`). */
interface UpdInfo { version: string; currentVersion: string; body?: string | null }
interface UpdStatus { phase: "idle" | "downloading" | "ready"; info: UpdInfo | null; done: number; total: number }

type State =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "none" }
  | { kind: "downloading"; update: UpdInfo; done: number; total: number }
  | { kind: "ready"; update: UpdInfo }
  | { kind: "installing"; update: UpdInfo }
  | { kind: "error"; message: string };

let state: State = { kind: "idle" };
let modalOpen = false;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
const set = (s: State) => { state = s; emit(); };
const subscribe = (cb: () => void) => { subs.add(cb); return () => { subs.delete(cb); }; };

export const useUpdateState = () => useSyncExternalStore(subscribe, () => state);

/** Version đang chạy (đọc từ binary qua getVersion; ngoài Tauri thì rỗng). Nạp một lần. */
let appVersion = "";
if (isTauri()) {
  void import("@tauri-apps/api/app")
    .then((m) => m.getVersion())
    .then((v) => { appVersion = v; emit(); })
    .catch(() => {});
}
export const useAppVersion = () => useSyncExternalStore(subscribe, () => appVersion);
const useModalOpen = () => useSyncExternalStore(subscribe, () => modalOpen);
export const openUpdateModal = () => { modalOpen = true; emit(); pollWhileDownloading(); };
const closeUpdateModal = () => { modalOpen = false; emit(); };

const enabled = isTauri() && !import.meta.env.DEV;

/** Áp trạng thái từ Rust (không đè trạng thái "đang cài"). */
function apply(st: UpdStatus) {
  if (state.kind === "installing") return;
  if (st.phase === "ready" && st.info) set({ kind: "ready", update: st.info });
  else if (st.phase === "downloading" && st.info) set({ kind: "downloading", update: st.info, done: st.done, total: st.total });
}

/** Đọc trạng thái lúc mở + nghe `vp-update` của Rust. Gọi một lần ở App (trong effect). */
let started = false;
export function startUpdater() {
  if (!enabled || started) return () => {};
  started = true;
  void invoke<UpdStatus>("update_status").then(apply).catch(() => {});
  void import("@tauri-apps/api/event").then(({ listen }) => listen<UpdStatus>("vp-update", (e) => apply(e.payload))).catch(() => {});
  const first = setTimeout(() => void checkForUpdate(), 3000);
  const every = setInterval(() => void checkForUpdate(), 30 * 60 * 1000);
  return () => { clearTimeout(first); clearInterval(every); started = false; };
}

/** Hộp thoại đang mở lúc tải → đọc tiến trình mỗi 500ms cho thanh %. */
let polling = false;
function pollWhileDownloading() {
  if (!enabled || polling) return;
  polling = true;
  const tick = async () => {
    if (!modalOpen || state.kind !== "downloading") { polling = false; return; }
    apply(await invoke<UpdStatus>("update_status").catch(() => ({ phase: "idle", info: null, done: 0, total: 0 } as UpdStatus)));
    setTimeout(() => void tick(), 500);
  };
  void tick();
}

/** Kiểm tra bản mới (Rust tự tải ngầm nếu có). `manual` = người dùng bấm (mở hộp thoại báo kết quả, kể cả lỗi). */
export async function checkForUpdate(manual = false) {
  if (!enabled) {
    if (manual) { set({ kind: "error", message: t("update.onlyInstalled") }); openUpdateModal(); }
    return;
  }
  if (state.kind === "checking" || state.kind === "downloading" || state.kind === "ready" || state.kind === "installing") {
    if (manual) openUpdateModal();
    return;
  }
  set({ kind: "checking" });
  if (manual) { openUpdateModal(); setTimeout(pollWhileDownloading, 800); }
  try {
    const st = await invoke<UpdStatus>("update_check");
    if (st.phase === "idle") set({ kind: "none" });
    else apply(st);
  } catch (e) {
    // Lỗi mạng khi tự kiểm tra → im lặng (thử lại lần sau); chỉ báo khi người dùng tự bấm.
    set(manual ? { kind: "error", message: String(e) } : { kind: "idle" });
  }
}

/** "Khởi động lại ngay": Rust cài bản đã tải + mở lại app. */
async function restartToUpdate(update: UpdInfo) {
  set({ kind: "installing", update });
  try {
    await invoke("update_install");
  } catch (e) {
    set({ kind: "error", message: String(e) });
  }
}

/** Nút cuối menu trái: đang tải ngầm → không hiện gì; tải xong → "Có bản mới vX"; đang cài → vòng xoay. */
export function UpdateButton({ compact }: { compact?: boolean }) {
  const s = useUpdateState();
  const tr = useT();
  if (s.kind !== "ready" && s.kind !== "installing") return null;
  const label = s.kind === "ready" ? tr("update.available", { version: s.update.version }) : tr("update.installing");
  return (
    <button className="nav-update" onClick={openUpdateModal} title={label}>
      {s.kind === "ready" ? <Download /> : <Spinner />}
      <span className="nav-update-label">{compact ? `v${s.update.version}` : label}</span>
    </button>
  );
}

/** Hộp thoại cập nhật — đặt một lần ở App. */
export function UpdateHost() {
  const open = useModalOpen();
  const s = useUpdateState();
  const tr = useT();
  if (!open) return null;
  const busy = s.kind === "installing";
  const upd = s.kind === "downloading" || s.kind === "ready" || s.kind === "installing" ? s.update : null;
  return (
    <Modal title={tr("update.title")} width={500} onClose={() => { if (!busy) closeUpdateModal(); }}>
      <div className="update-body">
        {s.kind === "checking" && <div className="muted update-line"><Spinner />{tr("update.checking")}</div>}
        {s.kind === "none" && <div className="update-line"><CircleCheck className="ok-ic" />{tr("update.latest")}</div>}
        {s.kind === "error" && <div className="error-box">{s.message}</div>}
        {upd && (
          <>
            <div>
              {tr("update.newVersion")} <b>v{upd.version}</b>
              <span className="muted"> ({tr("update.current", { version: upd.currentVersion })})</span>
            </div>
            {upd.body && <pre className="update-notes">{upd.body}</pre>}
            {s.kind === "downloading" && (
              <div>
                <div className={`update-bar${s.total ? "" : " indeterminate"}`}><div style={s.total ? { width: `${Math.min(100, (s.done / s.total) * 100)}%` } : undefined} /></div>
                <div className="muted small">{tr("update.downloading")}</div>
              </div>
            )}
            {s.kind === "ready" && <div className="muted small">{tr("update.restartHint")}</div>}
            {s.kind === "installing" && <div className="muted small">{tr("update.installing")}</div>}
          </>
        )}
        <div className="modal-actions">
          {s.kind === "ready" ? (
            <>
              <button onClick={closeUpdateModal}><Clock />{tr("update.later")}</button>
              <button className="primary" onClick={() => void restartToUpdate(s.update)}><RotateCw />{tr("update.restartNow")}</button>
            </>
          ) : (
            <button disabled={busy} onClick={closeUpdateModal}><X />{tr("common.close")}</button>
          )}
        </div>
      </div>
    </Modal>
  );
}
