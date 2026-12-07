# HANDOFF — Migrasi ChatStream Labs ke Rust

Dokumen ini untuk melanjutkan proyek di chat baru tanpa menjelaskan ulang. Terakhir diperbarui: **Tahap 1 selesai** (kode v1.2.0 sebagai dasar).

## Tujuan dari Rama
Memindahkan SELURUH aplikasi ke Rust, **tanpa mengurangi atau merusak fitur apa pun** (hanya ganti bahasa pemrograman). Bagian yang tidak mungkin Rust murni (seperti webview) boleh memakai Servo atau Blitz.
Cara kirim update: hanya file yang berubah/ditambah, dalam 1 folder (Rama menimpa sendiri), sebutkan file yang harus dihapus + lokasinya, HANDOFF di dalam folder itu.

## Rencana bertahap (disetujui)
| Tahap | Isi | Status |
|---|---|---|
| 1 | Server HTTP/SSE/WS, stats, platforms, updater, extsync, konektor YouTube/Twitch/Kick, OBS-websocket → Rust (`shell/server`, program `csl-server`) | **SELESAI (folder ini)** |
| 2 | Konektor TikTok → Rust (sekarang masih Node: `src/tt-worker.js`) lalu `node.exe` dibuang | belum |
| 3 | UI Dashboard + Chat/Donate Dock → Rust (Blitz via Dioxus, atau Servo). Putuskan setelah prototipe kecil: CSS `backdrop-filter`, `@keyframes`, `color-mix`, `filter` mungkin belum penuh di Blitz | belum |
| 4 | Halaman overlay OBS dan ekstensi Chrome → Rust dikompilasi ke WASM (sisa glue JS kecil dibuat otomatis `wasm-bindgen`; tidak bisa dihindari karena OBS/Chrome hanya menjalankan web) | belum |
Browser Dock (memuat situs orang lain) tetap WebView2, dikendalikan Rust.

## Yang berubah di Tahap 1
- **Baru `shell/server/`** (crate Rust `csl-server`): pengganti `node + sidecar.js + server.js + stats.js + platforms.js + updater.js + extsync.js + sidecar.js` yang jalan di Tauri.
  - `main.rs` (mulai, port, stdin), `bridge.rs` (protokol cangkang), `server.rs` (keadaan, SSE, pengaturan), `http.rs` (semua rute), `conn.rs` (YouTube/Twitch/Kick/TikTok-worker), `yt.rs`, `ext.rs` (ekstensi Chrome + OBS), `stats.rs`, `platforms.rs`, `targets.rs`, `updater.rs`, `extsync.rs`, `util.rs`, `tests.rs`.
  - **Protokol dengan cangkang Tauri TIDAK berubah** (JSON per baris stdin/stdout, sama dengan `sidecar.js`), jadi `main.rs` Tauri hanya diubah di 3 tempat (lihat bawah).
  - Updater dipanggil `csl-server updater check|download ...` (keluaran JSON sama).
- **Baru `src/tt-worker.js`**: pekerja Node kecil khusus TikTok (memakai `connectors.js` apa adanya). Dijalankan csl-server HANYA saat TikTok diisi dan nyala; kalau tidak, `node.exe` tidak jalan (RAM lebih hemat). Mati otomatis saat aplikasi ditutup.
- `shell/src-tauri/src/main.rs`: `spawn_sidecar` memakai `csl-server` (env `CG_DATA`, `CSL_APP_DIR`, `CSL_EXT_SRC`), `node_run` memanggil `csl-server updater ...`, dua pemanggil updater tidak lagi memakai `updater.js`.
- `shell/src-tauri/tauri.conf.json`: `externalBin` + `binaries/csl-server`.
- `scripts/build-tauri.js`: membundel `tt-worker.js` (bukan `sidecar.js`), `updater.js` tidak lagi disalin, `youtube-chat`/`axios` tidak ikut bundel.
- `scripts/version.js`: ikut menyamakan versi `shell/server/Cargo.toml`.
- `.github/workflows/build-tauri.yml`: tes Node lama (`sidecar-test`, `updater-test`) diganti `tt-worker-test`; ditambah langkah `cargo test` + build `csl-server` + tes konektor/updater palsu; `csl-server.exe` disalin ke `shell/src-tauri/binaries/csl-server-x86_64-pc-windows-msvc.exe`.
- `shell/.gitignore`: `server/target/`.
- Versi tetap **1.2.0** (workflow menaikkan sendiri ke v1.2.1 saat rilis). Mau 1.3.0: `node scripts/version.js set 1.3.0`.

