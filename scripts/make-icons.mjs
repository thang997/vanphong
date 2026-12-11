// Sinh icon Văn Phòng: ô vuông bo góc xanh dương + tờ giấy trắng gấp góc + dấu tích xanh lá (đã soát / chữ ký hợp lệ).
// Chạy: node scripts/make-icons.mjs  (npm run icons)
// Ghi ra src-tauri/icons/* (ico, png, icns) và public/favicon.png. Vẽ bằng code, không cần file thiết kế.
import { deflateSync } from "node:zlib";
import { writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const ROOT = join(import.meta.dirname, "..");
const SS = 4; // supersample để khử răng cưa

const BLUE_TOP = [0x3b, 0x86, 0xf5];
const BLUE_BOT = [0x0f, 0x5b, 0xd8];
const FOLD = [0xc9, 0xd9, 0xf6];
const LINE = [0xb4, 0xc3, 0xdc];
const CHECK = [0x1a, 0x9e, 0x4b];

/* ── Hình học (toạ độ chuẩn hoá 0..1) ─────────── */

/** Hình chữ nhật bo góc: tâm (cx, cy), nửa cạnh (hw, hh), bán kính r → khoảng cách có dấu. */
const box = (x, y, cx, cy, hw, hh, r) => {
  const qx = Math.abs(x - cx) - (hw - r);
  const qy = Math.abs(y - cy) - (hh - r);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
};

const capsule = (x, y, ax, ay, bx, by, w) => {
  // Khoảng cách tới đoạn thẳng AB, trừ nửa độ dày.
  const pax = x - ax, pay = y - ay, bax = bx - ax, bay = by - ay;
  const t = Math.max(0, Math.min(1, (pax * bax + pay * bay) / (bax * bax + bay * bay || 1)));
  return Math.hypot(pax - bax * t, pay - bay * t) - w;
};

// Khử răng cưa bằng trung bình SS×SS mẫu, nên ở đây chỉ cần cắt cứng.
const hit = (d) => (d <= 0 ? 1 : 0);

// Tờ giấy: x 0.24..0.70, y 0.16..0.82; góc trên phải gấp (cạnh 0.15).
const DOC = { l: 0.24, r: 0.7, t: 0.16, b: 0.82, fold: 0.15 };
const docBox = (x, y) => box(x, y, (DOC.l + DOC.r) / 2, (DOC.t + DOC.b) / 2, (DOC.r - DOC.l) / 2, (DOC.b - DOC.t) / 2, 0.035);

/** Vẽ icon ở độ phân giải S (đã supersample), trả mảng RGBA 8-bit. */
function render(S) {
  const N = S * SS;
  const buf = new Float64Array(N * N * 4); // RGBA, đã nhân trước alpha
  const small = S <= 24; // icon nhỏ: bỏ dòng chữ cho đỡ rối

  for (let py = 0; py < N; py++) {
    const y = (py + 0.5) / N;
    for (let px = 0; px < N; px++) {
      const x = (px + 0.5) / N;
      const i = (py * N + px) * 4;
      const over = (rgb, a) => {
        if (a <= 0) return;
        buf[i] = (rgb[0] / 255) * a + buf[i] * (1 - a);
        buf[i + 1] = (rgb[1] / 255) * a + buf[i + 1] * (1 - a);
        buf[i + 2] = (rgb[2] / 255) * a + buf[i + 2] * (1 - a);
        buf[i + 3] = a + buf[i + 3] * (1 - a);
      };
      const mix = (c1, c2, t) => c1.map((v, k) => v + (c2[k] - v) * t);

      // Nền: ô vuông bo góc 22%, gradient xanh dương từ trên xuống.
      over(mix(BLUE_TOP, BLUE_BOT, y), hit(box(x, y, 0.5, 0.5, 0.5, 0.5, 0.22)));

      // Bóng nhẹ dưới tờ giấy.
      over([8, 40, 110], hit(docBox(x, y - 0.02)) * 0.28);

      // Tờ giấy trắng, cắt góc trên phải theo đường chéo; nếp gấp là tam giác dưới-trái của góc bị cắt.
      const fx = x - (DOC.r - DOC.fold), fy = y - DOC.t;
      const cut = fx > fy;
      over([255, 255, 255], hit(docBox(x, y)) && !cut ? 1 : 0);
      over(FOLD, fx >= 0 && fy >= 0 && fy <= DOC.fold && fx <= fy ? 1 : 0);

      // Dòng chữ.
      if (!small) {
        for (const [ly, lr] of [[0.33, 0.5], [0.42, 0.6], [0.51, 0.47]]) over(LINE, hit(capsule(x, y, 0.32, ly, lr, ly, 0.02)));
      }

      // Dấu tích: hình tròn xanh lá có viền màu nền + tích trắng (góc dưới phải tờ giấy).
      const cx = 0.67, cy = 0.69, R = 0.175;
      const dc = Math.hypot(x - cx, y - cy);
      over(mix(BLUE_TOP, BLUE_BOT, y), hit(dc - R - 0.035));
      over(CHECK, hit(dc - R));
      const tick = Math.min(
        capsule(x, y, cx - 0.08, cy + 0.005, cx - 0.022, cy + 0.062, 0.03),
        capsule(x, y, cx - 0.022, cy + 0.062, cx + 0.085, cy - 0.055, 0.03),
      );
      over([255, 255, 255], hit(tick));
    }
  }

  // Thu nhỏ SS×SS (cộng alpha đã nhân trước) → S×S.
  const out = Buffer.alloc(S * S * 4);
  for (let y = 0; y < S; y++) {
    for (let x = 0; x < S; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let sy = 0; sy < SS; sy++) {
        for (let sx = 0; sx < SS; sx++) {
          const i = ((y * SS + sy) * N + (x * SS + sx)) * 4;
          r += buf[i]; g += buf[i + 1]; b += buf[i + 2]; a += buf[i + 3];
        }
      }
      const o = (y * S + x) * 4;
      if (a > 0) {
        out[o] = Math.round((r / a) * 255);
        out[o + 1] = Math.round((g / a) * 255);
        out[o + 2] = Math.round((b / a) * 255);
      }
      out[o + 3] = Math.round((a / (SS * SS)) * 255);
    }
  }
  return out;
}

