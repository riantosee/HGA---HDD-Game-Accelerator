import fs from "node:fs";
import path from "node:path";
import zlib from "node:zlib";

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const t = Buffer.from(type);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crc]);
}

function makePng(size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) {
    const row = y * (size * 4 + 1);
    raw[row] = 0;
    for (let x = 0; x < size; x++) {
      const idx = row + 1 + x * 4;
      const nx = (x + 0.5) / size - 0.5;
      const ny = (y + 0.5) / size - 0.5;
      const r = Math.hypot(nx, ny);
      let R = 16, G = 21, B = 29, A = 255;
      if (Math.abs(nx) > 0.45 && Math.abs(ny) > 0.45) A = 0;
      else if (r > 0.25 && r < 0.36) { R = 56; G = 189; B = 248; }
      else if (r < 0.11) { R = 52; G = 211; B = 153; }
      else if (Math.abs(nx - ny * 0.7) < 0.05 && r < 0.35 && ny > 0) { R = 56; G = 189; B = 248; }
      raw[idx] = R; raw[idx + 1] = G; raw[idx + 2] = B; raw[idx + 3] = A;
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  return Buffer.concat([sig, chunk("IHDR", ihdr), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

function makeIco(pngBuf, size) {
  const hdr = Buffer.alloc(6);
  hdr.writeUInt16LE(0, 0);
  hdr.writeUInt16LE(1, 2);
  hdr.writeUInt16LE(1, 4);
  const ent = Buffer.alloc(16);
  ent[0] = size >= 256 ? 0 : size;
  ent[1] = size >= 256 ? 0 : size;
  ent.writeUInt16LE(1, 4);
  ent.writeUInt16LE(32, 6);
  ent.writeUInt32LE(pngBuf.length, 8);
  ent.writeUInt32LE(22, 12);
  return Buffer.concat([hdr, ent, pngBuf]);
}

const out = process.argv[2];
fs.mkdirSync(out, { recursive: true });
const p32 = makePng(32);
const p128 = makePng(128);
fs.writeFileSync(path.join(out, "32x32.png"), p32);
fs.writeFileSync(path.join(out, "128x128.png"), p128);
fs.writeFileSync(path.join(out, "icon.ico"), makeIco(p128, 128));
console.log("Generated icons:", p32.length, p128.length);
