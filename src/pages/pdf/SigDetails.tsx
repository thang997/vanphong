import { useEffect, useRef, useState, type ReactNode } from "react";
import { BadgeCheck, ChevronDown, ChevronRight, CircleCheck, CircleX, Copy, Download, FileClock, Info, ShieldCheck, ShieldOff, ShieldPlus, Trash2, TriangleAlert, X } from "lucide-react";
import { Modal } from "../../ui/Modal";
import { confirmDialog } from "../../ui/confirm";
import { copyText, toast } from "../../ui/toast";
import { Loading } from "../../ui/Loading";
import { pdfApi, type CertOut, type SigOut, type SigStatus, type VerifyOut } from "./api";
import { bumpTrust, derToPem, fmtTime, useTrustVersion } from "./store";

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
  if (s.revoked) return "Chứng thư số đã bị thu hồi";
  if (s.docmdpViolation) return "Bị sửa theo cách không được phép";
  if (s.status === "invalid") return "Không hợp lệ";
  if (s.weakHash && s.trusted) return `Dùng cách mã hoá cũ (${s.weakHash})`;
  if (s.status === "unknown") return "Chưa tin cậy người ký";
  if (s.unsafeChanges) return "Hợp lệ · nội dung bị sửa sau khi ký";
  return "Hợp lệ";
}

/** Tóm tắt cả tài liệu cho dải thông báo lớn: mức, câu chính, gợi ý thêm (lời lẽ đời thường). */
export function docSummary(v: VerifyOut): { level: SigStatus; text: string; hint?: string } | null {
  const sigs = v.signatures;
  if (!sigs.length) return null;
  // Nêu đúng lý do nặng nhất (thu hồi / vi phạm chứng nhận / bị sửa…), không gộp chung.
  if (sigs.some((s) => s.revoked))
    return { level: "invalid", text: "Chữ ký KHÔNG hợp lệ — chứng thư số của người ký đã bị thu hồi trước khi ký", hint: "Không nên tin tài liệu này. Bấm Xem chi tiết để biết chứng thư nào bị thu hồi." };
  if (sigs.some((s) => s.docmdpViolation))
    return { level: "invalid", text: "Tài liệu đã được chứng nhận nhưng sau đó bị sửa theo cách không được phép", hint: "Liên hệ người gửi để lấy lại bản gốc." };
  if (sigs.some((s) => s.status === "invalid"))
    return { level: "invalid", text: "Chữ ký KHÔNG hợp lệ — tài liệu có thể đã bị sửa sau khi ký", hint: "Không nên tin nội dung tài liệu này. Liên hệ người gửi để lấy lại bản gốc." };
  if (sigs.some((s) => s.unsafeChanges))
    return { level: "unknown", text: "Chữ ký còn nguyên vẹn nhưng nội dung tài liệu đã bị sửa sau khi ký", hint: "Mở Xem chi tiết → \"Xem bản lúc ký\" để so với bản người ký đã ký." };
  if (sigs.some((s) => s.weakHash))
    return { level: "unknown", text: "Chữ ký dùng cách mã hoá cũ, không còn được coi là an toàn (SHA-1)", hint: "Tài liệu chưa bị sửa, nhưng nên đề nghị người gửi ký lại bằng chữ ký số mới." };
  if (sigs.some(sigWarn))
    return { level: "unknown", text: "Tài liệu không bị sửa sau khi ký, nhưng máy này chưa tin cậy người ký", hint: "Máy chưa biết nhà cung cấp chữ ký số của người ký. Bấm Xem chi tiết, kiểm tra thông tin rồi chọn \"Tin cậy\" nếu bạn biết nhà cung cấp này." };
  return { level: "valid", text: sigs.length > 1 ? `Cả ${sigs.length} chữ ký đều hợp lệ — tài liệu không bị sửa sau khi ký` : "Chữ ký hợp lệ — tài liệu không bị sửa sau khi ký" };
}

const kindLabel = (s: SigOut) =>
  s.kind === "pades" ? `PAdES${s.padesLevel ? ` ${s.padesLevel}` : ""}` : s.kind === "pkcs7" ? "PKCS#7 (adbe.pkcs7.detached)" : s.kind === "pkcs7sha1" ? "PKCS#7 SHA-1 (adbe.pkcs7.sha1)" : s.kind === "timestamp" ? "Dấu thời gian tài liệu (RFC 3161)" : "Không rõ";