## Yang SENGAJA tidak berubah
`src/server.js`, `connectors.js`, `platforms.js`, `stats.js`, `updater.js`, `sidecar.js`, `conn-worker.js`, `extsync.js`, `main.js` (Electron) dan tes lamanya masih ada di repo dan masih bisa dijalankan, tetapi **tidak dipakai lagi oleh build Tauri** (kecuali `connectors.js` untuk TikTok). Hapus setelah Rama yakin Tahap 1 berjalan baik (lihat daftar di bawah). UI (`src/ui/*`), overlay, ekstensi Chrome tidak disentuh.

## Cara memeriksa setelah build
1. Build di GitHub Actions harus hijau (termasuk `cargo test` dan tes konektor/updater).
2. Buka aplikasi: Dashboard muncul, status Koneksi bekerja, chat contoh (`Test`) tampil di dock dan overlay OBS, Laporan penonton terbuka.
3. Cek **Task Manager**: `csl-server.exe` ada; `node.exe` hanya ada kalau TikTok diisi.
4. Uji live sungguhan per platform (belum bisa diuji di lingkungan pengembangan karena tanpa internet): YouTube (teks, emoji, Super Chat, member, jumlah penonton), Twitch (chat, sub, raid, bits), Kick (chat, kicks, follow), TikTok (chat, hadiah, like), kirim chat lewat ekstensi, tombol "Tambahkan overlay ke OBS", Cek pembaruan.
5. Kalau ada yang gagal: kirim `shell-log.txt` dan `log.txt` (folder data) di chat baru.

## Pengujian yang sudah dilakukan (di Linux, bukan di Windows)
- `cargo test`: `platforms` dan `stats` dibandingkan dengan keluaran kode JS lama pada skenario yang sama (`tests/fixtures`, dibuat ulang dengan `node shell/server/tests/gen-fixtures.js`). Identik, termasuk isi `analytics.json`.
- `tests/e2e.js`: 73 langkah HTTP + 46 event SSE + 33 hook ke cangkang dijalankan di server JS lama dan server Rust, hasilnya identik (kecuali ID dock berbasis waktu).
- `tests/mock-connectors.js`: konektor YouTube/Twitch/Kick terhadap server palsu lokal (bentuk data meniru layanan asli).
- `tests/mock-updater.js`: cek/unduh/verifikasi SHA-256/penolakan checksum salah.
- `test/tt-worker-test.js`: protokol pekerja TikTok.
- Server Rust diuji bersama bundel `shell/app` asli dan pekerja TikTok Node asli.

## Risiko yang belum terbukti
- **Belum dikompilasi untuk Windows** (sandbox tanpa target Windows). Kode memakai API lintas platform; satu-satunya kode khusus Windows adalah `creation_flags(0x08000000)` untuk menyembunyikan konsol `node.exe`. Kalau build Actions merah, kirim lognya.
- Konektor YouTube sekarang ditulis sendiri (pengganti pustaka `youtube-chat` 2.2.0) berdasarkan format InnerTube. Kalau YouTube mengubah format, perbaiki `shell/server/src/yt.rs` (`fetch_live_page`, `parse_action`).
- Server tetap mendengarkan semua antarmuka (IPv4 + IPv6) seperti Node sebelumnya, bukan hanya localhost.
- Pesan galat jaringan YouTube berbeda kata-katanya dari pustaka JS (logikanya sama).

## File yang boleh dihapus (nanti, BUKAN wajib sekarang)
Tidak ada yang wajib dihapus di Tahap 1. Setelah Tahap 1 terbukti jalan dan Rama tidak lagi memakai jalur Electron/tes lama:
- `src/sidecar.js`, `src/conn-worker.js`, `src/extsync.js`, `src/updater.js`, `src/stats.js`, `src/platforms.js`, `src/server.js`, `src/main.js`, `test/sidecar-test.js`, `test/updater-test.js` (dan tes lain yang hanya menguji berkas-berkas itu, mis. bagian dari `test/smoke.js`).
- `src/connectors.js` JANGAN dihapus sampai Tahap 2 (dipakai `tt-worker.js` untuk TikTok).

## Peta cepat kode Rust
- Rute HTTP = `http.rs` (urutan sama dengan `server.js`). Pesan masuk → `Srv::push` (server.rs) → riwayat + SSE (digabung per 25 ms) + `stats.add`.
- Satu tugas tokio per platform (`conn.rs`), dihentikan dengan `abort()` + penghitung generasi `gen[i]`.
- Hook ke cangkang: `bridge.fire(nama,args)` (tanpa jawaban) / `bridge.ask(...)` (tunggu 20 dtk, nilai bawaan).
- Titik uji (env, hanya tes): `CSL_TEST_YT`, `CSL_TEST_KICK_API`, `CSL_TEST_KICK_WS`, `CSL_TEST_TW_WS`, `CSL_GH_API`, `CSL_NODE`.
