## Dock Blitz dari Dashboard dan kirim chat di Windows

Terapkan sesudah patch gambar, efek like, dan kontrol jendela. Tidak ada file yang perlu dihapus.
Installer menyertakan dock-preview.exe sebagai sidecar kedua. Dari Dashboard pilih Dock Blitz > Buka pratinjau. Server lokal meluncurkan satu proses pratinjau pada port aktif, mendeteksi proses yang sudah berjalan dan menutupnya saat aplikasi keluar. Dock Blitz masih opsional.
Aktifkan Kirim Chat dan sambungkan ekstensi Chrome. Kolom ketik dan tombol Kirim tampil ketika server tersambung dan klik-tembus mati. F8 mengganti tujuan. Semua memilih platform aktif yang tersambung. Filter tunggal memilih satu platform. Kirim dengan Enter atau tombol Kirim, maksimal 190 karakter. Jika seluruh tujuan gagal, teks tetap ada. Jika sebagian berhasil, baca hasil per platform sebelum mengirim ulang.
Tes lokal Windows mencakup server, pratinjau, dan alur Dashboard dengan DOM uji, jendela Win32 asli serta ekstensi WebSocket tiruan. Pengiriman live dan instalasi dari build GitHub masih perlu dicoba. Push ke main memicu workflow Build Tauri (installer ChatStream Labs).

## Pembaruan pratinjau Dock Blitz di Windows

Terapkan setelah patch pratinjau Blitz pertama. Ekstrak ke akar repositori dan timpa file yang cocok. Tidak ada file yang perlu dihapus.

- Pratinjau memuat gambar chat dari CDN platform di latar belakang dan memakai cache selama jendela terbuka. Kartu gift mencoba sumber gambar alternatif, lalu menampilkan 🎁 jika semua gagal.
- Like yang masuk saat terhubung dapat menampilkan hati mengambang sesuai pengaturan. Sinkronisasi awal atau koneksi ulang tidak memutar ulang efek dari jumlah like lama.
- Tekan F6 agar jendela selalu di atas, F7 untuk mengganti opasitas, F8 untuk memilih platform, dan F9 untuk mengaktifkan atau menonaktifkan latar transparan. Ctrl+Alt+F10 mengaktifkan dan mematikan klik-tembus dari aplikasi mana pun. Jika pintasan global sedang dipakai aplikasi lain, klik-tembus dinonaktifkan. Roda mouse menggulir riwayat, Home menuju pesan terlama yang tersimpan, End kembali ke pesan terbaru.
- Verifikasi Windows lokal mencakup 13 tes dock-core dan 7 tes pratinjau, perubahan piksel setelah server mengirim pesan contoh, sambung ulang sesudah server dimulai ulang, dan status jendela untuk pin, opasitas, transparansi serta klik-tembus. Tes gambar memakai data uji. Pemuatan dari CDN pada siaran langsung dan build release GitHub Actions masih perlu diuji.
- Sesudah push, jalankan workflow “Uji Chat Dock Blitz” di GitHub Actions dan unduh artefak dock-preview-windows-x64. Jalankan dock-preview.exe saat ChatStream Labs terbuka. Perubahan ini berlaku pada pratinjau terpisah.

## Tahap 3a langkah 5 — jendela Blitz percobaan, pembaca SSE

Pasang sesudah patch tampilan dan antrean Dock. Binary dock-preview adalah program pendamping Windows dengan Blitz, renderer CPU dan jendela minifb. Program menggunakan GET /events dari 127.0.0.1, mengambil init/history dan menerima pesan, konfigurasi, pengaturan, draft, viewers, likes, since dan perintah clear. Saat stream terputus, jendela mencoba lagi setelah dua detik. Init berikutnya mengganti riwayat. Pratinjau tidak meneruskan alert gift untuk kedua kali ke server ketika Dock utama juga terbuka.

Untuk GitHub Desktop: ekstrak patch di akar repo, commit dan push. Buka Actions > Uji Chat Dock Blitz > Run workflow. Unduh dan ekstrak artifact dock-preview-windows-x64, buka ChatStream Labs kemudian jalankan dock-preview.exe. Port bawaan 3000. Jika aplikasi memakai port lain, jalankan dari PowerShell dalam folder artifact, misalnya .\dock-preview.exe 3001. Roda mouse menelusuri riwayat; Esc atau tombol tutup mengakhiri program.

Untuk membangun lokal dengan Rust stabil, Python 3 dan toolchain Windows: dari shell/proto/blitz-shot jalankan cargo test --locked --bin dock-preview --test snapshot lalu cargo run --release --locked --bin dock-preview -- 3000. Target yang diuji lokal adalah x86_64-pc-windows-gnullvm. Percobaan toolchain GNU standar di mesin ini mengalami crash saat startup. Workflow manual menggunakan runner Windows/MSVC; build GitHub perlu diperiksa setelah push.

Ini tampilan baca-saja. Ikon platform dibundel. Belum mencakup gambar jarak jauh (avatar/emote/gift), efek hati bergerak, kontrol kirim, klik-tembus atau transparansi jendela. Dokumen dihitung ulang ketika tampilan berubah. Belum diukur pada beban live. Dock bawaan aplikasi masih memakai WebView2.

Verifikasi lokal: empat tes pratinjau lulus (stream HTTP chunked, riwayat/konfigurasi, timer, dan perbedaan piksel teks chat pada PNG), gambar render dengan chat, gift dan ikon diperiksa. Jendela uji berinstrumentasi menerima pesan contoh dari csl-server lokal dan tersambung kembali setelah server dimulai ulang. Tes pembanding dock-core yang sudah ada lulus (121 baris, 31 keadaan notifikasi, 58 efek like, 57 skenario gift dan 32 keadaan tampilan). Uji tayangan dengan akun platform sungguhan masih perlu dilakukan. Tidak ada file yang perlu dihapus.
 
