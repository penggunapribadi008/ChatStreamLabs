# HANDOFF — Migrasi ChatStream Labs ke Rust

Dokumen ini untuk melanjutkan proyek di chat baru tanpa menjelaskan ulang. Terakhir diperbarui: **Tahap 2 selesai** (kode v1.2.0 sebagai dasar; Tahap 1 dan 2 dikirim sebagai dua folder terpisah).

## Tujuan dari Rama
Memindahkan SELURUH aplikasi ke Rust, **tanpa mengurangi atau merusak fitur apa pun** (hanya ganti bahasa pemrograman). Bagian yang tidak mungkin Rust murni (seperti webview) boleh memakai Servo atau Blitz.
Cara kirim update: hanya file yang berubah/ditambah, dalam 1 folder (Rama menimpa sendiri), sebutkan file yang harus dihapus + lokasinya, HANDOFF di dalam folder itu.

## Rencana bertahap (disetujui)
| Tahap | Isi | Status |
|---|---|---|
| 1 | Server HTTP/SSE/WS, stats, platforms, updater, extsync, konektor YouTube/Twitch/Kick, OBS-websocket → Rust (`shell/server`, program `csl-server`) | **SELESAI** |
| 2 | Konektor TikTok → Rust (`shell/server/src/tiktok.rs`, `pb.rs`), `node.exe` dan `tt-worker.js` dibuang | **SELESAI (folder ini)** |
| 3 | UI Dashboard + Chat Dock → Rust (Blitz). Prototipe render selesai; kedipan Chat Dock diperbaiki; 3a langkah 1 (pesan chat) selesai; menunggu keputusan arsitektur (ganti cangkang Tauri) | **sedang: 3a** |
| 4 | Halaman overlay OBS dan ekstensi Chrome → Rust dikompilasi ke WASM (sisa glue JS kecil dibuat otomatis `wasm-bindgen`; tidak bisa dihindari karena OBS/Chrome hanya menjalankan web) | belum |
Browser Dock (memuat situs orang lain) tetap WebView2, dikendalikan Rust.

## Yang berubah di Tahap 1
- **Baru `shell/server/`** (crate Rust `csl-server`): pengganti `node + sidecar.js + server.js + stats.js + platforms.js + updater.js + extsync.js + sidecar.js` yang jalan di Tauri.
  - `main.rs` (mulai, port, stdin), `bridge.rs` (protokol cangkang), `server.rs` (keadaan, SSE, pengaturan), `http.rs` (semua rute), `conn.rs` (YouTube/Twitch/Kick/TikTok-worker), `yt.rs`, `ext.rs` (ekstensi Chrome + OBS), `stats.rs`, `platforms.rs`, `targets.rs`, `updater.rs`, `extsync.rs`, `util.rs`, `tests.rs`.
  - **Protokol dengan cangkang Tauri TIDAK berubah** (JSON per baris stdin/stdout, sama dengan `sidecar.js`), jadi `main.rs` Tauri hanya diubah di 3 tempat (lihat bawah).
  - Updater dipanggil `csl-server updater check|download ...` (keluaran JSON sama).
- (Tahap 1 sementara memakai `src/tt-worker.js` + `node.exe` untuk TikTok; DIBUANG di Tahap 2.)
- `shell/src-tauri/src/main.rs`: `spawn_sidecar` memakai `csl-server` (env `CG_DATA`, `CSL_APP_DIR`, `CSL_EXT_SRC`), `node_run` memanggil `csl-server updater ...`, dua pemanggil updater tidak lagi memakai `updater.js`.
- `shell/src-tauri/tauri.conf.json`: `externalBin` + `binaries/csl-server`.
- `scripts/build-tauri.js`: membundel `tt-worker.js` (bukan `sidecar.js`), `updater.js` tidak lagi disalin, `youtube-chat`/`axios` tidak ikut bundel.
- `scripts/version.js`: ikut menyamakan versi `shell/server/Cargo.toml`.
- `.github/workflows/build-tauri.yml`: tes Node lama (`sidecar-test`, `updater-test`) diganti `tt-worker-test`; ditambah langkah `cargo test` + build `csl-server` + tes konektor/updater palsu; `csl-server.exe` disalin ke `shell/src-tauri/binaries/csl-server-x86_64-pc-windows-msvc.exe`.
- `shell/.gitignore`: `server/target/`.
- Versi tetap **1.2.0** (workflow menaikkan sendiri ke v1.2.1 saat rilis). Mau 1.3.0: `node scripts/version.js set 1.3.0`.

