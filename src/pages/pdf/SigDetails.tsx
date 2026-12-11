import { useEffect, useRef, useState, type ReactNode } from "react";
import { BadgeCheck, ChevronDown, ChevronRight, CircleCheck, CircleX, Copy, Download, FileClock, Info, ShieldCheck, ShieldOff, ShieldPlus, Trash2, TriangleAlert, X } from "lucide-react";
import { Modal } from "../../ui/Modal";
import { confirmDialog } from "../../ui/confirm";
import { copyText, toast } from "../../ui/toast";
import { Loading } from "../../ui/Loading";
import { pdfApi, type CertOut, type SigOut, type SigStatus, type VerifyOut } from "./api";
import { bumpTrust, derToPem, fmtTime, useTrustVersion } from "./store";
import { t, useT } from "../../store/lang";

/** Icon trạng thái chữ ký (màu theo lớp .sig-ic.<status>). */
export function SigIcon({ status, warn }: { status: SigStatus; warn?: boolean }) {
  if (status === "invalid") return <CircleX className="sig-ic invalid" />;
  if (status === "unknown" || warn) return <TriangleAlert className="sig-ic unknown" />;
  return <CircleCheck className="sig-ic valid" />;
}

/** Chữ ký "có vấn đề" theo nghĩa Acrobat: không hợp lệ / chưa xác định / có sửa nội dung sau khi ký. */
export const sigWarn = (s: SigOut) => s.status !== "valid" || s.unsafeChanges === true;

/** Tên chung (CN) trong một DN, không có thì cả DN. */
export const cnOf = (dn: string) => /CN=([^,]+)/.exec(dn)?.[1] ?? dn;

/** Nhà cung cấp chữ ký số (CA cấp chứng thư cho người ký). */
export const providerOf = (s: SigOut) => (s.chain[0] ? (s.chain[1]?.name ?? cnOf(s.chain[0].issuer)) : null);

/** Trạng thái ngắn của một chữ ký (thẻ trong panel). */
export function sigStateText(s: SigOut) {
  if (s.revoked) return t("sig.stRevoked");
  if (s.docmdpViolation) return t("sig.stDocmdp");
  if (s.status === "invalid") return t("sig.stInvalid");
  if (s.weakHash && s.trusted) return t("sig.stWeak", { hash: s.weakHash });
  if (s.status === "unknown") return t("sig.stUntrusted");
  if (s.unsafeChanges) return t("sig.stModified");
  return t("sig.stValid");
}

/** Tóm tắt cả tài liệu cho dải thông báo lớn: mức, câu chính, gợi ý thêm (lời lẽ đời thường). */
export function docSummary(v: VerifyOut): { level: SigStatus; text: string; hint?: string } | null {
  const sigs = v.signatures;
  if (!sigs.length) return null;
  // Nêu đúng lý do nặng nhất (thu hồi / vi phạm chứng nhận / bị sửa…), không gộp chung.
  if (sigs.some((s) => s.revoked))
    return { level: "invalid", text: t("sig.sumRevoked"), hint: t("sig.sumRevokedHint") };
  if (sigs.some((s) => s.docmdpViolation))
    return { level: "invalid", text: t("sig.sumDocmdp"), hint: t("sig.sumAskSender") };
  if (sigs.some((s) => s.status === "invalid"))
    return { level: "invalid", text: t("sig.sumInvalid"), hint: t("sig.sumInvalidHint") };
  if (sigs.some((s) => s.unsafeChanges))
    return { level: "unknown", text: t("sig.sumModified"), hint: t("sig.sumModifiedHint") };
  if (sigs.some((s) => s.weakHash))
    return { level: "unknown", text: t("sig.sumWeak"), hint: t("sig.sumWeakHint") };
  if (sigs.some(sigWarn))
    return { level: "unknown", text: t("sig.sumUntrusted"), hint: t("sig.sumUntrustedHint") };
  return { level: "valid", text: sigs.length > 1 ? t("sig.sumAllValid", { count: sigs.length }) : t("sig.sumValid") };
}