---

## Tahap 3a — tampilan, header dan antrean Chat Dock

Paket gabungan ini diterapkan sesudah patch alert gift. dock_style menghitung kelas dan variabel CSS Dock serta tombol Chat terbaru. Warna Spatial UI mengikuti kondisi terkunci, preview, pengaturan font, latar dan kontras. Dock selalu memakai preset polos seperti app.js. CSS templat khusus overlay tetap menjadi pekerjaan tahap overlay.

header memproses platform aktif, pilihan filter, status koneksi, penonton, total like dan waktu live. message_list menyediakan urutan atas/bawah, trim, antrean per frame, pause ketika dipindahkan, resume setelah 30 detik, dan jendela penekanan animasi. Pemanggil renderer menjadwalkan frame, timer, dan perubahan DOM. Penyimpanan filter dan interaksi OS terpasang pada saat integrasi jendela.

Uji Windows lokal: 13 tes unit lulus termasuk 3 untuk antrean/urutan. Perbandingan terhadap app.js melalui jsdom lulus untuk 32 keadaan tampilan di jendela biasa, terkunci, dan preview. Regresi lulus untuk 121 baris chat/aktivitas, 31 keadaan notifikasi, 58 efek like, dan 57 skenario gift. Ulangi dengan node scripts/build.js dari akar repo, lalu cargo test dan cargo build --example dock-view-replay dari shell/dock-core, disusul node tests/dock-view-parity.js ../../build/index.html ./target/debug/examples/dock-view-replay.exe dengan jsdom tersedia.

Aplikasi produksi tetap memakai WebView2. Berikutnya: hubungkan model dengan event server dan renderer Blitz di jendela percobaan Windows, kemudian uji interaksi, transparansi, gambar dan scroll pada jendela nyata. Tidak ada file yang perlu dihapus.

---

## Tahap 3a langkah 2 — alert gift dan siklus kartu aktivitas

dock_activity di shell/dock-core/src/activity.rs menghasilkan keputusan POST /galert atau /log, kartu opsional, daftar sumber gambar untuk dicoba, serta waktu mulai fade dan penghapusan. Renderer nantinya menerapkan keluaran tersebut. Waktu now_ms adalah waktu Unix agar usia hadiah bisa dibandingkan dengan timestamp server. Urutan retry dan payload mengikuti app.js termasuk perbedaan replay TikTok dan YouTube. Pada percobaan gambar terakhir yang gagal, renderer perlu mengganti gambar dengan ikon hadiah.

Verifikasi Windows lokal: 57 skenario aktivitas dibandingkan dengan app.js lewat jsdom, 10 tes unit lulus. Tes regresi mencakup 121 baris chat/aktivitas, 31 keadaan notifikasi, dan 58 keadaan efek hati. Belum diuji melalui renderer Blitz atau POST nyata dari renderer ini. WebView2 masih digunakan di aplikasi terpasang.

Dari akar repo jalankan node scripts/build.js. Dari shell/dock-core jalankan cargo build --example gift-replay dan node tests/gift-parity.js ../../build/index.html ./target/debug/examples/gift-replay.exe dengan jsdom tersedia.

Tahap berikutnya: 3a langkah 3, penerapan pengaturan tampilan Dock (applyStyle, applyUi, warna dan CSS). Salin patch setelah patch efek like. Tidak ada file yang perlu dihapus.

---

## Pembaruan efek hati dan penghitung like TikTok

Pengguna mengonfirmasi sambung otomatis berhasil pada build v1.2.4.

Tahap 3a langkah 2 kini mencakup LikeEffect di shell/dock-core/src/hearts.rs. State ini menerima selisih total like, membatasi antrean dan jumlah hati, menghasilkan gaya animasi, serta memperbarui penghitung dan timer. Dock produksi masih menggunakan WebView2. Integrasi renderer dan pengujian visual Blitz menyusul.

Uji Windows lokal: 8 tes unit lulus. Pembanding app.js cocok pada 55 keadaan Dock dan 3 keadaan preview, termasuk batas antrean, penghitung, tampilan SVG dan gaya tiap hati. Regresi: 31 keadaan notifikasi dan 121 baris chat/aktivitas cocok.

Untuk mengulang tes efek hati, jalankan node scripts/build.js dari akar repo. Dari shell/dock-core, bangun contoh dengan cargo build --example heart-replay lalu jalankan node tests/heart-parity.js ../../build/index.html ./target/debug/examples/heart-replay.exe (jsdom tersedia).

Berikutnya: alert gift, fade kartu, fallback gambar gift. Tidak ada file yang perlu dihapus untuk pembaruan ini.

---

## Perbaikan CI Windows untuk tes e2e

Skenario golden sekarang menjalankan server dengan --manual-ready untuk mengendalikan koneksi tanpa timer Dashboard 12 detik. Startup aplikasi biasa tetap memakai timer. Pembanding menampilkan <absent> untuk data yang hilang atau berlebih. Fixture e2e-golden.json tetap menjadi acuan asli.

# Pembaruan terbaru — notifikasi live TikTok, Tahap 3a langkah 2

dock-core kini menyimpan kartu join dan like secara terpisah dari riwayat. Notifications::receive menerima pesan dan snapshot pengaturan dock, sedangkan advance memajukan waktu untuk antrean dan animasi keluar. Jendela produksi masih memakai WebView2.

Pengujian Windows: 6 tes unit lulus, 31 keadaan notifikasi cocok dengan app.js, dan 121 baris pada tes riwayat tetap cocok. Untuk mengulang tes notifikasi, bangun UI dengan node scripts/build.js dari akar repo, kemudian jalankan dari shell/dock-core dengan jsdom tersedia:

    cargo build --example notification-replay
    node tests/notification-parity.js ../../build/index.html ./target/debug/examples/notification-replay.exe

