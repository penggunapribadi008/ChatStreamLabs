# Uji renderer Slint

Dari akar repo, jalankan `node scripts/build-tauri.js` untuk menyiapkan UI pembanding. Dari folder ini jalankan dua perintah pada terminal terpisah:

```powershell
slint-viewer --backend winit-software --load-data replay.json chat.slint
node baseline.cjs
```

Buka alamat loopback yang dicetak oleh baseline. Atur area isi kedua jendela ke 450 × 520, lalu bandingkan bentuk emoji gabungan, badge, emote lokal, teks yang membungkus saat resize, dan gerakan hati. Kedua tampilan membaca empat pesan dari replay.json dengan interval 1,2 detik. Animasi hati masih contoh visual. Layout, badge dan emote belum memiliki paritas piksel dengan Chat Dock. Emote lokal menguji penggambaran, bukan unduhan dari platform.

Prototipe berdiri sendiri dan ditujukan untuk Slint Viewer 1.19.1. Ia tidak terhubung ke akun atau konektor live. Ukuran proses viewer mencakup interpreter dan data uji. Angka aplikasi produksi memerlukan pengujian build terintegrasi dengan server, jendela pendukung, dan beban chat yang sama.
## Perbandingan fitur

Perbandingan memakai source ChatStream Labs dan label pengaturan di executable Sicht 0.2.0 milik Kurohiko. Label menunjukkan rancangan fitur pada versi itu. Operasi live Sicht dan angka RAM dengan beban identik belum diverifikasi.

| Fitur | ChatStream Labs | Bukti di Sicht 0.2.0 |
|---|---|---|
| Chat YouTube dan TikTok | Ada, koneksi username. Dua platform sudah tampil pada uji pengguna. | Ada perintah sambung ulang YouTube dan TikTok. |
| Popout, selalu di atas, hotkey, sembunyikan dari tangkapan OBS | Ada | Ada label pengaturan untuk keempatnya. |
| Font, opasitas, animasi masuk, durasi pesan | Ada | Ada label pengaturan. |
| Status penonton, like TikTok, gift, aktivitas | Ada | Ada label gift, join, follow, dan share. Kesetaraan seluruh penghitung belum diperiksa. |
| Twitch, Kick, Browser Dock URL kustom, laporan penonton per sesi | Ada | Belum terkonfirmasi dalam inspeksi ini. |
| Bacakan chat (TTS), pilih suara, kecepatan dan jeda per pengguna | Belum ditemukan dalam source | Ada label, termasuk pemberitahuan bahwa teks dikirim ke layanan suara daring. |
| Bunyi untuk pesan pertama setelah periode sepi | Belum ditemukan | Ada pilihan durasi sepi dan suara. |
| Akses chat HP melalui Wi-Fi dengan QR dan PIN | Belum tersedia dalam build loopback | Ada menu QR, PIN baru, dan daftar perangkat. |
| Peringatan bitrate turun, frame terbuang, OBS reconnect | Belum ditemukan. Integrasi OBS saat ini mencakup penambahan Browser Source. | Ada pengaturan peringatan di chat atau overlay. |
| Ticker, danmaku, serta panel platform atas-bawah atau kiri-kanan sebagai mode siap pakai | Belum ditemukan sebagai mode bawaan | Ada label pemilih susunan. |
| Pilihan bahasa Indonesia/Inggris | UI aplikasi berbahasa Indonesia | Ada pengaturan bahasa dan pasangan label Indonesia/Inggris. |

Slint, replay, dan sampel lokal pada folder ini adalah eksperimen. Penambahan fitur dari tabel merupakan keputusan terpisah.
