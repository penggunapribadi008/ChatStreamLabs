# KONTEKS-PROYEK — ChatStream Labs (Tauri)

> Untuk Claude di chat baru: baca file ini dulu, lalu `HANDOFF.md` (rincian teknis, changelog, jebakan). Rama tidak perlu menjelaskan ulang.
> Perbarui file ini di akhir setiap sesi kerja.

## Siapa dan aturan kerja
- Rama (bukan programmer), bahasa Indonesia santai, singkat, jujur soal mana yang sudah teruji dan belum.
- Tiap update: kirim HANYA file yang berubah (jalur sama seperti di proyek, satu folder supaya tinggal ditimpa), bukan seluruh zip.
- Jangan ubah, baca, atau sentuh apa pun di luar yang diminta.
- Versi harus sama di semua tempat: `node scripts/version.js set x.y.z`.
- Kode Rust tidak bisa dikompilasi di sandbox; JS bisa dites (`node test/*.js`).

## Proyek
Aplikasi Windows untuk streamer: chat YouTube, TikTok, Twitch, Kick jadi satu jendela (dock) + overlay OBS + Browser Dock (donasi) + laporan. Cangkang Tauri (Rust) + server Node (sidecar). Repo GitHub `penggunapribadi008/CLS-Tauri`.

## Versi terakhir: 1.2.0 (2026-12-06)
Yang diminta: di Dashboard, tombol pilihan (dropdown, mis. "Posisi tombol Chat Dock" = Kiri bawah, dan animasi = Geser) kalau dipencet daftar pilihannya tidak tampil.
Yang dikerjakan: semua `<select>` di Dashboard diganti dropdown buatan sendiri (tombol + daftar, `src/ui/app.js` blok "v1.2.0" di akhir file, gaya `.ddbtn`/`.ddlist` di `style.css`). `<select>` aslinya tetap ada (disembunyikan) jadi `value`, `onchange`, `selectedIndex` dan isi pilihan yang dibuat dinamis tetap bekerja; label ikut berubah kalau nilainya diisi lewat kode. Diuji di Chromium headless (buka, pilih, onchange, set nilai lewat kode, isi ulang pilihan, tutup klik luar); BELUM diuji di WebView2/Windows. Dugaan penyebab (belum terbukti): popup `<select>` bawaan WebView2 tidak muncul dengan argumen hemat `--in-process-gpu` di `WV_LEAN`. Cara memastikan tanpa build: buat `%APPDATA%\ChatStream Labs\webview-args.txt` isinya `default`, buka ulang aplikasi; kalau daftar bawaan muncul, penyebabnya argumen itu.

## Versi 1.1.19 (2026-12-06)
Yang diminta: "Aktifkan alert" sudah nyala tapi alert hadiah tidak tampil di samping dock.
Yang dikerjakan: penyebab pastinya BELUM ketemu dari membaca kode (pengaturan, dock, server, jembatan sidecar, halaman alert semuanya tersambung; pratinjau di Dashboard jalan). Dua titik rawan di Rust ditambal: (1) kalau halaman alert tidak pernah melapor "selesai dimuat" (jendela masih tersembunyi), antrean alert menunggu selamanya -> sekarang pengawas 3 dtk memaksa antrean tampil; (2) balapan antrean: alert yang masuk tepat saat halaman selesai dimuat bisa tertinggal. Juga: tiap alasan alert dilewati sekarang dicatat di log.txt (baris berawalan "alert:" (di log.txt dan shell-log.txt, folder %APPDATA%\ChatStream Labs)). Hanya `shell/src-tauri/src/main.rs` + nomor versi. Rust tidak bisa dikompilasi di sandbox; BELUM diuji di Windows.
Hasil log pertama (2026-12-06): dock -> server -> cangkang SEMUA sampai, halaman alert dimuat ("siap"); jadi masalahnya di jendela alert (letak/lapisan/gambar). Ditambah: SetWindowPos topmost saat alert tampil, log letak+ukuran jendela (shell-log.txt) dan log kotak alert dari halaman (log.txt).
Log kedua: jendela alert ada di layar (terlihat=true, 320x600, sisi kiri) dan halaman menggambar kotaknya, tapi Rama tidak melihat apa-apa. Dugaan: animasi masuk (fill both) macet di opacity 0 di webview yang tadinya tersembunyi -> fill dibuang. 
Temuan Rama (snip jendela): jendela alert ada di samping dock tapi KOSONG/transparan (bingkai merah pun tidak kelihatan). Kesimpulan: webview yang dibuat tersembunyi lalu di-show tidak menggambar. Perbaikan: jendela alert tidak lagi hide/show; dibuat terlihat tapi DIPARKIR di (-32000,-32000), dipindah ke samping dock saat alert tampil (GA_ON, ga_park di main.rs). BERHASIL (Rama konfirmasi alert muncul di samping dock). Bingkai merah dan log per-alert dibuang; log alasan-dilewati tetap ada.
Kalau masih tidak tampil: kirim baris "alert:" dari log.txt, dan sebutkan alertnya dari hadiah TikTok asli atau tombol "Kirim Chat ke Dock".

