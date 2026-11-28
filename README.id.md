<p align="right">
  <strong>Bahasa:</strong> <a href="README.md">English</a> | Bahasa Indonesia
</p>

# HDD Game Accelerator (HGA)

Aplikasi desktop native Windows 10/11 untuk mempercepat responsivitas penyimpanan game pada **HDD mekanis**, dibangun dengan **Rust**, **Tauri 2**, **React + TypeScript**, **Tailwind CSS**, dan **SQLite**.

HGA mengurangi waktu tunggu baca disk dan *stutter/hitching* akibat keterlambatan HDD pada **game pilihan pengguna** dengan cara memanaskan file-file prioritas game ke dalam **Windows Standby List (System File Cache)** melalui pembacaan sekuensial terkontrol — lengkap dengan telemetri Win32 nyata, pengaman RAM & kesibukan disk otomatis, auto-deteksi **Steam / Epic / Folder**, dukungan **Multi-Bahasa (`EN / ID`)**, serta benchmark *Cold vs Warm* yang terukur.

**Bukan "Game Booster" palsu. Tanpa driver kernel. Tanpa injeksi DLL. Tanpa memodifikasi file game.**

---

## Cara Kerja Sistem (Sketsa Ringkas)

![Cara Kerja HDD Game Accelerator](docs/images/how-hga-works-sketch.jpg)

1. **Pilih Game di HDD (`1. PICK HDD GAME`):** Deteksi otomatis game dari Steam, Epic Games, atau folder kustom — HGA memeriksa sinyal fisik storage Win32 (`IOCTL` *seek penalty*, TRIM, bus) untuk mengenali HDD mekanis, dan **Anda sendiri** yang memilih game mana yang ditambahkan.
2. **Urutkan File Kritis (`2. RANK KEY FILES`):** Memindai folder game (*read-only*) untuk memberi skor prioritas pada file eksekusi (`.exe`), library inti (`.dll`), *shader cache*, dan header arsip `.pak` (mendukung *ETW Kernel Profiling* opsional jika dijalankan sebagai Admin).
3. **Preload Aman ke RAM (`3. PRELOAD TO RAM`):** Membaca file prioritas secara berurutan dengan prioritas I/O latar belakang rendah ke **Windows Standby List (RAM)** — selalu menyisakan cadangan RAM wajib untuk Windows, melambat/jeda otomatis saat disk sibuk atau RAM tertekan, dan langsung berhenti begitu game dijalankan.
4. **Main Lebih Lancar (`4. PLAY SMOOTHER!`):** Saat game membaca file yang sudah dipanaskan, Windows langsung melayaninya dari RAM (~1.900 MB/s, beban HDD `0%`) alih-alih menunggu piringan HDD berputar mencari sektor (~77 MB/s).

---

> [!WARNING]
> **Disclaimer — Gunakan Sepenuhnya dengan Risiko Sendiri ("AS IS")**
>
> Seluruh cara kerja, keterbatasan teknis, dan efek samping aplikasi ini telah dijelaskan secara terbuka di sini dan pada [`DISCLAIMER.md`](DISCLAIMER.md). Dengan mengunduh, mengompilasi, atau menjalankan HDD Game Accelerator, Anda memahami dan menyetujui bahwa **segala risiko penggunaan sepenuhnya menjadi tanggung jawab pengguna**. Creator dan kontributor **TIDAK bertanggung jawab** atas kerusakan hardware, keausan/bad sector HDD atau SSD, masalah suhu, freeze/crash sistem, kehilangan data, maupun dampak langsung atau tidak langsung lainnya.

---

## Fitur Utama

- **Preloading Windows Standby List Nyata:** Pembacaan berurutan (`FILE_FLAG_SEQUENTIAL_SCAN`) di prioritas latar belakang (`THREAD_MODE_BACKGROUND_BEGIN`). Tidak pernah mengunci RAM (`VirtualLock`) dan tidak memaksa batas cache global Windows.
- **Deteksi HDD/SSD Multi-Sinyal:** Memanfaatkan Win32 `DeviceIoControl` tanpa perlu hak Admin, ditambah opsi *override* manual per drive untuk controller SATA/ATA lawas.
- **Adaptive Scheduler & Pengaman Sumber Daya:** Budget RAM dinamis dari `GlobalMemoryStatusEx`, pemantauan kesibukan disk via PDH, pembatalan instan (*Cancel*), dan berhenti otomatis saat game mulai berjalan.
- **Auto-Deteksi Steam / Epic / Folder:** Membaca Registry Steam, `libraryfolders.vdf`, `appmanifest_*.acf`, manifest Epic Games, serta pemindaian folder kustom.
- **Profiling 2-Tier:** Tier-1 standar (heuristik struktur aset + revalidasi metadata) dan Tier-2 opsional (ETW Kernel File I/O khusus saat dijalankan sebagai Administrator).
- **Benchmark Jujur (Cold vs Warm):** Membandingkan baca langsung dari piringan HDD (`FILE_FLAG_NO_BUFFERING`) vs baca dari *Windows Standby List*, ditambah telemetri peluncuran game yang tersimpan di SQLite.
- **UI Gelap Modern, Multi-Bahasa (`EN / ID`), & Sangat Hemat RAM:** Ukuran bundle JS hanya ~61 KB gzip, grafik SVG murni tanpa library berat, tanpa `backdrop-blur` boros GPU, jeda polling otomatis saat jendela tersembunyi, dan shortcut `Ctrl+1..7`.

---

## Batasan & Efek Samping yang Jujur

| Aspek | Kondisi Nyata |
|---|---|
| **FPS** | **TIDAK menaikkan FPS maksimum GPU/CPU.** Hanya mengurangi jeda loading dan *stutter* yang disebabkan keterlambatan baca HDD. |
| **Kapasitas RAM** | Ukuran preload dibatasi sisa RAM bebas dikurangi headroom OS (mis. ~1,5–2,5 GB pada PC 12 GB RAM). Hanya file startup/shader/header prioritas yang dipanaskan, bukan seluruh game 60–150 GB. |
| **Cache Sementara** | Isi Standby List hilang saat restart dan dapat digeser alami oleh Windows jika Anda membuka aplikasi/browser berat sebelum main game. |
| **Kesehatan & Suhu HDD** | Preload & benchmark melakukan pembacaan sekuensial nyata pada HDD. Hindari spam benchmark/preload pada HDD yang panas (>45–50°C) atau menunjukkan peningkatan *bad sector* di S.M.A.R.T. |
| **Tips Hemat RAM** | Setelah status preload menjadi **`COMPLETED`**, Anda boleh menutup aplikasi HGA sebelum main — file yang sudah masuk Windows Standby List tetap bertahan di RAM. |
| **SmartScreen** | Karena rilis open-source belum di-*code-sign* berbayar, Windows SmartScreen bisa menampilkan peringatan saat pertama kali dijalankan. Verifikasi file dengan `SHA256SUMS.txt` atau build sendiri dari source code. |

---

## Cara Build dari Source (Windows 10 / 11)

```powershell
# 1. Build frontend
cd apps/desktop
npm ci
npm run build
cd ../..

# 2. Jalankan seluruh automated tests
cargo test --workspace --exclude hga-desktop

# 3. Build installer Windows NSIS (MSVC)
cd apps/desktop
npx tauri build --bundles nsis
```

---

## Lisensi

Dirilis di bawah [Lisensi MIT](LICENSE). Baca [`DISCLAIMER.md`](DISCLAIMER.md) untuk pernyataan lengkap mengenai risiko dan pembebasan tanggung jawab.