Berikutnya: efek hati dan penghitung like, alert gift, fade kartu chat, dan fallback gambar gift. Belum dilakukan uji pada live TikTok atau jendela Blitz. Paket lengkap dapat ditimpa ke repo. Tidak ada file yang perlu dihapus.

---

# Pembaruan Tahap 3a langkah 2 — kartu aktivitas di riwayat Dock

Salin isi folder ini ke akar repo. Tidak ada file yang perlu dihapus.

dock-render sekarang merender chat dan kartu aktivitas dalam urutan masukan. Kartu mengikuti aturan per platform, ambang gift, teks lokal, ikon dan warna Dock. Join dan like TikTok dikecualikan dari daftar chat. Ini bagian dari persiapan renderer Rust. Aplikasi terpasang masih memakai app.js di WebView2.

Verifikasi lokal di Windows: cargo build, 4 tes unit dock-core, lalu pembandingan DOM terhadap app.js lewat jsdom. Tiga variasi pengaturan menghasilkan 45, 37, dan 39 baris yang cocok (121 total, termasuk chat biasa). Uji mencakup gambar gift sebagai elemen DOM, bukan keberhasilan pemuatan gambar atau tampilan piksel.

Untuk mengulang dari akar repo (PowerShell, dengan Rust, Node dan jsdom terpasang):
~~~powershell
cargo test --manifest-path shell/dock-core/Cargo.toml
cargo build --manifest-path shell/dock-core/Cargo.toml
node scripts/build.js
$env:TZ='Asia/Jakarta'
node shell/dock-core/tests/dock-parity.js build/index.html shell/dock-core/target/debug/dock-render.exe
~~~

Sisa langkah 2: notifikasi join/like live beserta antrean dan timer, efek hati dan penghitung like, pengiriman alert gift, fade dan percobaan format gambar saat gagal dimuat. Integrasi jendela Blitz tetap di langkah berikutnya.

---

# HANDOFF — Migrasi ChatStream Labs ke Rust

> Dokumen tunggal untuk melanjutkan di chat baru tanpa menjelaskan ulang. Keadaan: **Tahap 1, Tahap 2, pembersihan JS lama, dan 3a langkah 1 SELESAI** (dasar kode v1.2.0; workflow menaikkan versi sendiri saat rilis, mis. 1.2.1).
> Riwayat fitur sebelum migrasi (v1.1.x) ada di `KONTEKS-PROYEK.md` milik Rama di repo GitHub (TIDAK ikut zip ini): minta Rama mengunggahnya juga kalau perlu.

## 0. Memulai chat baru
Unggah: `ChatStreamLabs-lengkap.zip` (seluruh proyek keadaan terakhir) + `HANDOFF.md` ini (+ `KONTEKS-PROYEK.md` dari repo kalau mau riwayat fitur lama). Pesan pembuka yang disarankan: lihat `PROMPT-CHAT-BARU.txt`.

## 1. Tujuan dan aturan kerja (dari Rama)
- Pindahkan SELURUH aplikasi ke Rust, **tanpa mengurangi atau merusak fitur apa pun** (hanya ganti bahasa). Bagian yang tidak bisa Rust murni (webview) boleh Servo/Blitz. Perilaku lama dipertahankan walau tampak bug (lihat bagian 6); perbaikan hanya setelah Rama setuju.
- Bahasa: Indonesia, santai. Jujur soal apa yang belum terbukti (sandbox tanpa internet dan tanpa Windows).
- Cara kirim update: **hanya file yang berubah/ditambah, dalam 1 folder** (Rama menimpa ke repo), **sebutkan file yang harus dihapus + lokasinya**, **HANDOFF di dalam folder itu**. Zip, lalu `present_files`.
- Rama push per tahap (jangan dikumpulkan); tiap push ke `main` = pra-rilis (diabaikan updater aplikasi).
- Versi harus sama di: `package.json`, `package-lock.json`, `extension/manifest.json`, `shell/src-tauri/tauri.conf.json`, `shell/src-tauri/Cargo.toml`, `shell/server/Cargo.toml` (`node scripts/version.js check|set <v>`).

## 2. Rencana dan status
| Tahap | Isi | Status |
|---|---|---|
| 1 | Server HTTP/SSE/WS, stats, platforms, updater, extsync, konektor YouTube/Twitch/Kick, OBS-websocket → Rust (`shell/server`, program `csl-server`) | SELESAI, terpasang dan chat live berfungsi |
| 2 | Konektor TikTok → Rust (`tiktok.rs`, `pb.rs`); `node.exe` dibuang | SELESAI, terpasang; tidak ada `node.exe` di Task Manager |
| — | Pembersihan JS/Electron lama (18 file dihapus), jaring pengaman golden | SELESAI (paket `CSL-Rust-Pembersihan`; Rama diminta menimpa + menghapus) |
| 3a | Chat Dock di Blitz (langkah 1 dari 5 selesai: pesan chat, `shell/dock-core`) | SEDANG |
| 3b | Dashboard + jendela kecil (ctl/galert/splash/Pengaturan/Laporan) | belum |
| 3c | Cangkang penuh: ganti Tauri (`tao`) dengan `winit` + `tray-icon` + `global-hotkey`; Browser Dock tetap WebView2 via `wry`; Tauri dibuang | belum (perlu persetujuan Rama) |
| 4 | Overlay OBS (`?view=overlay`) + ekstensi Chrome → Rust/WASM (sisa glue JS kecil otomatis `wasm-bindgen`) | belum; kemungkinan dipecah lagi |
Browser Dock (situs orang lain, mis. alert Saweria) tetap WebView2, dikendalikan Rust.