## Versi 1.1.18 (2026-12-04)
Yang diminta: perbaiki UI dan kata-katanya.
Yang dikerjakan (polish UI dan teks): Dashboard: judul kartu lebih jelas, sidebar aktif/redup, semua centang jadi saklar, badge "eksperimental" tanpa kurung, tombol "Tambah Browser Dock" berlabel (dulu bulat "+"), "Putuskan" dan "Hapus" jadi tombol garis merah, tombol nonaktif jelas, lint Hallmark 0 FAIL. Teks: splash dan dialog pembaruan berbahasa Indonesia, README ditulis ulang (versi 1.1.17, tanpa emoji dan badge ungu). Hanya CSS dan teks, tidak ada logika diubah. Belum dites di Windows; `node --check` app.js lulus. Gambar di `docs/` masih tangkapan Dashboard lama.

## Versi 1.1.17 (2026-12-03)
Yang diminta: perbaikan koneksi v1.1.15 juga untuk semua platform, bukan YouTube saja.
Yang dikerjakan: TikTok, Twitch, Kick: jeda coba lagi makin lama (15/30/60 dtk), pengawas sambungan yang diam-diam mati (Twitch dan Kick: ping sendiri lalu sambung ulang), Kick menyimpan ID chatroom (`kick-cache.json`) kalau API menolak, link popout Twitch/Kick terbaca benar, pesan username salah lebih jelas. Nama tampilan tidak bisa dicari untuk TikTok/Twitch/Kick (hanya YouTube). Tes `test/net-test.js` lulus; belum diuji ke platform sungguhan dan Windows.

## Versi 1.1.16 (2026-12-03)
Yang diminta: rilis masih pra-rilis di GitHub tapi aplikasi sudah mendeteksi pembaruan.
Yang dikerjakan: updater sekarang melewati pra-rilis; pembaruan baru muncul setelah rilis dijadikan rilis biasa (hapus centang pra-rilis). Aplikasi lama (<=1.1.15) masih membaca pra-rilis. Tes updater lulus; belum diuji di Windows/GitHub sungguhan.

## Versi 1.1.15 (2026-12-03)
Yang diminta: YouTube kadang tersambung kadang tidak; channel tanpa username (hanya ID `UC...` di URL) dan nama channel tidak terbaca.
Yang dikerjakan: header browser untuk semua permintaan ke YouTube, pencarian ID live sendiri dengan cadangan, isian bisa berupa @handle / link channel / ID channel `UC...` / nama channel (dicari, hanya dipakai kalau persis sama), error sesaat tidak memutus sambungan, pesan status lebih jelas.
Status: lolos tes Node (termasuk `test/yt-test.js`), BELUM diuji ke YouTube sungguhan dan di Windows.

## Riwayat singkat
- 1.1.7: pengaturan Chat Dock di Dashboard, Spatial UI jadi satu-satunya tema, "Pribadi" jadi "Monitor", dll.
- 1.1.8 sampai 1.1.10: bingkai resize, Hadiah eksperimental, mata OBS per jendela, hotkey per Browser Dock.
- 1.1.11: polish UI Dashboard (buang ciri AI), lalu perbaikan tab Laporan dan UI datar.
- 1.1.15: perbaikan koneksi YouTube (lihat atas).
- 1.1.16: updater tidak lagi membaca pra-rilis.
- 1.1.17: perbaikan koneksi untuk TikTok, Twitch, Kick (lihat atas).
- 1.1.18: polish UI Dashboard dan perbaikan teks (lihat atas).
- 1.1.19: alert hadiah tidak tampil di samping dock: jendela alert diparkir di luar layar, bukan hide/show (berhasil).
- 1.2.0: dropdown Dashboard diganti buatan sendiri (lihat atas).

## Yang masih perlu dikonfirmasi Rama
- Apakah YouTube, TikTok, Twitch, dan Kick sekarang stabil tersambung, dan channel YouTube tanpa username (isi ID `UC...`) sudah terbaca?
- Kalau masih gagal: salin tulisan status platform itu di tab Koneksi dan baris terkait dari `log.txt`.
