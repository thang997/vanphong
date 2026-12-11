import { useState, type ReactNode } from "react";
import { Check, Download, FileDown, FileUp, Info, Keyboard, Languages, Monitor, Moon, Palette, RefreshCw, Sun, Database } from "lucide-react";
import { setThemePref, useThemePref, type ThemePref } from "../../store/theme";
import { setLang, useLang, useT, type Lang, type TKey } from "../../store/lang";
import { ShortcutTable } from "../../ui/ShortcutsSheet";
import { checkForUpdate, openUpdateModal, useAppVersion, useUpdateState } from "../../ui/updater";
import { exportConfig, importConfig } from "../../ui/configTransfer";
import { Spinner } from "../../ui/Loading";
import "./settings.css";

/** Trang "Cài đặt": giao diện, ngôn ngữ, phím tắt, giới thiệu + cập nhật, xuất/nhập cài đặt. */

function Section({ icon, title, desc, children }: { icon: ReactNode; title: string; desc?: string; children: ReactNode }) {
  return (
    <section className="card st-section">
      <div className="st-head">
        <span className="st-head-ic">{icon}</span>
        <div>
          <h3>{title}</h3>
          {desc && <div className="muted small">{desc}</div>}
        </div>
      </div>
      <div className="st-body">{children}</div>
    </section>
  );
}

/** Ô xem trước nhỏ của một theme (vẽ bằng CSS, màu cố định theo theme đó). */
function ThemePreview({ kind }: { kind: "light" | "dark" | "system" }) {
  if (kind === "system") {
    return (
      <div className="st-preview split">
        <div className="st-preview light"><ThemeMock /></div>
        <div className="st-preview dark"><ThemeMock /></div>
      </div>
    );
  }
  return <div className={`st-preview ${kind}`}><ThemeMock /></div>;
}

function ThemeMock() {
  return (
    <>
      <span className="pv-nav"><i /><i /><i /></span>
      <span className="pv-main"><b /><span className="pv-card"><i /><i /></span><span className="pv-btn" /></span>
    </>
  );
}

const THEMES: { id: ThemePref; label: TKey; icon: ReactNode }[] = [
  { id: "light", label: "settings.themeLight", icon: <Sun /> },
  { id: "dark", label: "settings.themeDark", icon: <Moon /> },
  { id: "system", label: "settings.themeSystem", icon: <Monitor /> },
];

const LANG_OPTS: { id: Lang; label: string; sub: TKey }[] = [
  { id: "vi", label: "Tiếng Việt", sub: "settings.langViSub" },
  { id: "en", label: "English", sub: "settings.langEnSub" },
];

function UpdateStatus() {
  const s = useUpdateState();
  const tr = useT();
  if (s.kind === "checking") return <span className="muted st-inline"><Spinner />{tr("update.checking")}</span>;
  if (s.kind === "none") return <span className="st-inline st-ok"><Check />{tr("update.latest")}</span>;
  if (s.kind === "downloading") return <span className="muted st-inline"><Spinner />{tr("update.downloadingShort", { version: s.update.version })}</span>;
  if (s.kind === "ready") {
    return (
      <button className="primary small" onClick={openUpdateModal}><Download />{tr("update.available", { version: s.update.version })}</button>
    );
  }
  return null;
}

export default function SettingsPage() {
  const tr = useT();
  const pref = useThemePref();
  const lang = useLang();
  const version = useAppVersion();
  const [data, setData] = useState<{ kind: "ok" | "bad"; text: string } | null>(null);

  const doExport = async () => {
    setData(null);
    try {
      const p = await exportConfig();
      if (p) setData({ kind: "ok", text: tr("settings.exported", { path: p }) });
    } catch (e) {
      setData({ kind: "bad", text: e instanceof Error ? e.message : String(e) });
    }
  };
  const doImport = async () => {
    setData(null);
    try { await importConfig(); } catch (e) { setData({ kind: "bad", text: e instanceof Error ? e.message : String(e) }); }
  };

  return (
    <div className="st">
      <div className="st-inner">
        <h1>{tr("settings.title")}</h1>

        <Section icon={<Palette />} title={tr("settings.appearance")} desc={tr("settings.appearanceDesc")}>
          <div className="st-choices" role="radiogroup" aria-label={tr("settings.appearance")}>
            {THEMES.map((th) => (
              <button key={th.id} role="radio" aria-checked={pref === th.id} className={`st-choice ${pref === th.id ? "on" : ""}`}
                onClick={() => setThemePref(th.id)}>
                <ThemePreview kind={th.id} />
                <span className="st-choice-label">{th.icon}{tr(th.label)}{pref === th.id && <Check className="st-check" />}</span>
              </button>
            ))}
          </div>
        </Section>

        <Section icon={<Languages />} title={tr("settings.language")} desc={tr("settings.languageDesc")}>
          <div className="st-langs" role="radiogroup" aria-label={tr("settings.language")}>
            {LANG_OPTS.map((l) => (
              <button key={l.id} role="radio" aria-checked={lang === l.id} className={`st-lang ${lang === l.id ? "on" : ""}`}
                onClick={() => setLang(l.id)}>
                <span className="st-lang-code">{l.id.toUpperCase()}</span>
                <span className="st-lang-text"><b>{l.label}</b><span className="muted small">{tr(l.sub)}</span></span>
                {lang === l.id && <Check className="st-check" />}
              </button>
            ))}
          </div>
        </Section>

        <Section icon={<Keyboard />} title={tr("settings.shortcuts")} desc={tr("settings.shortcutsDesc")}>
          <ShortcutTable />
        </Section>

        <Section icon={<Info />} title={tr("settings.about")}>
          <div className="st-about">
            <img src="/favicon.png" alt="" className="st-logo" />
            <div className="grow">
              <div className="st-app-name">{tr("app.name")}</div>
              <div className="muted small">{tr("settings.versionLine", { version: version || "—" })}</div>
              <div className="muted small">{tr("app.tagline")}</div>
            </div>
            <div className="st-about-actions">
              <UpdateStatus />
              <button onClick={() => void checkForUpdate(true)}><RefreshCw />{tr("update.check")}</button>
            </div>
          </div>
        </Section>

        <Section icon={<Database />} title={tr("settings.data")} desc={tr("settings.dataDesc")}>
          <div className="st-row">
            <button onClick={() => void doExport()}><FileDown />{tr("settings.export")}</button>
            <button onClick={() => void doImport()}><FileUp />{tr("settings.import")}</button>
          </div>
          {data && <div className={`banner ${data.kind} st-banner`}>{data.text}</div>}
        </Section>
      </div>
    </div>
  );
}