**Sisa 3a (tiap langkah diuji terhadap `app.js` ASLI lewat jsdom seperti `dock-parity.js`):**
2. Kartu aktivitas: `actText`, `actEl`, `addAct` (join/gift/follow/raid/dst.), `ntNotify`/`ntJoin`, `likeFx`, `heartBurst`. (rekomendasi: kerjakan berikutnya)
3. `applyStyle` + `applyUi` + `chatColors` (pengaturan → kelas body/variabel CSS), templat gaya, CSS buatan pengguna.
4. Bilah penonton/status/waktu (`showViewers`, `showSt`, `showSince`), filter platform, "Chat terbaru", scroll, `trim`, `order`, batch per frame.
5. Jendela Blitz sungguhan di Windows: muat gambar (ikon platform, emote, avatar), SVG bergaris, transparansi, klik-tembus, selalu-di-atas, mulai tanpa kedipan. Hanya bisa diuji bersama Rama di Windows.
Catatan: di Dock semua pesan memakai satu struktur (`buildStd`); struktur `p5/rv/cozy` hanya untuk overlay OBS (tahap 4).

## 3. Arsitektur sekarang
```
Tauri cangkang (shell/src-tauri/src/main.rs ±2.570 baris, jendela/tray/hotkey/updater/pin/klik-tembus)
   │  JSON per baris lewat stdin/stdout (protokol: shell/server/src/bridge.rs; hook fire/ask; sama dgn sidecar.js lama)
   ▼
csl-server (Rust, shell/server)  ── HTTP/SSE/WS di http://localhost:PORT (bawaan 3000+)  ──►  UI di WebView2 (src/ui: app.js+style.css+body.html → shell/app/index.html)
   ├─ konektor: YouTube (yt.rs), Twitch/Kick (conn.rs), TikTok (tiktok.rs+pb.rs+tt_schema.rs), ekstensi Chrome + OBS (ext.rs)
   ├─ stats.rs (analytics.json), platforms.rs (parser Twitch/Kick), updater.rs (`csl-server updater check|download`), extsync.rs
   └─ data pengguna: %APPDATA%\ChatStream Labs\ (config.json, settings.json, analytics.json, shell-log.txt, log.txt, kick-cache.json)
```
- Folder `shell/app` (hasil `node scripts/build-tauri.js`) = resource yang dilayani server (env `CSL_APP_DIR`); `CSL_EXT_SRC` = folder `extension/`; `CG_DATA` = folder data.
- Server mendengarkan semua antarmuka (IPv4+IPv6) seperti Node dulu, bukan hanya localhost.
- `src/seeds.json` ditanam ke server lewat `include_str!`.

## 4. Peta repo
- `shell/server/` — `csl-server`. Kode: `main.rs` `bridge.rs` `server.rs` (keadaan, SSE, pengaturan) `http.rs` (semua rute) `conn.rs` `yt.rs` `ext.rs` `stats.rs` `platforms.rs` `targets.rs` `updater.rs` `extsync.rs` `util.rs` `tiktok.rs` `pb.rs` `tt_schema.rs` (OTOMATIS, jangan edit) `tests.rs`. Tes/alat: `tests/` (`e2e.js`+`e2e-golden.json`, `mock-connectors.js`, `mock-tiktok.js`, `mock-updater.js`, `check-locked.js`, `gen-fixtures.js`, `fixtures/`), `tools/` (generator skema TikTok + data uji).
- `shell/dock-core/` — fondasi Chat Dock Rust (3a): `defaults.rs`, `chat.rs`, `main.rs` (`dock-render`), `tests/dock-parity.js`.
- `shell/proto/` — prototipe Blitz (tidak ikut build): `snapshot.js` (jsdom → DOM statis), `blitz-shot/` (Rust, render PNG tanpa GPU), 2 contoh PNG.
- `shell/src-tauri/` — cangkang Tauri. `src/ui/` — UI (`app.js` 1.294 baris, `style.css`, `body.html`, `ctl.html`, `galert.html`). `extension/` — ekstensi Chrome. `scripts/` — `build.js`, `build-tauri.js`, `version.js`. `test/dock-measure-test.js`. `.github/workflows/build-tauri.yml`.

## 5. Tes dan CI
- Lokal (perlu Rust ≥ 1.91; Blitz ≥ 1.96; Node; `npm ci`): `cargo test --manifest-path shell/server/Cargo.toml`, `…/shell/dock-core/Cargo.toml`; lalu dengan biner `csl-server`: `node shell/server/tests/e2e.js check <bin>` (HARUS "identik dengan golden"; rekam ulang golden hanya setelah perubahan perilaku disengaja), `check-locked.js <bin> shell/app`, `mock-connectors.js <bin>`, `mock-tiktok.js <bin>`, `mock-updater.js <bin>`, `TZ=Asia/Jakarta node shell/dock-core/tests/dock-parity.js shell/app/index.html <dock-render>` (butuh jsdom; `JSDOM_PATH`, `WS_PATH` untuk lokasi modul).
- CI (GitHub Actions, Windows, `.github/workflows/build-tauri.yml`): versi disamakan → `node test/dock-measure-test.js` → `cargo test` dock-core + server → build `csl-server` → tes e2e/check-locked/konektor/TikTok/updater → salin ke `shell/src-tauri/binaries/csl-server-x86_64-pc-windows-msvc.exe` → build installer NSIS → pra-rilis. **Jangan pakai `cargo --locked`**: workflow menaikkan versi di `shell/server/Cargo.toml` sehingga `Cargo.lock` dianggap kedaluwarsa (sudah pernah menggagalkan build).
- Bukti kesamaan yang ada: platforms/stats vs JS lama (`tests/fixtures`), HTTP/SSE/hook (golden), protobuf TikTok vs pustaka JS asli (`fixtures/tt.json`, 18 dekode + 5 enkode), pesan chat Dock vs `app.js` (71 pesan, 3 variasi).
- Terbukti di Windows (log build + pemakaian Rama): ter-compile, `cargo test` lulus, tes konektor lulus, aplikasi terpasang, server jalan (4,3 MB RSS), tanpa `node.exe`, chat live YouTube dan TikTok berfungsi.

