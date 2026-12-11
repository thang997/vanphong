import { lazy, Suspense, type ReactNode } from "react";
import { FileCheck2, FileText, House, type LucideIcon } from "lucide-react";
import { useNav, type Page } from "./store/nav";
import { Home } from "./pages/Home";
import { ConfirmHost } from "./ui/confirm";
import { ToastHost } from "./ui/toast";

const PdfPage = lazy(() => import("./pages/pdf"));
const ReviewPage = lazy(() => import("./pages/review"));

const NAV: { id: Page; label: string; short: string; icon: LucideIcon; color: string }[] = [
  { id: "home", label: "Trang chủ", short: "Trang chủ", icon: House, color: "var(--accent)" },
  { id: "pdf", label: "PDF", short: "PDF", icon: FileText, color: "var(--pdf)" },
  { id: "review", label: "Soát văn bản", short: "Soát VB", icon: FileCheck2, color: "var(--word)" },
];

function PageSlot({ id, children }: { id: Page; children: ReactNode }) {
  const page = useNav((s) => s.page);
  return (
    <section className="page" hidden={page !== id}>
      <Suspense fallback={<div className="page-loading"><span className="spinner" />Đang mở…</div>}>{children}</Suspense>
    </section>
  );
}

export function App() {
  const page = useNav((s) => s.page);
  const mounted = useNav((s) => s.mounted);
  const go = useNav((s) => s.go);
  const wide = page === "home";
  return (
    <div className={`app ${wide ? "nav-wide" : "nav-compact"}`}>
      <nav className="nav">
        <div className="brand">{wide ? "Văn Phòng" : "VP"}</div>
        {NAV.map((n) => (
          <button key={n.id} className={`nav-item ${page === n.id ? "on" : ""}`} onClick={() => go(n.id)} title={n.label}>
            <span className="nav-ic" style={{ color: n.color }}><n.icon /></span>
            <span className="nav-label">{wide ? n.label : n.short}</span>
          </button>
        ))}
      </nav>
      <main className="pages">
        <PageSlot id="home"><Home /></PageSlot>
        {mounted.includes("pdf") && <PageSlot id="pdf"><PdfPage /></PageSlot>}
        {mounted.includes("review") && <PageSlot id="review"><ReviewPage /></PageSlot>}
      </main>
      <ConfirmHost />
      <ToastHost />
    </div>
  );
}