/* ── PNG ──────────────────────────────────────── */

const CRC = (() => {
  const t = new Int32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c;
  }
  return (buf) => {
    let c = -1;
    for (const b of buf) c = t[(c ^ b) & 0xff] ^ (c >>> 8);
    return (c ^ -1) >>> 0;
  };
})();

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(CRC(td));
  return Buffer.concat([len, td, crc]);
}

function png(S, rgba) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(S, 0);
  ihdr.writeUInt32BE(S, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  // 10,11,12 = 0 (deflate, không filter, không interlace)
  const raw = Buffer.alloc(S * (S * 4 + 1)); // mỗi dòng có 1 byte filter = 0
  for (let y = 0; y < S; y++) {
    raw[y * (S * 4 + 1)] = 0;
    rgba.copy(raw, y * (S * 4 + 1) + 1, y * S * 4, (y + 1) * S * 4);
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/* ── ICO (các entry là PNG nhúng, Windows Vista+ đọc được) ── */

function ico(entries) {
  const head = Buffer.alloc(6);
  head.writeUInt16LE(0, 0);
  head.writeUInt16LE(1, 2); // 1 = icon
  head.writeUInt16LE(entries.length, 4);
  const dir = Buffer.alloc(16 * entries.length);
  let offset = head.length + dir.length;
  entries.forEach(({ size, data }, i) => {
    const o = i * 16;
    dir[o] = size >= 256 ? 0 : size;
    dir[o + 1] = size >= 256 ? 0 : size;
    dir[o + 2] = 0; // palette
    dir[o + 3] = 0;
    dir.writeUInt16LE(1, o + 4); // planes
    dir.writeUInt16LE(32, o + 6); // bpp
    dir.writeUInt32LE(data.length, o + 8);
    dir.writeUInt32LE(offset, o + 12);
    offset += data.length;
  });
  return Buffer.concat([head, dir, ...entries.map((e) => e.data)]);
}

/* ── ICNS (macOS; mỗi entry là PNG nhúng, macOS 10.7+ đọc được) ── */

function icns(entries) {
  // entries: [{ type: "ic07", data }]. Mỗi entry: type (4) + length (4, tính cả 8 byte) + data.
  const parts = [];
  for (const { type, data } of entries) {
    const head = Buffer.alloc(8);
    head.write(type, 0, 4, "ascii");
    head.writeUInt32BE(data.length + 8, 4);
    parts.push(head, data);
  }
  const body = Buffer.concat(parts);
  const head = Buffer.alloc(8);
  head.write("icns", 0, 4, "ascii");
  head.writeUInt32BE(body.length + 8, 4);
  return Buffer.concat([head, body]);
}

/* ── Ghi file ─────────────────────────────────── */

const SIZES = [16, 24, 32, 48, 64, 128, 256];
const entries = SIZES.map((size) => ({ size, data: png(size, render(size)) }));

const out = (name) => join(ROOT, "src-tauri/icons", name);
mkdirSync(join(ROOT, "src-tauri/icons"), { recursive: true });

// Windows
writeFileSync(out("icon.ico"), ico(entries));
writeFileSync(join(ROOT, "public/favicon.png"), entries.at(-1).data);

// Linux (Tauri đọc bộ PNG chuẩn này)
const pngAt = (size) => png(size, render(size));
writeFileSync(out("32x32.png"), pngAt(32));
writeFileSync(out("128x128.png"), pngAt(128));
writeFileSync(out("128x128@2x.png"), pngAt(256));
writeFileSync(out("icon.png"), pngAt(512));

// macOS (.icns nhúng PNG, đủ kích thước cho Dock/Retina)
writeFileSync(
  out("icon.icns"),
  icns([
    { type: "ic07", data: pngAt(128) }, // 128×128
    { type: "ic08", data: pngAt(256) }, // 256×256
    { type: "ic09", data: pngAt(512) }, // 512×512
  ]),
);

console.log(`Đã ghi icon.ico (${SIZES.join(", ")}), PNG 32/128/256/512, icon.icns, public/favicon.png`);