## 6. Temuan TikTok (perilaku lama DIPERTAHANKAN, belum diubah)
`connectors.js` lama mencari nama field gaya pustaka lama; pustaka 2.5.0 (skema v3) memakai nama lain. Port Rust meniru perilaku yang sama (`tiktok.rs` fungsi `handle`):
1. Like per event dibaca dari `likeCount` (v3: `count`) → tiap event dihitung 1; total like seluruh live tetap benar (`total`).
2. Streak hadiah dicek lewat `giftType` (v3: `type`) → pengecualian "tunggu event akhir" tidak aktif; hadiah combo bisa terhitung berkali-kali.
3. Event langganan: pustaka memancarkan `subNotify`, aplikasi mendengarkan `subscribe` → sub TikTok tidak pernah muncul.
4. `isModerator`/`isModeratorOfAnchor` tidak ada di v3 → badge mod hanya untuk `userAttr.isAdmin`.
Ini dugaan dari membaca kode, belum dibuktikan di live. Perbaikan kecil; lakukan hanya kalau Rama setuju.

## 7. Hasil prototipe Blitz (keputusan arsitektur menunggu Rama)
- Chat Dock dan Dashboard ASLI tampil benar di Blitz 0.3.0-beta.6 (+`anyrender_vello_cpu`, perlu Rust ≥ 1.96): tata letak, warna, lencana, Super Chat/Kicks, kartu hadiah/raid, transparansi. Render pertama ±40–60 ms; RSS puncak ±29–31 MB (HANYA jalur dokumen, tanpa jendela/GPU, bukan angka akhir).
- Selisih: ikon SVG bergaris tampil padat (stroke dari CSS belum diterapkan), gambar PNG belum dimuat, ikon "+" tidak tampil; belum dibandingkan piksel-ke-piksel dengan Chromium.
- Blitz TIDAK punya JavaScript → `app.js` harus dipindah ke Rust. Opsi: (a) Rust memanipulasi DOM Blitz memakai `body.html`/`style.css` apa adanya (kemiripan tertinggi), atau (b) tulis ulang dengan Dioxus.
- Tauri memakai `tao`, Blitz memakai `winit` → jendela Blitz praktisnya berarti mengganti seluruh cangkang Tauri (3c). Browser Dock lewat `wry` di jendela winit.
- Memori sekarang (Task Manager, Dashboard terbuka, dock tertutup): ±146 MB total, ±135 MB di antaranya WebView2. Perkiraan setelah Blitz 40–100 MB (BELUM terukur; tanpa Browser Dock). Ukur ulang dengan dock terbuka.

## 8. Perbaikan kedipan Chat Dock (sudah ada di kode; Rama belum mengonfirmasi hasilnya)
Penyebab: `#boot` ("Memuat…") berlatar buram penuh menutupi jendela transparan sampai pengaturan tiba. Perbaikan di `http.rs`: untuk `/?view=dock&locked=1` (bukan preview) server menyuntik kelas `boot0` + gaya yang menyembunyikan `#boot` dan membuat latar transparan; `app.js` mengganti seluruh `className` saat pengaturan tiba sehingga `boot0` hilang sendiri; `bootFail()` tetap tampil (style inline menang). Tes: `check-locked.js`. **Tanyakan ke Rama apakah kedipan sudah hilang.** Pola ini harus dibawa ke jendela Blitz (mulai transparan/tersembunyi sampai siap).

## 9. Risiko dan hal yang belum terbukti
- Tahap 2 (TikTok) belum diuji ke TikTok/Euler sungguhan selain chat live yang Rama lihat berfungsi; Euler Stream (pihak ketiga) membatasi tanpa API key (429).
- Konektor YouTube ditulis sendiri berdasarkan format InnerTube; jika YouTube berubah, perbaiki `yt.rs` (`fetch_live_page`, `parse_action`).
- Belum diuji Rama: overlay OBS, tombol "Tambahkan overlay ke OBS", kirim chat via ekstensi, Laporan penonton, Cek pembaruan.
- Pesan galat jaringan berbeda kata-katanya dari pustaka JS lama (logika coba-lagi sama).
- `README.md` dan `AGENTS.md` masih menjelaskan arsitektur lama (AGENTS punya catatan di atas); perbarui setelah Tahap 3.
- `smoke.js` (tes besar server+UI) dihapus tanpa pengganti 1:1; cakupannya dibagi ke tes di atas.
- Lisensi: `tiktok-live-proto` AGPL-3.0; hanya nomor+nama field yang diambil (tabel otomatis `tt_schema.rs`), bukan kodenya.

## 10. Catatan lingkungan sandbox (untuk Claude di chat baru)
- Tidak ada internet kecuali registry (npm, crates.io, apt, GitHub raw); tidak ada target Windows, GPU, atau Chromium. Satu perintah maksimal 300 dtk dan proses latar DIBUNUH saat perintah selesai → bangun dalam potongan `timeout 285 cargo build` berulang (cache kompilasi tetap).
- Rust: `apt-get install rustc-1.91 cargo-1.91` (jalur `/usr/lib/rust-1.91/bin`); Blitz butuh `rustc-1.97 cargo-1.97`. `CARGO_TARGET_DIR` terpisah per crate agar cepat.
- Node modul tes: `npm i jsdom ws` di `/tmp/nm` (env `JSDOM_PATH`, `WS_PATH`); `npm ci --ignore-scripts` di repo.
- Cara membuat paket: bandingkan dengan salinan dasar (`diff -rq`), salin yang berubah ke folder `CSL-Rust-<nama>/` + HANDOFF + daftar hapus, zip ke `/mnt/user-data/outputs/`, `present_files`.