const DOCMDP: Record<number, string> = { 1: "cấm mọi thay đổi", 2: "chỉ cho điền biểu mẫu và ký", 3: "cho điền biểu mẫu, ký và ghi chú" };

function Check({ ok, children }: { ok: "ok" | "warn" | "bad" | "info"; children: ReactNode }) {
  const icon = ok === "ok" ? <CircleCheck /> : ok === "warn" ? <TriangleAlert /> : ok === "bad" ? <CircleX /> : <Info />;
  return <div className={`sig-check ${ok}`}>{icon}<div>{children}</div></div>;
}

/** SHA-256 dạng AA:BB:… chia 2 dòng (16 byte/dòng) cho vừa hộp xác nhận. */
const shaLines = (hex: string) => (hex.match(/.{2}/g) ?? [hex]).reduce((acc, b, i) => acc + (i === 0 ? "" : i % 16 === 0 ? "\n" : ":") + b, "");

/** Hỏi rồi thêm chứng thư vào danh sách tin cậy của app. */
export async function trustCert(c: CertOut): Promise<boolean> {
  const ok = await confirmDialog({
    title: "Tin cậy chứng thư",
    message: `Tin cậy chứng thư này?\n\n${c.name}\n${c.subject}\n\nMã nhận dạng (SHA-256):\n${shaLines(c.sha256)}\n\nMọi chữ ký có chuỗi chứng thư dẫn về chứng thư này sẽ được coi là hợp lệ trên máy này. Chỉ tin cậy chứng thư bạn đã xác minh (vd. CA gốc quốc gia, nhà cung cấp chữ ký số của công ty).`,
    confirmLabel: "Tin cậy",
    danger: false,
    icon: <ShieldPlus />,
  });
  if (!ok) return false;
  try {
    await pdfApi.trustAdd(c.der);
    toast("Đã tin cậy chứng thư", "ok", c.name);
    bumpTrust();
    return true;
  } catch (e) {
    toast("Không tin cậy được chứng thư", "bad", String(e));
    return false;
  }
}

export async function untrustCert(c: Pick<CertOut, "name" | "sha256">): Promise<boolean> {
  const ok = await confirmDialog({ title: "Bỏ tin cậy", message: `Bỏ tin cậy "${c.name}"?`, confirmLabel: "Bỏ tin cậy", icon: <ShieldOff /> });
  if (!ok) return false;
  try {
    await pdfApi.trustRemove(c.sha256);
    bumpTrust();
    return true;
  } catch (e) {
    toast("Không bỏ tin cậy được", "bad", String(e));
    return false;
  }
}

async function saveCert(c: CertOut) {
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({ defaultPath: `${c.name.replace(/[\\/:*?"<>|]+/g, "_")}.cer`, filters: [{ name: "Chứng thư", extensions: ["cer", "pem", "crt"] }] });
  if (!path) return;
  try {
    await pdfApi.writeText(path, derToPem(c.der));
    toast("Đã lưu chứng thư", "ok", path);
  } catch (e) {
    toast("Không lưu được chứng thư", "bad", String(e));
  }
}

function CertCard({ c, role, open, onToggle }: { c: CertOut; role: string; open: boolean; onToggle: () => void }) {
  const expired = Date.now() / 1000 > c.notAfter;
  return (
    <div className={`cert-card ${open ? "open" : ""}`}>
      <button className="cert-head" onClick={onToggle} aria-expanded={open}>
        {open ? <ChevronDown /> : <ChevronRight />}
        <span className="cert-role">{role}</span>
        <span className="ellipsis cert-name" title={c.subject}>{c.name}</span>
        {c.userTrusted && <span className="cert-tag ok"><ShieldCheck />đã tin cậy</span>}
        {expired && <span className="cert-tag warn">đã hết hạn</span>}
      </button>
      {open && (
        <div className="cert-body">
          <dl className="pdf-kv">
            <dt>Cấp cho</dt><dd className="sel-text">{c.subject}</dd>
            <dt>Cấp bởi</dt><dd className="sel-text">{c.issuer}</dd>
            <dt>Số sê-ri</dt><dd className="mono sel-text">{c.serial}</dd>
            <dt>Hiệu lực từ</dt><dd>{fmtTime(c.notBefore)}</dd>
            <dt>Hiệu lực đến</dt><dd>{fmtTime(c.notAfter)}</dd>
            <dt>SHA-256</dt><dd className="mono sel-text small">{c.sha256.match(/.{2}/g)?.join(":")}</dd>
          </dl>
          <div className="pdf-row-wrap">
            {c.userTrusted
              ? <button onClick={() => void untrustCert(c)}><ShieldOff />Bỏ tin cậy</button>
              : <button onClick={() => void trustCert(c)}><ShieldPlus />Tin cậy chứng thư này</button>}
            <button onClick={() => void copyText(c.sha256)}><Copy />Copy SHA-256</button>
            <button onClick={() => void saveCert(c)}><Download />Lưu file .cer</button>
          </div>
        </div>
      )}
    </div>
  );
}