## Tahap 2 — yang berubah
- **Baru**: `tiktok.rs` (konektor TikTok), `pb.rs` (pembaca/penulis protobuf), `tt_schema.rs` (DIBUAT OTOMATIS, jangan diedit tangan), `tools/` (generator skema + pembuat data uji), `tests/mock-tiktok.js`, `tests/fixtures/tt.json`.
- **Diubah**: `conn.rs` (`start_tt` memakai `tiktok::spawn`, kode pekerja Node dibuang), `server.rs` (field pekerja dibuang), `main.rs` (daftar modul), `tests.rs`, `Cargo.toml` (+`flate2`), `Cargo.lock`, `scripts/build-tauri.js` (tidak lagi membundel `tt-worker.js`), `shell/src-tauri/tauri.conf.json` (`externalBin` hanya `csl-server`), workflow (langkah unduh `node.exe` dibuang; tes TikTok ditambah), komentar `shell/src-tauri/src/main.rs`.
- **Hasil**: tidak ada lagi `node.exe` di installer dan di Task Manager.
- Alur TikTok = alur pustaka `tiktok-live-connector` 2.5.0 yang dibaca langsung dari kodenya: room ID (HTML `SIGI_STATE` → `api-live` → Euler Stream) → info room (offline = status 4) → URL WebSocket yang DITANDATANGANI server Euler Stream (`/webcast/rooms/{id}/connect`, balasan protobuf) → WebSocket (`im_enter_room`, heartbeat 10 dtk, ack, gzip). Env `SIGN_API_KEY` / `SIGN_API_URL` dihormati seperti pustakanya.
- Skema protobuf diambil otomatis dari `tiktok-live-proto` v3 (`node shell/server/tools/gen-tt-schema.js`); hanya field yang dipakai. Lisensi `tiktok-live-proto` AGPL-3.0: hanya nomor+nama field yang dipakai, bukan kodenya.
- Dekode protobuf dan bingkai keluar (heartbeat/enter/ack) dibandingkan dengan pustaka JS asli: identik (`cargo test`, 18 kasus dekode + 5 kasus enkode). `tests/mock-tiktok.js` menjalankan seluruh alur terhadap server TikTok/Euler palsu (pesan dienkode pustaka asli).

## TEMUAN: nama field di connectors.js vs pustaka 2.5.0 (dipertahankan apa adanya, belum diubah)
Kode lama `connectors.js` mencari nama field gaya pustaka lama; pustaka 2.5.0 (skema v3) memakai nama lain, jadi beberapa fitur kemungkinan tidak bekerja seperti niatnya. Port Rust **sengaja mempertahankan perilaku yang sama** (aturan "tanpa mengubah"). Ini dari membaca kode, BELUM dibuktikan dengan live sungguhan:
1. **Jumlah like per event** dibaca dari `likeCount`, padahal v3 memakai `count` → tiap event dihitung 1 (statistik like dan "total like per orang" bisa kurang hitung kalau satu event membawa count > 1). Total like seluruh live tetap benar (dari `total`).
2. **Hadiah beruntun (streak)** dicek lewat `giftType`, padahal v3 memakai `type` → pengecualian "tunggu event akhir" tidak pernah aktif, hadiah combo bisa terhitung berkali-kali.
3. **Langganan TikTok (`sub`)**: pustaka 2.5.0 memancarkan `subNotify`, aplikasi mendengarkan `subscribe` → event sub TikTok tidak pernah muncul.
4. **Moderator**: `isModerator`/`isModeratorOfAnchor` tidak ada di skema v3; badge mod hanya muncul untuk `userAttr.isAdmin`.
Perbaikannya kecil (ganti nama field di `tiktok.rs`, fungsi `handle`). Lakukan hanya kalau Rama setuju dan setelah dibandingkan dengan live sungguhan.

## Risiko tambahan Tahap 2
- Belum diuji ke TikTok/Euler sungguhan (sandbox tanpa internet). Kalau gagal tersambung, kirim `shell-log.txt` dan `log.txt` (baris `[tiktok]`).
- Server tanda tangan Euler Stream (pihak ketiga) memberi batas tanpa API key (balasan 429 → status "Too many connections started..."). Sama seperti sebelumnya.
- Pesan galat jaringan TikTok kata-katanya bisa beda dari pustaka JS (logika coba-lagi sama: 15 → 30 → 60 dtk).