## 11. Riwayat paket yang sudah dikirim ke Rama
`CSL-Rust-Tahap1`, `CSL-Rust-Tahap2`, `…Tahap2-perbaikan-CI`, `…Tahap2-perbaikan-tes`, `CSL-Rust-Tahap3-awal` (kedipan + prototipe Blitz), `CSL-Rust-Tahap3a-langkah1`, `CSL-Rust-Pembersihan` (hapus 18 file). Rama sudah mengonfirmasi Tahap 1–2 terpasang dan jalan.


## Ide ditunda — Aktivitas Live

- Polling bawaan YouTube serta polling dan prediksi Twitch lewat API resmi dengan izin akun yang sesuai.
- Polling lintas platform lewat pesan seperti !vote 1. Hitung suara di ChatStream Labs dan tampilkan hasil di overlay OBS. Dapat dijalankan tanpa pengumuman otomatis jika streamer menyampaikan pilihan saat live.
- Tinjau jalur penerimaan chat per platform sebelum rilis. Jalur kirim TikTok lewat ekstensi perlu ditinjau terpisah. Membuka tab di latar belakang tidak mengubah izin platform.
- Status: konsep disimpan untuk dibahas setelah migrasi. Belum diimplementasikan.

## Prioritas rilis publik — keamanan akun pengguna

- Audit jalur baca, kirim, dan aktivitas live untuk YouTube, Twitch, Kick, serta TikTok sebelum Dock Blitz dijadikan default. Verifikasi dokumentasi platform, izin yang diminta, dan perilaku konektor pada build yang akan dibagikan.
- Migrasikan pembacaan YouTube dari endpoint web internal ke API publik resmi. Untuk kirim, gunakan API resmi dengan persetujuan akun dan izin minimum yang sesuai. Simpan token dengan penyimpanan kredensial OS dan sediakan Putuskan akun.
- Siapkan versi publik dengan jalur otomatis yang belum terverifikasi dinonaktifkan, termasuk kirim TikTok lewat ekstensi. Tinjau penerimaan chat TikTok melalui Euler Stream secara terpisah. Saat izin belum tersedia, sediakan akses ke halaman resmi untuk interaksi manual.
- Kirim hanya atas tindakan pengguna. Hormati batas platform, tampilkan hasil per tujuan, dan cegah percobaan otomatis setelah hasil kirim yang belum diketahui.
- Polling tetap ditunda. Perubahan ini merupakan catatan prioritas, belum mengubah fitur atau installer.

## Audit konektor untuk rilis publik — 10 Desember 2026

Lihat [audit baca dan kirim chat](docs/AUDIT-KONEKTOR-CHAT.md) untuk keputusan per platform, bukti kode, sumber resmi dan tiga paket implementasi. Dock Blitz masih pratinjau. Polling tetap ditunda. Patch audit hanya dokumentasi. Tidak ada file yang perlu dihapus.

## 11 Desember 2026 — Kontrol dan animasi pratinjau Blitz

Untuk live, Chat Dock biasa tetap menjadi pilihan utama. Pratinjau Windows kini memiliki bilah terpisah untuk perlindungan tangkapan layar, pin klik-tembus, ubah ukuran, filter platform dan tutup. Klik nama platform untuk beralih atau gunakan F8. Bilah dapat digunakan saat dipin. Perlindungan tangkapan Windows dicoba saat pratinjau dibuka dan dapat diubah lewat tombol mata untuk sesi itu. OBS ? berarti status perlindungan belum terkonfirmasi.

Pesan live memiliki animasi masuk. Riwayat saat sambung ulang langsung tampil. Hati digambar di atas buffer chat yang digunakan kembali. Target interval animasi 33 ms. Jumlah like dan durasi sesi memakai ikon hati dan jam. Uji Windows lokal lulus untuk 13 tes dock-core, 8 tes pratinjau dan 1 tes snapshot. Kelancaran pada live ramai, hasil tangkapan OBS serta installer release belum diverifikasi. Patch berisi lima berkas sumber/dokumentasi yang berubah. Ekstrak ke akar repo. Tidak ada berkas yang perlu dihapus.

## 11 Desember 2026 — Paket keamanan untuk build publik

Terapkan sesudah patch kontrol dan animasi Blitz. Pada build ini keempat platform memakai chat manual melalui Dashboard → Koneksi → Simpan kanal → Buka chat. Pembaca lama dan pengirim ekstensi dinonaktifkan di server. Akibatnya chat, aktivitas, jumlah like, penonton dan durasi dari konektor live belum tersedia untuk kedua Dock dan overlay sampai migrasi API resmi. Pesan contoh tetap tersedia. Polling ditunda.

Server melayani loopback untuk aplikasi dan OBS pada PC yang sama, memeriksa Host dan token sesi untuk permintaan POST. Token pada halaman kontrol berfungsi sebagai perlindungan permintaan dari halaman web lain. Program lokal yang bisa membaca halaman kontrol masih dapat memperoleh token. Overlay tidak menerima token kontrol. Sandi OBS disaring dari snapshot dan pembaruan pengaturan SSE. Sandi yang sudah disimpan tetap digunakan di sisi server. Build publik tidak menyertakan ekstensi aktif. Manifest salinan pengirim lama di folder data aplikasi diganti saat upgrade. Pengguna ekstensi lama perlu menonaktifkannya di Chrome dan memuat ulang tab live.