/** Chi tiết một chữ ký (kiểu "Signature Properties" của Acrobat) — phần kỹ thuật chỉ nằm ở đây. */
export function SigDetailsModal({ sig, busy, onClose, onShowSigned }: { sig: SigOut; busy?: boolean; onClose: () => void; onShowSigned?: (s: SigOut) => void }) {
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
    s.revoked ? "Chữ ký KHÔNG hợp lệ — chứng thư đã bị thu hồi"
    : s.docmdpViolation ? "Chứng nhận KHÔNG hợp lệ — tài liệu bị sửa theo cách không được phép"
    : s.status === "invalid" ? "Chữ ký KHÔNG hợp lệ"
    : s.status === "unknown" ? "Chưa xác định được hiệu lực chữ ký"
    : s.unsafeChanges ? "Chữ ký hợp lệ nhưng tài liệu đã bị sửa sau khi ký"
    : "Chữ ký hợp lệ";
  const top = s.chain[s.chain.length - 1];
  const roleOf = (i: number) => (i === 0 ? "Người ký" : i === s.chain.length - 1 && s.chain[i].selfSigned ? "Gốc" : "Nhà cung cấp");
  const timeText =
    s.timeSource === "timestamp" ? (s.tsVerified ? "theo dấu thời gian đã kiểm của đơn vị cấp dấu thời gian" : "theo dấu thời gian chưa kiểm được đầy đủ")
    : s.timeSource === "signer" ? "theo đồng hồ máy người ký (nằm trong chữ ký)"
    : s.timeSource === "pdf" ? "theo giờ ghi trong PDF (đồng hồ máy người ký, không được bảo vệ)"
    : "tài liệu không ghi giờ ký nên kiểm theo giờ hiện tại";
  // CA mà chuỗi dừng lại: gốc tự ký → chính nó; không thì CA cấp cho chứng thư trên cùng (file không nhúng CA đó).
  const caName = top ? (top.selfSigned ? top.name : cnOf(top.issuer)) : "";
  const chainText = (() => {
    if (s.trusted) {
      const src = s.trustSource === "app" ? "đã tin cậy trong Văn Phòng" : s.trustSource === "windows" ? "kho chứng thư của Windows" : "kho chứng thư của hệ điều hành";
      return `Danh tính người ký được tin cậy (${src}).`;
    }
    switch (s.chainError) {
      case "untrustedRoot": return `Chữ ký còn nguyên vẹn nhưng chưa xác nhận được danh tính người ký: chuỗi chứng thư dừng ở "${caName}" — nhà cung cấp này chưa được tin cậy trên máy (không có trong kho chứng thư của Windows và chưa tin cậy trong Văn Phòng). Nếu bạn tin nhà cung cấp này, bấm Tin cậy bên dưới.`;
      case "expired": return "Chứng thư người ký (hoặc nhà cung cấp trong chuỗi) đã hết hạn tại thời điểm ký.";
      case "notYetValid": return "Chứng thư người ký chưa có hiệu lực tại thời điểm ký.";
      case "chainIncomplete": return `Chữ ký còn nguyên vẹn nhưng chưa xác nhận được danh tính người ký: file không kèm chứng thư của nhà cung cấp "${caName}" và không tải được. Bạn có thể tin cậy thẳng chứng thư người ký, hoặc cài chứng thư nhà cung cấp đó vào Windows.`;
      case "issuerMismatch": {
        // Mắt xích đầu tiên mà tên CA cấp (issuer) khác tên CA kế tiếp (subject).
        const i = s.chain.findIndex((c, k) => k + 1 < s.chain.length && c.issuer !== s.chain[k + 1].subject);
        return `Chuỗi chứng thư bị lệch: "${s.chain[i]?.name ?? ""}" ghi là do "${cnOf(s.chain[i]?.issuer ?? "")}" cấp, nhưng nhà cung cấp tìm được lại tên "${cnOf(s.chain[i + 1]?.subject ?? "")}" (cùng khoá, khác tên — thường là chứng thư cấp từ hệ thống THỬ NGHIỆM). Theo chuẩn X.509 tên phải khớp nên tin cậy gốc cũng không giúp được. Chỉ tin cậy thẳng chứng thư người ký nếu bạn biết rõ người ký.`;
      }
      default: return `Không kiểm được chứng thư người ký: ${s.chainErrorText ?? ""}`;
    }
  })();
  const src = (s.revocation.source ?? "").toUpperCase();

  return (
    <Modal title={<span className="sig-modal-title"><SigIcon status={s.status} warn={!!s.unsafeChanges} />{head}</span>} onClose={onClose} width={740}>
      <div className={`sig-details ${busy ? "busy" : ""}`} aria-busy={busy}>
        {busy && <div className="sig-busy"><Loading variant="inline" label="Đang kiểm lại chữ ký…" /></div>}
        <div className={`sig-checks ${flash ? "flash" : ""}`}>
          <Check ok={intact ? "ok" : "bad"}>
            {intact ? "Tài liệu chưa bị sửa kể từ khi ký." : "Nội dung được ký đã bị sửa hoặc chữ ký bị hỏng."}
            {!intact && s.cryptoError && <div className="muted small">{s.cryptoError}</div>}
          </Check>
          {s.modifiedAfter && (
            <Check ok={s.unsafeChanges ? "warn" : "info"}>
              {s.unsafeChanges ? "Nội dung đã bị SỬA sau khi ký (có bản cập nhật thay đổi tài liệu)." : "Có bản cập nhật sau khi ký nhưng chỉ thêm chữ ký / dữ liệu kiểm tra — nội dung đã ký không đổi."}
              {onShowSigned && <div><button className="link-btn" onClick={() => onShowSigned(s)}><FileClock />Xem bản lúc ký</button></div>}
            </Check>
          )}
          <Check ok={s.trusted ? "ok" : "warn"}>
            {chainText}
            {!s.trusted && top && !top.userTrusted && (s.chainError === "untrustedRoot" || s.chainError === "chainIncomplete") && (
              <div className="sig-trust-cta">
                <button className="primary" onClick={() => void trustCert(top)}><ShieldPlus />Tin cậy "{top.name}"</button>
                <span className="muted small">Chỉ làm nếu bạn biết nhà cung cấp này (vd. CA gốc quốc gia, nhà cung cấp chữ ký số của công ty).</span>
              </div>
            )}
          </Check>
          <Check ok={s.timeSource === "timestamp" && s.tsVerified ? "ok" : "info"}>
            Kiểm tại thời điểm ký: {fmtTime(s.timeUsed)} <span className="muted">— {timeText}</span>
          </Check>
          {s.revocation.status === "revoked" ? (
            <Check ok={s.revoked ? "bad" : "warn"}>
              {s.revoked
                ? `Chứng thư "${s.revocation.cert ?? ""}" đã bị THU HỒI lúc ${fmtTime(s.revocation.revokedAt)} (${src} kèm trong file) — trước thời điểm ký.`
                : `Chứng thư "${s.revocation.cert ?? ""}" bị thu hồi lúc ${fmtTime(s.revocation.revokedAt)} (${src} kèm trong file), sau thời điểm ký đã được xác thực.`}
            </Check>
          ) : s.revocation.status === "good" ? (
            <Check ok="ok">Chứng thư chưa bị thu hồi (kiểm bằng {src} kèm trong file).</Check>
          ) : (
            <Check ok="info">File không kèm thông tin thu hồi (CRL/OCSP); chưa kiểm thu hồi qua mạng.</Check>
          )}
          {s.weakHash && <Check ok="warn">Chữ ký dùng thuật toán băm yếu {s.weakHash}; vẫn toàn vẹn nhưng không được coi là hợp lệ đầy đủ.</Check>}
          {s.docmdp != null && (
            <Check ok={s.docmdpViolation ? "bad" : "info"}>
              {s.docmdpViolation
                ? `Chữ ký chứng nhận (${DOCMDP[s.docmdp] ?? s.docmdp}) — tài liệu đã bị sửa sau khi chứng nhận theo cách KHÔNG được phép.`
                : `Chữ ký chứng nhận: ${DOCMDP[s.docmdp] ?? s.docmdp}.`}
            </Check>
          )}
        </div>

        <dl className="pdf-kv sig-kv">
          <dt>Người ký</dt><dd className="sel-text"><b>{s.signer ?? "—"}</b></dd>
          {s.reason && <><dt>Lý do</dt><dd className="sel-text">{s.reason}</dd></>}
          {s.location && <><dt>Nơi ký</dt><dd className="sel-text">{s.location}</dd></>}
          {s.contact && <><dt>Liên hệ</dt><dd className="sel-text">{s.contact}</dd></>}
          {s.tsTime && <><dt>Dấu thời gian</dt><dd>{fmtTime(s.tsTime)}{s.tsVerified ? "" : " (chưa kiểm được)"}</dd></>}
          {s.cmsTime && <><dt>Giờ máy người ký</dt><dd>{fmtTime(s.cmsTime)}</dd></>}
          {s.pdfTime && <><dt>Giờ ghi trong PDF (/M)</dt><dd>{fmtTime(s.pdfTime)}</dd></>}
          <dt>Ô chữ ký</dt><dd className="mono">{s.field}</dd>
          <dt>Định dạng</dt><dd>{kindLabel(s)}</dd>
          {s.algorithm && <><dt>Thuật toán</dt><dd>{s.algorithm}</dd></>}
        </dl>

        <div className="sig-section-title">Chuỗi chứng thư</div>
        <div className={`cert-chain ${flash ? "flash" : ""}`}>
          {s.chain.map((c, i) => (
            <CertCard key={c.sha256} c={c} role={roleOf(i)} open={openCert === i} onToggle={() => setOpenCert(openCert === i ? -1 : i)} />
          ))}
          {!s.chain.length && <div className="muted">—</div>}
        </div>
        {(s.issues.length > 0 || s.fallback) && (
          <details className="sig-issues">
            <summary>Ghi chú kỹ thuật ({s.issues.length + (s.fallback ? 1 : 0)})</summary>
            <ul>
              {s.fallback && <li className="small">Phần mềm ký ghi thuật toán dạng "rsaEncryption" (1.2.840.113549.1.1.1) — hợp lệ và rất phổ biến (Viettel, FPT, VNPT…) nhưng thư viện kiểm chính chưa hỗ trợ. Văn Phòng đã kiểm bằng bộ kiểm riêng: chữ ký, mã băm nội dung và dấu thời gian đều đúng ({s.algorithm ?? ""}).</li>}
              {s.issues.map((x, i) => <li key={i} className="mono small">{x}</li>)}
            </ul>
          </details>
        )}
        <div className="modal-actions">
          <button onClick={onClose}><X />Đóng</button>
        </div>
      </div>
    </Modal>
  );
}