const kindLabel = (s: SigOut) =>
  s.kind === "pades" ? `PAdES${s.padesLevel ? ` ${s.padesLevel}` : ""}` : s.kind === "pkcs7" ? "PKCS#7 (adbe.pkcs7.detached)" : s.kind === "pkcs7sha1" ? "PKCS#7 SHA-1 (adbe.pkcs7.sha1)" : s.kind === "timestamp" ? t("sig.kindTimestamp") : t("sig.kindUnknown");

const docmdpText = (p: number) => (p === 1 ? t("sig.mdp1") : p === 2 ? t("sig.mdp2") : p === 3 ? t("sig.mdp3") : String(p));

function Check({ ok, children }: { ok: "ok" | "warn" | "bad" | "info"; children: ReactNode }) {
  const icon = ok === "ok" ? <CircleCheck /> : ok === "warn" ? <TriangleAlert /> : ok === "bad" ? <CircleX /> : <Info />;
  return <div className={`sig-check ${ok}`}>{icon}<div>{children}</div></div>;
}

/** SHA-256 dạng AA:BB:… chia 2 dòng (16 byte/dòng) cho vừa hộp xác nhận. */
const shaLines = (hex: string) => (hex.match(/.{2}/g) ?? [hex]).reduce((acc, b, i) => acc + (i === 0 ? "" : i % 16 === 0 ? "\n" : ":") + b, "");

/** Hỏi rồi thêm chứng thư vào danh sách tin cậy của app. */
export async function trustCert(c: CertOut): Promise<boolean> {
  const ok = await confirmDialog({
    title: t("sig.trustTitle"),
    message: t("sig.trustMsg", { name: c.name, subject: c.subject, sha: shaLines(c.sha256) }),
    confirmLabel: t("sig.trust"),
    danger: false,
    icon: <ShieldPlus />,
  });
  if (!ok) return false;
  try {
    await pdfApi.trustAdd(c.der);
    toast(t("sig.trusted"), "ok", c.name);
    bumpTrust();
    return true;
  } catch (e) {
    toast(t("sig.trustFailed"), "bad", String(e));
    return false;
  }
}

export async function untrustCert(c: Pick<CertOut, "name" | "sha256">): Promise<boolean> {
  const ok = await confirmDialog({ title: t("sig.untrust"), message: t("sig.untrustMsg", { name: c.name }), confirmLabel: t("sig.untrust"), icon: <ShieldOff /> });
  if (!ok) return false;
  try {
    await pdfApi.trustRemove(c.sha256);
    bumpTrust();
    return true;
  } catch (e) {
    toast(t("sig.untrustFailed"), "bad", String(e));
    return false;
  }
}

async function saveCert(c: CertOut) {
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({ defaultPath: `${c.name.replace(/[\\/:*?"<>|]+/g, "_")}.cer`, filters: [{ name: t("sig.certFilter"), extensions: ["cer", "pem", "crt"] }] });
  if (!path) return;
  try {
    await pdfApi.writeText(path, derToPem(c.der));
    toast(t("sig.certSaved"), "ok", path);
  } catch (e) {
    toast(t("sig.certSaveFailed"), "bad", String(e));
  }
}