Workflow menguji pembaca lama dengan fitur kompilasi legacy-fixtures, lalu membangun ulang tanpa fitur itu dan menguji server publik sebelum menyalin sidecar untuk installer. Uji lokal Windows lulus pada data baru dan data upgrade, dengan server nyata dan Dashboard jsdom. Pemeriksaan mencakup empat URL resmi, hook buka halaman, sakelar kirim, penolakan jalur ekstensi dan penyaringan sandi OBS. Lima tes unit server, transkrip golden (73 langkah), tes konektor tiruan empat platform, ukuran Dock dan tampilan terkunci juga lulus. Installer NSIS, proses membuka browser melalui Tauri dan penggunaan dengan OBS aktual belum diuji pada paket ini. Berikutnya integrasi resmi YouTube dan Twitch. Tidak ada file repositori yang perlu dihapus.

## 11 Desember 2026 — Paket gabungan konektor resmi dan uji Windows

Chat Dock tetap default. Paket kumulatif memuat audit, pembaruan pratinjau Blitz, pengamanan server publik serta integrasi chat YouTube dan Twitch untuk kanal milik pengguna. Pengguna memilih baca atau baca dan kirim. Setiap kiriman memerlukan persetujuan dialog Windows. Akses sesi kedaluwarsa memerlukan login ulang. TikTok dan Kick menggunakan halaman platform. Polling penonton ditunda. Konfigurasi ID aplikasi dan redirect URI ada di awal README.

Enam tes server lulus di Windows, termasuk pertukaran kode OAuth tiruan, penolakan state salah atau terpakai ulang, token sesi DPAPI, chat masuk, konfirmasi sebelum kirim, hasil per platform, dan putus akun. Dashboard dengan server publik lulus uji instalasi data baru serta migrasi data lama. Uji otomatis installer ditambahkan ke workflow Windows untuk memeriksa resource dan menjalankan server terpasang sebelum publikasi.

Validasi eksternal masih diperlukan untuk pendaftaran OAuth dan baca/kirim dengan kanal uji sungguhan, installer NSIS dan upgrade aplikasi lama melalui installer, serta kelancaran Blitz dan hasil tangkapan dengan OBS saat live ramai. Sampai tersedia jalur berizin untuk TikTok dan infrastruktur webhook serta OAuth Kick, kedua platform tetap manual. Tidak ada file repositori yang perlu dihapus.

## Pemulihan koneksi username

Koneksi dan Dashboard kembali memakai Sambungkan untuk menjalankan pembaca kanal YouTube, TikTok, Twitch dan Kick. Putuskan menghentikan pembaca. Chat Dock dan Blitz menerima aliran pesan yang sama. Pengiriman memakai halaman platform. Pemeriksaan sesi kontrol lokal dan penyaringan sandi OBS tetap aktif.

## Chat Dock tunggal

Dashboard dan installer hanya memakai Chat Dock biasa. Kode eksperimen Blitz tersimpan di shell/proto/blitz-shot dan tidak dibangun dalam workflow rilis. Pengukuran CPU dan RAM saat live dengan OBS masih diperlukan.

## Pengurangan RAM Chat Dock
Server Rust mengirim HTML khusus tampilan live untuk Dock, overlay dan pratinjaunya. Bagian pengaturan tetap tersedia di Dashboard. Pada build ini DOM awal tampilan live berisi 81 elemen dan 0 iframe, sebelumnya 564 elemen dan 3 iframe. Pemantau dropdown administrasi hanya dipasang pada jendela administrasi. Galeri template memuat iframe pratinjau sesuai kebutuhan browser. Dashboard sudah memiliki penghancuran WebView tiga detik setelah disembunyikan ke tray. Selisih RAM build terpasang masih perlu diukur.

## Pelepasan WebView alert saat Dock disembunyikan
Menyembunyikan Chat Dock saat timer alert aktif sebelumnya membatalkan pelepasan jendela alert yang sudah diparkir di luar layar. Sekarang Dock langsung memarkir alert dan mempertahankan timer yang sudah ada. Alert baru tetap menggantikan timer lama. WebView dilepas setelah masa tampil, jeda animasi, dan 45 detik idle. Parser Rust dan tes ukuran Dock lulus. Pengujian siklus sembunyi/buka dengan gift sungguhan dan pengukuran RAM memerlukan build Windows terbaru.

## Prototipe internal Slint
Replay empat pesan tersedia di shell/proto/slint-chat. Chat Dock reguler dan Slint membaca data uji yang sama. Verifikasi mencakup render Windows Slint 1.19.1, emoji gabungan, badge, emote lokal dan pembungkusan teks. Gambar pembanding dan hasil inspeksi fitur tersedia bersama paket. Ini tahap uji renderer, belum konektor live atau pengganti UI aplikasi.

## Redesign Dashboard berdasarkan preview V2.3.1
Dashboard, Koneksi, Monitor, Overlay, Hotkey, dan Laporan memakai desain preview. Aksi dashboard meneruskan perintah ke konektor username. Mode publik membuka halaman resmi platform untuk kirim manual. Chat Dock tetap memakai renderer web reguler dan halaman live ringan. Build aset, tes ukuran Dock, tes halaman terkunci dan tes mode publik lulus. Enam halaman diperiksa pada server Rust lokal dengan profil sementara. Uji live dua kanal dan pengukuran RAM aplikasi desktop belum dilakukan untuk patch ini.

## Mode game dan resize Windows
Aktifkan Mode game di pengaturan Chat Dock lalu pin Dock agar mouse, roda dan toolbar eksternal tembus ke game. Lepas pin dari Dashboard atau hotkey untuk memakai kontrol kembali. Bawaan mati supaya pengguna lama tetap dapat berinteraksi dengan Dock yang di-pin. Resize Dock melewati permintaan geometri duplikat dan Dashboard menggunakan latar native gelap. Tes simpan/pulihkan opsi, tes ukuran dan halaman Dock lulus. Verifikasi visual resize dan fokus game masih perlu build Windows. Cargo check lokal terhenti pada build script dependensi Tauri dengan STATUS_ACCESS_VIOLATION.