/** Quản lý danh sách chứng thư đã tin cậy. */
export function TrustManagerModal({ onClose }: { onClose: () => void }) {
  const [list, setList] = useState<CertOut[] | null>(null);
  const [open, setOpen] = useState<string>("");
  const ver = useTrustVersion();
  useEffect(() => void pdfApi.trustList().then(setList).catch(() => setList([])), [ver]);
  return (
    <Modal title={<span className="sig-modal-title"><BadgeCheck />Chứng thư tin cậy</span>} onClose={onClose} width={660}>
      <div className="sig-details">
        <p className="muted small">Các chứng thư bạn đã chọn "Tin cậy" trong Văn Phòng (chỉ lưu trên máy này, tách khỏi kho chứng thư của Windows). Chứng thư Windows đã tin cậy thì không cần thêm.</p>
        {!list ? <Loading variant="row" /> : !list.length ? <div className="muted">Chưa tin cậy chứng thư nào.</div> : (
          <div className="cert-chain">
            {list.map((c) => (
              <div key={c.sha256} className="trust-row">
                <div className="grow">
                  <CertCard c={c} role={c.selfSigned ? "Gốc" : c.isCa ? "Nhà cung cấp" : "Người ký"} open={open === c.sha256} onToggle={() => setOpen(open === c.sha256 ? "" : c.sha256)} />
                </div>
                <button className="icon-btn danger" title="Bỏ tin cậy" aria-label="Bỏ tin cậy" onClick={() => void untrustCert(c)}><Trash2 /></button>
              </div>
            ))}
          </div>
        )}
        <div className="modal-actions">
          <button onClick={onClose}><X />Đóng</button>
        </div>
      </div>
    </Modal>
  );
}