## Catatan CI (perbaikan setelah build Tahap 2 pertama)
- Build pertama gagal di langkah "Tes dan build server Rust": `cargo ... --locked` menolak karena workflow menaikkan versi di `shell/server/Cargo.toml` sedangkan entri `csl-server` di `Cargo.lock` masih versi lama. Perbaikan: `--locked` dibuang dari workflow (versi pustaka lain tetap dikunci `Cargo.lock`), dan kegagalan `cargo` sekarang menghentikan langkah dengan pesan jelas. JANGAN tambahkan `--locked` lagi kecuali `scripts/version.js` ikut menulis `Cargo.lock`.
- Build kedua: kode Rust ter-compile di Windows dan `cargo test` lulus; yang gagal skrip tes tiruan karena koneksi SSE putus (`ECONNRESET`) saat server dimatikan di akhir tes. Perbaikan: `tests/mock-connectors.js` dan `tests/mock-tiktok.js` menangani error itu.

## Tahap 3 — prototipe awal (BELUM tahap 3 penuh)
**Sudah dikerjakan**
1. **Perbaikan kedipan Chat Dock** (berlaku untuk WebView2 sekarang DAN pola yang dibawa ke tahap 3). Penyebab: `#boot` ("Memuat…") berlatar BURAM penuh (`--winbg`) dan menutupi jendela transparan sampai pengaturan dari server tiba; baru setelah itu kelas `locked` memasang latar transparan + opacity pilihan pengguna, sehingga terlihat "kedipan opacity". Perbaikan di `shell/server/src/http.rs`: untuk `/?view=dock&locked=1` (bukan preview) server menyuntik kelas `boot0` di `<body>` dan gaya `body.boot0 #boot{display:none}` + latar transparan; `app.js` mengganti seluruh `className` saat pengaturan tiba sehingga `boot0` hilang sendiri; `bootFail()` tetap bisa menampilkan galat (style inline menang). Tes: `shell/server/tests/check-locked.js` (masuk CI).
2. **Prototipe render Blitz** (`shell/proto/`, tidak ikut build aplikasi): `snapshot.js` menjalankan `app.js` ASLI di jsdom dengan chat contoh dan menyimpan DOM statis; `blitz-shot` (Rust, Blitz 0.3.0-beta.6 + anyrender_vello_cpu, butuh Rust >= 1.96) merendernya ke PNG tanpa GPU.
**Temuan**
- Chat Dock dan Dashboard ASLI tampil benar di Blitz (tata letak, warna, lencana, Super Chat/Kicks, kartu hadiah/raid, transparansi). Render pertama (parse+layout+paint) ±40-60 ms; RSS puncak proses uji ±29-31 MB (HANYA jalur dokumen, TANPA jendela/GPU; bukan angka akhir aplikasi).
- Selisih yang terlihat: ikon SVG bergaris tampil sebagai bentuk padat (stroke dari CSS belum diterapkan), gambar PNG (ikon platform) belum dimuat di prototipe, ikon "+" tidak tampil. Belum dibandingkan piksel-ke-piksel dengan Chromium (tidak ada di sandbox).
- Blitz TIDAK punya JavaScript: 1.294 baris `app.js` harus dipindah ke Rust.
**Keputusan arsitektur yang menunggu persetujuan Rama (kesimpulan dari prototipe)**
- Tauri memakai event loop `tao`; Blitz memakai `winit`. Dua event loop dalam satu proses tidak praktis, jadi jendela Blitz kemungkinan berarti **mengganti seluruh cangkang Tauri** (`shell/src-tauri/src/main.rs`, ±2.570 baris: jendela, tray, hotkey, updater, pin/klik-tembus, grip resize) dengan cangkang berbasis `winit` + `tray-icon` + `global-hotkey`; Browser Dock tetap WebView2 lewat `wry` (bisa dipakai di jendela winit). Ini pekerjaan besar, dibagi bertahap: (3a) Chat Dock saja, (3b) Dashboard + jendela kecil, (3c) cangkang penuh, Tauri dibuang.
- Pemakaian memori nyata hanya bisa diukur dengan jendela sungguhan di Windows (prototipe jendela belum ada).
- Opsi UI: (a) pindahkan `app.js` ke Rust yang memanipulasi DOM Blitz memakai `body.html`/`style.css` apa adanya (kemiripan tertinggi), atau (b) tulis ulang tampilan dengan Dioxus (lebih bersih, tapi markup/CSS harus disesuaikan).