## Uji kelayakan pengirim tanpa tab, Chrome 157
shell/proto/chat-offscreen adalah ekstensi eksperimen baca-saja terpisah dari installer. Jalankan node shell/proto/chat-offscreen/test.cjs untuk simulasi dua kolom lokal, tambahkan --public untuk memeriksa ID video dan kanal contoh di profil sementara tanpa login. Uji publik hanya memeriksa ketersediaan kolom. Status live dan izin akun belum diketahui. Pengukuran menjumlahkan working set proses Chrome uji, termasuk memori bersama yang dapat terhitung ganda. Tab pengendali uji ikut dihitung.
Simulasi lokal berhasil menemukan kedua kolom. Profil publik mencapai batas 10 detik untuk kedua frame. Total MiB awal/YouTube/TikTok/idle berturut-turut 563,4/618,8/598,4/601,4 untuk simulasi dan 566,1/626,4/699,6/496,5 untuk publik. Kedua dokumen offscreen sudah ditutup saat dicek setelah 17 detik. Satu sampel tiap tahap, belum ada angka biaya RAM pengiriman. Pengiriman dari Dock tetap manual.

## Kirim dari Chat Dock dengan OAuth sesi Windows
Terapkan di atas redesign dan Mode Game. Prototipe Offscreen tidak diperlukan. Build aset dan server Rust sebelum mengemas aplikasi. Workflow build-tauri.yml sudah menggunakan dua repository variables untuk Client ID. Untuk uji lokal gunakan variabel lingkungan bernama sama saat build atau saat menjalankan aplikasi.
- YouTube menggunakan CSL_GOOGLE_CLIENT_ID dari klien OAuth Desktop Google dengan YouTube Data API v3 aktif. Daftarkan akun uji pada layar persetujuan bila aplikasi masih berstatus pengujian. Callback loopback memakai http://127.0.0.1:3000/official/callback/youtube dengan port server aktual. Jika diperlukan oleh konfigurasi Google, CSL_GOOGLE_DESKTOP_SECRET hanya dibaca saat runtime.
- Twitch menggunakan CSL_TWITCH_CLIENT_ID dari aplikasi Public dengan PKCE. Daftarkan http://localhost:3000/official/callback/twitch dan sesuaikan port bila server memakai port lain.
- Di Koneksi sambungkan username kanal sendiri terlebih dahulu. Setelah status terhubung pilih Izinkan kirim dan setujui di browser. Tutup tab setelah izin diterima. YouTube harus cocok dengan ID live milik akun, Twitch harus cocok dengan login kanal. Untuk mengetik saat Mode game aktif lepas pin. Filter Semua hanya mengirim ke kanal berizin yang terhubung. Periksa tujuan dan pesan di dialog sebelum memilih Kirim. Cabut izin di Koneksi sebelum memutus sesi untuk meminta pencabutan token ke platform.
- Sesi disimpan di memori menggunakan Windows DPAPI. Saat aplikasi ditutup, kanal diganti, koneksi diputus atau token kedaluwarsa, ulangi pemberian izin. Pembacaan tetap melalui username. Tanpa Client ID pengiriman langsung dinonaktifkan. TikTok dan Kick menggunakan halaman resmi.
- Tes Rust dengan server simulasi, tes mode publik, ukuran Dock dan halaman terkunci lulus. Login serta pesan sungguhan dan dampak RAM perlu diuji pada build terkonfigurasi.

## Pengamanan sesi pengirim OAuth
Paket gabungan menggantikan CSL-Kirim-OAuth-Rust.zip di atas patch Mode Game dan Resize. Twitch memeriksa token sebelum mengaktifkan sesi dan setiap 55 menit saat aktif, termasuk saat chat sepi. Client ID, user ID, izin yang diminta dan sisa masa berlaku diperiksa. Kegagalan validasi menutup sesi lokal. Login ulang diperlukan setelah kegagalan. Dashboard menjelaskan jangkauan youtube.force-ssl sebelum login. Izin ini mencakup pengelolaan konten kanal. Pengujian memakai server simulasi dengan interval dipercepat, termasuk HTTP 401, perubahan identitas, hilangnya izin dan token kedaluwarsa. Enam tes Rust, build server, tes mode publik, ukuran dan halaman terkunci lulus. Belum diuji dengan akun sungguhan. Gunakan akun uji sebelum rilis publik.

## Pengamanan rilis dan pembaruan Windows
Ikuti docs/RILIS-AMAN.md untuk menggantikan instruksi publikasi lama. Push dan PR hanya menjalankan build dan tes. Run workflow di main menghasilkan artefak setelah CSL_UPDATE_PUBLIC_KEY dikonfigurasi. Pemilik memeriksa installer dan menandatangani versi, nama file dan SHA-256 secara lokal dengan Ed25519. Publikasi manual. Aplikasi memeriksa tanda tangan, mengikat unduhan ke persetujuan pengguna dan memeriksa ulang berkas terkunci sebelum membuka installer secara langsung. Build publik mengabaikan variabel URL dan kunci pengujian. Tes updater lokal, CLI kunci sementara, server publik, regresi Dock dan pemeriksaan hash Windows terpisah lulus. Build Tauri penuh pada mesin GNU lokal terhenti di build script tauri 2.13.0 dengan STATUS_ACCESS_VIOLATION. Belum dijalankan di GitHub Actions. Kunci produksi dan ruleset GitHub perlu disiapkan pemilik.
