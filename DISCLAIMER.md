# Disclaimer & Notice of Risk

**PLEASE READ CAREFULLY BEFORE DOWNLOADING, BUILDING, OR USING HDD GAME ACCELERATOR (HGA).**

1. **Use Entirely at Your Own Risk ("AS IS")**
   HDD Game Accelerator is provided **"AS IS"**, without warranty of any kind, express or implied, including but not limited to merchantability, fitness for a particular purpose, or non-infringement. By running this software, you accept full and sole responsibility for its use on your system.

2. **No Creator Liability**
   The author, creator, and contributors are **NOT responsible or liable** for any direct, indirect, incidental, special, or consequential damages — including but not limited to hardware degradation, HDD/SSD failure or bad sectors, thermal issues, system freezes, BSODs, corrupted files, data loss, game crashes, or account/anti-cheat issues — arising out of or in connection with the use or inability to use this software. All operational behavior, limitations, and trade-offs have been explicitly disclosed in this repository prior to use.

3. **Hardware Health & Thermal Responsibility**
   Preloading and storage benchmarking perform real sequential read I/O operations on your physical storage drives.
   - Do **not** repeatedly run benchmarks or preloads on an aging, overheating, or failing HDD (e.g. drives showing rising bad/weak sectors in S.M.A.R.T. diagnostics).
   - Maintain backups of important data before using any storage or benchmarking utility.

4. **Realistic Performance Expectations**
   - HGA accelerates **disk read responsiveness** by warming user-selected game files into the Windows Standby List (System File Cache).
   - HGA **does NOT increase maximum GPU/CPU FPS**, does not bypass hardware bottlenecks, and cannot preload an entire 50–150 GB game if free physical RAM is limited.
   - Cache contents in Windows Standby List are volatile and managed entirely by Windows Memory Manager.

5. **Optional Elevated ETW Mode**
   Default operation runs strictly in standard-user mode (read-only file reads, no kernel drivers, no DLL injection, no game file modifications). Optional Tier-2 ETW profiling requires explicit Administrator elevation initiated by the user.

---

### Ringkasan Peringatan (Bahasa Indonesia)

**HDD Game Accelerator (HGA)** disediakan **apa adanya ("AS IS")** dan seluruh cara kerja, kelebihan, kekurangan, serta batasannya sudah dijelaskan secara transparan sejak awal.

- **Segala risiko penggunaan sepenuhnya menjadi tanggung jawab pengguna.**
- **Creator / pengembang TIDAK bertanggung jawab** atas kerusakan hardware (termasuk penurunan kesehatan/bad sector pada HDD tua atau panas), freeze/crash sistem, kehilangan data, atau dampak langsung maupun tidak langsung lainnya yang terjadi saat atau setelah menggunakan aplikasi ini.
- Selalu backup data penting Anda, pantau kesehatan/suhu HDD (S.M.A.R.T.), dan gunakan fitur preload maupun benchmark secara wajar.