## Tahap 3a — langkah 1 (SELESAI): pesan chat Dock di Rust (`shell/dock-core`)
- Crate baru `shell/dock-core` (belum dipakai aplikasi; fondasi Chat Dock Blitz). `defaults.rs` = `DEF.dock`/`cur('dock')` app.js (termasuk migrasi lama). `chat.rs` = `FLAGS`, `badgesOf`, `fillText` (emote + Super Sticker), `buildStd`, `styleMsg`, `mbdPut`, `scColor`, `hhmm` dan penyaring `add()`. Struktur p5/rv/cozy hanya untuk OVERLAY OBS (tahap 4), bukan dock.
- Bukti kesamaan: `TZ=Asia/Jakarta node shell/dock-core/tests/dock-parity.js <index.html> <dock-render>` menjalankan `app.js` ASLI di jsdom (npm i jsdom) dan membandingkan DOM pesan dengan keluaran Rust (dikanonkan) untuk 3 variasi pengaturan: 71 pesan IDENTIK (emoji, stiker, SC/Bits/Kicks, member, mod, VIP, sorot, avatar, karakter khusus). Atribut `referrerpolicy` diabaikan karena jsdom tidak memantulkannya. `cargo test` dock-core masuk CI.
- Selisih yang diketahui: huruf avatar memakai karakter pertama (JS memakai unit UTF-16 pertama; berbeda hanya untuk huruf di luar BMP).
**Sisa 3a (berurutan, tiap langkah diuji terhadap app.js):**
 2. Kartu aktivitas: `actText`, `actEl`, `addAct` (join/gift/follow/raid/dst.), `ntNotify`/`ntJoin`, `likeFx`, `heartBurst`.
 3. `applyStyle` + `applyUi` + `chatColors` (pengaturan -> kelas body/variabel CSS), templat gaya dan CSS buatan pengguna.
 4. Bilah penonton/status/waktu (`showViewers`, `showSt`, `showSince`), filter platform, tombol "Chat terbaru", scroll, `trim`, `order`, batch per frame.
 5. Jendela: pengikatan ke Blitz (`blitz-dom` mutasi DOM atau `set_inner_html`), muat gambar (ikon platform, emote, avatar), SVG bergaris, transparansi, klik-tembus, selalu-di-atas, mulai tanpa kedipan. Hanya bisa diuji di Windows sungguhan.

## Pembersihan jalur Electron/JS lama (SELESAI)
- **Dihapus** (tidak dipakai lagi oleh build Tauri sejak Tahap 2): `src/server.js`, `connectors.js`, `platforms.js`, `stats.js`, `updater.js`, `sidecar.js`, `conn-worker.js`, `extsync.js`, `main.js` (Electron); tes lama yang menguji file-file itu: `test/hotkey-test.js`, `net-test.js`, `protect-test.js`, `sidecar-test.js`, `smoke.js`, `updater-test.js`, `yt-test.js`; skrip Electron: `scripts/patch-exe.js`, `scripts/rename.js`.
- **Konsekuensi**: `npm start` / `npm run dist` (Electron) tidak ada lagi. Build resmi = GitHub Actions (Tauri). `scripts/build.js` kini hanya menyiapkan bahan UI (index/ctl/galert/splash + gambar); tidak ada bundel `server.js`/`conn-worker.js`/`main.js` lagi. `package.json`: dependensi Electron/konektor JS dibuang; tinggal devDependencies untuk tes: `jsdom`, `ws`, `tiktok-live-proto` (data uji protobuf). `package-lock.json` dibuat ulang.
- **Jaring pengaman**: server JS lama sudah hilang, jadi perilakunya diawetkan sebagai `shell/server/tests/e2e-golden.json` (transkrip 73 langkah HTTP + 46 event SSE + 33 hook, direkam dari server JS lama). `node shell/server/tests/e2e.js check <csl-server>` harus selalu "identik dengan golden" (masuk CI). Rekam ulang golden (`e2e.js rust <bin> > e2e-golden.json`) HANYA setelah perubahan perilaku yang disengaja.
- Yang hilang: `smoke.js` (tes besar server+UI di jsdom) tidak digantikan 1:1; cakupannya dibagi ke `cargo test`, `e2e check`, tes konektor/TikTok/updater, dan `dock-parity`.
- Sisa JS (±240 KB): UI `src/ui/app.js` (tahap 3), ekstensi Chrome (tahap 4), serta tes/alat bantu/skrip build.
- `AGENTS.md` dan `README.md` masih menjelaskan arsitektur lama (Electron); perbarui setelah Tahap 3.

## Yang SENGAJA tidak berubah
(riwayat: pada Tahap 1-2 file JS lama masih ada; sudah dihapus pada tahap pembersihan di bawah) Hapus setelah Rama yakin Tahap 1 berjalan baik (lihat daftar di bawah). UI (`src/ui/*`), overlay, ekstensi Chrome tidak disentuh.