function CertCard({ c, role, open, onToggle }: { c: CertOut; role: string; open: boolean; onToggle: () => void }) {
  const tr = useT();
  const expired = Date.now() / 1000 > c.notAfter;
  return (
    <div className={`cert-card ${open ? "open" : ""}`}>
      <button className="cert-head" onClick={onToggle} aria-expanded={open}>
        {open ? <ChevronDown /> : <ChevronRight />}
        <span className="cert-role">{role}</span>
        <span className="ellipsis cert-name" title={c.subject}>{c.name}</span>
        {c.userTrusted && <span className="cert-tag ok"><ShieldCheck />{tr("sig.tagTrusted")}</span>}
        {expired && <span className="cert-tag warn">{tr("sig.tagExpired")}</span>}
      </button>
      {open && (
        <div className="cert-body">
          <dl className="pdf-kv">
            <dt>{tr("sig.issuedTo")}</dt><dd className="sel-text">{c.subject}</dd>
            <dt>{tr("sig.issuedBy")}</dt><dd className="sel-text">{c.issuer}</dd>
            <dt>{tr("sig.serial")}</dt><dd className="mono sel-text">{c.serial}</dd>
            <dt>{tr("sig.validFrom")}</dt><dd>{fmtTime(c.notBefore)}</dd>
            <dt>{tr("sig.validTo")}</dt><dd>{fmtTime(c.notAfter)}</dd>
            <dt>SHA-256</dt><dd className="mono sel-text small">{c.sha256.match(/.{2}/g)?.join(":")}</dd>
          </dl>
          <div className="pdf-row-wrap">
            {c.userTrusted
              ? <button onClick={() => void untrustCert(c)}><ShieldOff />{tr("sig.untrust")}</button>
              : <button onClick={() => void trustCert(c)}><ShieldPlus />{tr("sig.trustThis")}</button>}
            <button onClick={() => void copyText(c.sha256)}><Copy />{tr("sig.copySha")}</button>
            <button onClick={() => void saveCert(c)}><Download />{tr("sig.saveCer")}</button>
          </div>
        </div>
      )}
    </div>
  );
}

