import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import { FileCheck2, FilePlus2, FileText, House, PanelLeftClose, PanelLeftOpen, Settings, type LucideIcon } from "lucide-react";
import { useNav, type Page } from "./store/nav";
import { useT, type TKey } from "./store/lang";
import { Home } from "./pages/Home";
import { ConfirmHost } from "./ui/confirm";
import { ToastHost } from "./ui/toast";
import { ShortcutsHost } from "./ui/ShortcutsSheet";
import { UpdateButton, UpdateHost, startUpdater, useAppVersion } from "./ui/updater";

const PdfPage = lazy(() => import("./pages/pdf"));
const ReviewPage = lazy(() => import("./pages/review"));
const AppendixPage = lazy(() => import("./pages/appendix"));
const SettingsPage = lazy(() => import("./pages/settings"));

type NavItem = { id: Page; label: TKey; short: TKey; icon: LucideIcon; color: string };
const NAV: NavItem[] = [
  { id: "home", label: "nav.home", short: "nav.home", icon: House, color: "var(--accent)" },
  { id: "pdf", label: "nav.pdf", short: "nav.pdf", icon: FileText, color: "var(--pdf)" },
  { id: "review", label: "nav.review", short: "nav.reviewShort", icon: FileCheck2, color: "var(--word)" },
  { id: "appendix", label: "nav.appendix", short: "nav.appendixShort", icon: FilePlus2, color: "var(--appx)" },
];
const NAV_KEY = "vanphong.navWide";

/** Menu rộng (có chữ) hay thu gọn: người dùng tự chọn, nhớ cho lần sau — không tự đổi theo trang. */
function useNavWide() {
  const [wide, setWide] = useState(() => localStorage.getItem(NAV_KEY) !== "0");
  const toggle = () => setWide((w) => {
    localStorage.setItem(NAV_KEY, w ? "0" : "1");
    return !w;
  });
  return [wide, toggle] as const;
}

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
  const mounted = useNav((s) => s.mounted);
  const tr = useT();
  const version = useAppVersion();
  const [wide, toggleWide] = useNavWide();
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
        <button className="nav-item nav-toggle" onClick={toggleWide} title={tr(wide ? "nav.collapse" : "nav.expand")}
          aria-expanded={wide}>
          <span className="nav-ic">{wide ? <PanelLeftClose /> : <PanelLeftOpen />}</span>
          {wide && <span className="nav-label">{tr("nav.collapse")}</span>}
        </button>
        {version && <div className="nav-version" title={tr("settings.versionLine", { version })}>v{version}</div>}
      </nav>
      <main className="pages">
        <PageSlot id="home"><Home /></PageSlot>
        {mounted.includes("pdf") && <PageSlot id="pdf"><PdfPage /></PageSlot>}
        {mounted.includes("review") && <PageSlot id="review"><ReviewPage /></PageSlot>}
        {mounted.includes("appendix") && <PageSlot id="appendix"><AppendixPage /></PageSlot>}
        {mounted.includes("settings") && <PageSlot id="settings"><SettingsPage /></PageSlot>}
      </main>
      <ConfirmHost />
      <ToastHost />
      <ShortcutsHost />
      <UpdateHost />
    </div>
  );
}