## Cara memeriksa setelah build
1. Build di GitHub Actions harus hijau (termasuk `cargo test` dan tes konektor/updater).
2. Buka aplikasi: Dashboard muncul, status Koneksi bekerja, chat contoh (`Test`) tampil di dock dan overlay OBS, Laporan penonton terbuka.
3. Cek **Task Manager**: `csl-server.exe` ada; `node.exe` hanya ada kalau TikTok diisi.
4. Cek installer: ukuran lebih kecil karena tanpa `node.exe` (±80 MB lebih ringan); `node.exe` tidak ada di Task Manager.
5. Uji live sungguhan per platform (belum bisa diuji di lingkungan pengembangan karena tanpa internet): YouTube (teks, emoji, Super Chat, member, jumlah penonton), Twitch (chat, sub, raid, bits), Kick (chat, kicks, follow), TikTok (chat, hadiah, like), kirim chat lewat ekstensi, tombol "Tambahkan overlay ke OBS", Cek pembaruan.
6. Kalau ada yang gagal: kirim `shell-log.txt` dan `log.txt` (folder data) di chat baru.

## Pengujian yang sudah dilakukan (di Linux, bukan di Windows)
- `cargo test`: `platforms` dan `stats` dibandingkan dengan keluaran kode JS lama pada skenario yang sama (`tests/fixtures`, dibuat ulang dengan `node shell/server/tests/gen-fixtures.js`). Identik, termasuk isi `analytics.json`.
- `tests/e2e.js`: 73 langkah HTTP + 46 event SSE + 33 hook ke cangkang dijalankan di server JS lama dan server Rust, hasilnya identik (kecuali ID dock berbasis waktu).
- `tests/mock-connectors.js`: konektor YouTube/Twitch/Kick terhadap server palsu lokal (bentuk data meniru layanan asli).
- `tests/mock-updater.js`: cek/unduh/verifikasi SHA-256/penolakan checksum salah.
- - Server Rust diuji bersama bundel `shell/app` asli.

## Risiko yang belum terbukti
- **Belum dikompilasi untuk Windows** (sandbox tanpa target Windows). Kode memakai API lintas platform; satu-satunya kode khusus Windows adalah `creation_flags(0x08000000)` untuk menyembunyikan konsol `node.exe`. Kalau build Actions merah, kirim lognya.
- Konektor YouTube sekarang ditulis sendiri (pengganti pustaka `youtube-chat` 2.2.0) berdasarkan format InnerTube. Kalau YouTube mengubah format, perbaiki `shell/server/src/yt.rs` (`fetch_live_page`, `parse_action`).
- Server tetap mendengarkan semua antarmuka (IPv4 + IPv6) seperti Node sebelumnya, bukan hanya localhost.
- Pesan galat jaringan YouTube berbeda kata-katanya dari pustaka JS (logikanya sama).

## File yang boleh dihapus (nanti, BUKAN wajib sekarang)
Tidak ada yang wajib dihapus di Tahap 1. Setelah Tahap 1 terbukti jalan dan Rama tidak lagi memakai jalur Electron/tes lama:
- `src/sidecar.js`, `src/conn-worker.js`, `src/extsync.js`, `src/updater.js`, `src/stats.js`, `src/platforms.js`, `src/server.js`, `src/main.js`, `test/sidecar-test.js`, `test/updater-test.js` (dan tes lain yang hanya menguji berkas-berkas itu, mis. bagian dari `test/smoke.js`).
- `src/connectors.js` sudah tidak dipakai build Tauri sejak Tahap 2 (hanya jalur Electron lama).

## Peta cepat kode Rust
- Rute HTTP = `http.rs` (urutan sama dengan `server.js`). Pesan masuk → `Srv::push` (server.rs) → riwayat + SSE (digabung per 25 ms) + `stats.add`.
- Satu tugas tokio per platform (`conn.rs`), dihentikan dengan `abort()` + penghitung generasi `gen[i]`.
- Hook ke cangkang: `bridge.fire(nama,args)` (tanpa jawaban) / `bridge.ask(...)` (tunggu 20 dtk, nilai bawaan).
- Titik uji (env, hanya tes): `CSL_TEST_YT`, `CSL_TEST_KICK_API`, `CSL_TEST_KICK_WS`, `CSL_TEST_TW_WS`, `CSL_GH_API`, `CSL_TEST_TT_WEB`, `CSL_TEST_TT_WEBCAST`, `CSL_TEST_TT_WS`, `CSL_TEST_EULER`.
- TikTok: `tiktok.rs` (`attempt` = satu sambungan, `handle` = port handler `c.on(...)` connectors.js, `take_likes`/`find_likes` = port logika total like), `pb.rs` (protobuf), `tt_schema.rs` (otomatis).