/** Chi tiết một chữ ký (kiểu "Signature Properties" của Acrobat) — phần kỹ thuật chỉ nằm ở đây. */
export function SigDetailsModal({ sig, busy, onClose, onShowSigned }: { sig: SigOut; busy?: boolean; onClose: () => void; onShowSigned?: (s: SigOut) => void }) {
  const tr = useT();
  const [openCert, setOpenCert] = useState<number>(-1);
  // Kiểm lại xong (sau khi tin cậy / bỏ tin cậy) → nháy phần đã cập nhật.
  const [flash, setFlash] = useState(false);
  const wasBusy = useRef(false);
  useEffect(() => {
    if (wasBusy.current && !busy) {
      setFlash(true);
      const id = setTimeout(() => setFlash(false), 1400);
      wasBusy.current = false;
      return () => clearTimeout(id);
    }
    wasBusy.current = !!busy;
  }, [busy]);
  const s = sig;
  const intact = s.integrityOk && s.digestOk && s.cryptoOk;
  const head =
    tr(s.revoked ? "sig.headRevoked"
    : s.docmdpViolation ? "sig.headDocmdp"
    : s.status === "invalid" ? "sig.headInvalid"
    : s.status === "unknown" ? "sig.headUnknown"
    : s.unsafeChanges ? "sig.headModified"
    : "sig.headValid");
  const top = s.chain[s.chain.length - 1];
  const roleOf = (i: number) => tr(i === 0 ? "sig.roleSigner" : i === s.chain.length - 1 && s.chain[i].selfSigned ? "sig.roleRoot" : "sig.roleProvider");
  const timeText =
    tr(s.timeSource === "timestamp" ? (s.tsVerified ? "sig.timeTs" : "sig.timeTsUnchecked")
    : s.timeSource === "signer" ? "sig.timeSigner"
    : s.timeSource === "pdf" ? "sig.timePdf"
    : "sig.timeNow");
  // CA mà chuỗi dừng lại: gốc tự ký → chính nó; không thì CA cấp cho chứng thư trên cùng (file không nhúng CA đó).
  const caName = top ? (top.selfSigned ? top.name : cnOf(top.issuer)) : "";
  const chainText = (() => {
    if (s.trusted) {
      const src = tr(s.trustSource === "app" ? "sig.srcApp" : s.trustSource === "windows" ? "sig.srcWindows" : "sig.srcSystem");
      return tr("sig.chainTrusted", { src });
    }
    switch (s.chainError) {
      case "untrustedRoot": return tr("sig.chainUntrustedRoot", { ca: caName });
      case "expired": return tr("sig.chainExpired");
      case "notYetValid": return tr("sig.chainNotYet");
      case "chainIncomplete": return tr("sig.chainIncomplete", { ca: caName });
      case "issuerMismatch": {
        // Mắt xích đầu tiên mà tên CA cấp (issuer) khác tên CA kế tiếp (subject).
        const i = s.chain.findIndex((c, k) => k + 1 < s.chain.length && c.issuer !== s.chain[k + 1].subject);
        return tr("sig.chainMismatch", { cert: s.chain[i]?.name ?? "", issuer: cnOf(s.chain[i]?.issuer ?? ""), found: cnOf(s.chain[i + 1]?.subject ?? "") });
      }
      default: return tr("sig.chainError", { error: s.chainErrorText ?? "" });
    }
  })();
  const src = (s.revocation.source ?? "").toUpperCase();

  return (
    <Modal title={<span className="sig-modal-title"><SigIcon status={s.status} warn={!!s.unsafeChanges} />{head}</span>} onClose={onClose} width={740}>
      <div className={`sig-details ${busy ? "busy" : ""}`} aria-busy={busy}>
        {busy && <div className="sig-busy"><Loading variant="inline" label={tr("sig.rechecking")} /></div>}
        <div className={`sig-checks ${flash ? "flash" : ""}`}>
          <Check ok={intact ? "ok" : "bad"}>
            {tr(intact ? "sig.intact" : "sig.notIntact")}
            {!intact && s.cryptoError && <div className="muted small">{s.cryptoError}</div>}
          </Check>
          {s.modifiedAfter && (
            <Check ok={s.unsafeChanges ? "warn" : "info"}>
              {tr(s.unsafeChanges ? "sig.changedAfter" : "sig.safeUpdate")}
              {onShowSigned && <div><button className="link-btn" onClick={() => onShowSigned(s)}><FileClock />{tr("sig.showSigned")}</button></div>}
            </Check>
          )}
          <Check ok={s.trusted ? "ok" : "warn"}>
            {chainText}
            {!s.trusted && top && !top.userTrusted && (s.chainError === "untrustedRoot" || s.chainError === "chainIncomplete") && (
              <div className="sig-trust-cta">
                <button className="primary" onClick={() => void trustCert(top)}><ShieldPlus />{tr("sig.trustNamed", { name: top.name })}</button>
                <span className="muted small">{tr("sig.trustOnlyIf")}</span>
              </div>
            )}
          </Check>
          <Check ok={s.timeSource === "timestamp" && s.tsVerified ? "ok" : "info"}>
            {tr("sig.checkedAt", { time: fmtTime(s.timeUsed) })} <span className="muted">— {timeText}</span>
          </Check>
          {s.revocation.status === "revoked" ? (
            <Check ok={s.revoked ? "bad" : "warn"}>
              {s.revoked
                ? tr("sig.revokedBefore", { cert: s.revocation.cert ?? "", time: fmtTime(s.revocation.revokedAt), src })
                : tr("sig.revokedAfter", { cert: s.revocation.cert ?? "", time: fmtTime(s.revocation.revokedAt), src })}
            </Check>
          ) : s.revocation.status === "good" ? (
            <Check ok="ok">{tr("sig.notRevoked", { src })}</Check>
          ) : (
            <Check ok="info">{tr("sig.noRevInfo")}</Check>
          )}
          {s.weakHash && <Check ok="warn">{tr("sig.weakHash", { hash: s.weakHash })}</Check>}
          {s.docmdp != null && (
            <Check ok={s.docmdpViolation ? "bad" : "info"}>
              {s.docmdpViolation
                ? tr("sig.certifyViolated", { mode: docmdpText(s.docmdp) })
                : tr("sig.certify", { mode: docmdpText(s.docmdp) })}
            </Check>
          )}
        </div>

        <dl className="pdf-kv sig-kv">
          <dt>{tr("sig.kSigner")}</dt><dd className="sel-text"><b>{s.signer ?? "—"}</b></dd>
          {s.reason && <><dt>{tr("sig.kReason")}</dt><dd className="sel-text">{s.reason}</dd></>}
          {s.location && <><dt>{tr("sig.kLocation")}</dt><dd className="sel-text">{s.location}</dd></>}
          {s.contact && <><dt>{tr("sig.kContact")}</dt><dd className="sel-text">{s.contact}</dd></>}
          {s.tsTime && <><dt>{tr("sig.kTimestamp")}</dt><dd>{fmtTime(s.tsTime)}{s.tsVerified ? "" : ` ${tr("sig.unchecked")}`}</dd></>}
          {s.cmsTime && <><dt>{tr("sig.kSignerClock")}</dt><dd>{fmtTime(s.cmsTime)}</dd></>}
          {s.pdfTime && <><dt>{tr("sig.kPdfTime")}</dt><dd>{fmtTime(s.pdfTime)}</dd></>}
          <dt>{tr("sig.kField")}</dt><dd className="mono">{s.field}</dd>
          <dt>{tr("sig.kFormat")}</dt><dd>{kindLabel(s)}</dd>
          {s.algorithm && <><dt>{tr("sig.kAlgorithm")}</dt><dd>{s.algorithm}</dd></>}
        </dl>

        <div className="sig-section-title">{tr("sig.chain")}</div>
        <div className={`cert-chain ${flash ? "flash" : ""}`}>
          {s.chain.map((c, i) => (
            <CertCard key={c.sha256} c={c} role={roleOf(i)} open={openCert === i} onToggle={() => setOpenCert(openCert === i ? -1 : i)} />
          ))}
          {!s.chain.length && <div className="muted">—</div>}
        </div>
        {(s.issues.length > 0 || s.fallback) && (
          <details className="sig-issues">
            <summary>{tr("sig.techNotes", { count: s.issues.length + (s.fallback ? 1 : 0) })}</summary>
            <ul>
              {s.fallback && <li className="small">{tr("sig.fallback", { alg: s.algorithm ?? "" })}</li>}
              {s.issues.map((x, i) => <li key={i} className="mono small">{x}</li>)}
            </ul>
          </details>
        )}
        <div className="modal-actions">
          <button onClick={onClose}><X />{tr("common.close")}</button>
        </div>
      </div>
    </Modal>
  );
}

