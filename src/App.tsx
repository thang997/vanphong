import { lazy, Suspense, useEffect, type ReactNode } from "react";
import { FileCheck2, FileText, House, Settings, type LucideIcon } from "lucide-react";
import { useNav, type Page } from "./store/nav";
import { useT, type TKey } from "./store/lang";
import { Home } from "./pages/Home";
import { ConfirmHost } from "./ui/confirm";
import { ToastHost } from "./ui/toast";
import { ShortcutsHost } from "./ui/ShortcutsSheet";
import { UpdateButton, UpdateHost, startUpdater, useAppVersion } from "./ui/updater";

const PdfPage = lazy(() => import("./pages/pdf"));
const ReviewPage = lazy(() => import("./pages/review"));
const SettingsPage = lazy(() => import("./pages/settings"));

type NavItem = { id: Page; label: TKey; short: TKey; icon: LucideIcon; color: string };
const NAV: NavItem[] = [
  { id: "home", label: "nav.home", short: "nav.home", icon: House, color: "var(--accent)" },
  { id: "pdf", label: "nav.pdf", short: "nav.pdf", icon: FileText, color: "var(--pdf)" },
  { id: "review", label: "nav.review", short: "nav.reviewShort", icon: FileCheck2, color: "var(--word)" },
];
const SETTINGS: NavItem = { id: "settings", label: "nav.settings", short: "nav.settings", icon: Settings, color: "var(--muted)" };

function PageSlot({ id, children }: { id: Page; children: ReactNode }) {
  const page = useNav((s) => s.page);
  const tr = useT();
  return (
    <section className="page" hidden={page !== id}>
      <Suspense fallback={<div className="page-loading"><span className="spinner" />{tr("common.opening")}</div>}>{children}</Suspense>
    </section>
  );
}

function NavButton({ n, wide }: { n: NavItem; wide: boolean }) {
  const page = useNav((s) => s.page);
  const go = useNav((s) => s.go);
  const tr = useT();
  return (
    <button className={`nav-item ${page === n.id ? "on" : ""}`} onClick={() => go(n.id)} title={tr(n.label)}
      aria-current={page === n.id ? "page" : undefined}>
      <span className="nav-ic" style={{ color: n.color }}><n.icon /></span>
      <span className="nav-label">{tr(wide ? n.label : n.short)}</span>
    </button>
  );
}

export function App() {
  const page = useNav((s) => s.page);
  const mounted = useNav((s) => s.mounted);
  const tr = useT();
  const version = useAppVersion();
  const wide = page === "home" || page === "settings";
  // Kiểm tra cập nhật: 3s sau khi mở + mỗi 30 phút (chỉ bản cài).
  useEffect(() => startUpdater(), []);
  return (
    <div className={`app ${wide ? "nav-wide" : "nav-compact"}`}>
      <nav className="nav">
        <div className="brand">
          <img src="/favicon.png" alt="" className="brand-logo" />
          {wide && <span>{tr("app.name")}</span>}
        </div>
        {NAV.map((n) => <NavButton key={n.id} n={n} wide={wide} />)}
        <span className="grow" />
        <UpdateButton compact={!wide} />
        <NavButton n={SETTINGS} wide={wide} />
        {version && <div className="nav-version" title={tr("settings.versionLine", { version })}>v{version}</div>}
      </nav>
      <main className="pages">
        <PageSlot id="home"><Home /></PageSlot>
        {mounted.includes("pdf") && <PageSlot id="pdf"><PdfPage /></PageSlot>}
        {mounted.includes("review") && <PageSlot id="review"><ReviewPage /></PageSlot>}
        {mounted.includes("settings") && <PageSlot id="settings"><SettingsPage /></PageSlot>}
      </main>
      <ConfirmHost />
      <ToastHost />
      <ShortcutsHost />
      <UpdateHost />
    </div>
  );
}