/** Quản lý danh sách chứng thư đã tin cậy. */
export function TrustManagerModal({ onClose }: { onClose: () => void }) {
  const tr = useT();
  const [list, setList] = useState<CertOut[] | null>(null);
  const [open, setOpen] = useState<string>("");
  const ver = useTrustVersion();
  useEffect(() => void pdfApi.trustList().then(setList).catch(() => setList([])), [ver]);
  return (
    <Modal title={<span className="sig-modal-title"><BadgeCheck />{tr("sig.trustListTitle")}</span>} onClose={onClose} width={660}>
      <div className="sig-details">
        <p className="muted small">{tr("sig.trustListDesc")}</p>
        {!list ? <Loading variant="row" /> : !list.length ? <div className="muted">{tr("sig.trustListEmpty")}</div> : (
          <div className="cert-chain">
            {list.map((c) => (
              <div key={c.sha256} className="trust-row">
                <div className="grow">
                  <CertCard c={c} role={tr(c.selfSigned ? "sig.roleRoot" : c.isCa ? "sig.roleProvider" : "sig.roleSigner")} open={open === c.sha256} onToggle={() => setOpen(open === c.sha256 ? "" : c.sha256)} />
                </div>
                <button className="icon-btn danger" title={tr("sig.untrust")} aria-label={tr("sig.untrust")} onClick={() => void untrustCert(c)}><Trash2 /></button>
              </div>
            ))}
          </div>
        )}
        <div className="modal-actions">
          <button onClick={onClose}><X />{tr("common.close")}</button>
        </div>
      </div>
    </Modal>
  );
}
