## Mode chat pada build publik

Untuk live sehari-hari, gunakan **Chat Dock**. **Dock Blitz** tersedia sebagai pratinjau terpisah. Pilihan dock di Dashboard tidak mengubah izin akun.

Di **Dashboard → Koneksi**, YouTube dan Twitch menyediakan **Baca chat akun saya**, **Baca dan kirim**, serta **Putuskan akun**. Login berlangsung di browser sistem. YouTube memerlukan siaran aktif dengan chat pada kanal akun yang dipilih. Twitch membaca kanal akun tersebut melalui EventSub. Untuk mengirim, periksa nama akun, kanal tujuan, dan isi pesan pada dialog konfirmasi Windows. Setelah sesi berakhir, sambungkan lagi. Integrasi ini mencakup pesan chat. Jumlah penonton, like, hadiah dan seluruh statistik live lintas platform belum tersedia melalui jalur ini.

Semua platform memiliki pilihan **Simpan kanal → Buka chat**. Gunakan ini untuk TikTok dan Kick, atau jika build menampilkan pesan bahwa login belum dikonfigurasi. Fitur polling penonton ditunda.

### Konfigurasi bagi pengelola build

- **YouTube.** Di Google Cloud, aktifkan YouTube Data API v3, siapkan layar persetujuan dan klien OAuth jenis Desktop. Gunakan akun uji selama status Testing. Tinjau persyaratan verifikasi scope sebelum distribusi publik. Tetapkan ID di GitHub Actions Variables sebagai `CSL_GOOGLE_CLIENT_ID`. Callback lokal memakai `http://127.0.0.1:3000/official/callback/youtube` dengan port aktual aplikasi. Jika klien desktop memerlukan parameter secret saat pertukaran kode, proses aplikasi membaca `CSL_GOOGLE_DESKTOP_SECRET` dari lingkungan lokal. [OAuth aplikasi desktop Google](https://developers.google.com/identity/protocols/oauth2/native-app)
- **Twitch.** Daftarkan aplikasi jenis Public dan redirect URI persis `http://localhost:3000/official/callback/twitch`. Jika aplikasi memakai port lain, URI port itu harus terdaftar juga. Tetapkan `CSL_TWITCH_CLIENT_ID` di GitHub Actions Variables. [OAuth desktop Twitch](https://dev.twitch.tv/docs/authentication/getting-tokens-oauth/)
- Kedua ID juga dapat diberikan melalui variabel lingkungan saat menjalankan aplikasi. Token akses sesi dilindungi dengan Windows DPAPI di memori. Putuskan akun untuk menghentikan sesi dan meminta platform mencabut token. Jika pencabutan gagal, gunakan halaman pengelolaan aplikasi terhubung di platform.

Jika sebelumnya memasang ekstensi pengirim, nonaktifkan di Chrome dan muat ulang tab live yang masih terbuka. Petunjuk konektor dan ekstensi di bawah menggambarkan versi sebelumnya.

<div align="center">

<img src="docs/banner.png" alt="ChatStream Labs: semua chat live, satu tempat" width="100%">

<br>

![Versi](https://img.shields.io/badge/versi-1.1.18-ff4d4d?style=for-the-badge)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-1f2a30?style=for-the-badge&logo=windows&logoColor=white)
![Platform](https://img.shields.io/badge/YouTube%2C%20TikTok%2C%20Twitch%2C%20Kick-1f2a30?style=for-the-badge)

**Chat YouTube, TikTok, Twitch, dan Kick dalam satu jendela.**
Tampil di atas game, dan bisa dipasang di OBS.

[Chat di atas game](#chat-melayang-di-atas-game) |
[Overlay OBS](#overlay-obs-dengan-gayamu-sendiri) |
[Browser Dock](#browser-dock-widget-donasi-di-atas-game) |
[Mulai](#mulai-dalam-3-langkah)

</div>

---

## Chat melayang di atas game

Chat dari keempat platform masuk berurutan di **satu jendela**. Kunci jendelanya, dan klik akan tembus ke game. Kamu tetap bisa main seolah chat tidak ada.

<div align="center">
<img src="docs/chat-di-atas-game.svg" alt="Jendela chat di atas game" width="92%">
</div>

<br>

| | |
|---|---|
| **Mode kunci** | Transparan, tanpa bingkai, klik tembus ke game |
| **Sembunyi dari OBS** | Penonton tidak melihat jendela pribadimu |
| **Hotkey global** | Kunci, sembunyikan, dan bersihkan chat dari dalam game |
| **Total penonton** | Penonton yang menonton saat ini, per platform dan gabungan |
| **Label MOD dan BOT** | Moderator, bot, dan penonton biasa mudah dibedakan |

---

## Overlay OBS dengan gayamu sendiri

Pilih salah satu gaya bawaan, atau tulis CSS sendiri. Pratinjau berubah langsung saat kamu mengatur.

<div align="center">
<img src="docs/gaya-overlay.png" alt="Gaya overlay: Kartu, Persona 5, Neon, Retro" width="100%">
</div>

<br>

- **Satu klik ke OBS.** Overlay ditambahkan otomatis, tanpa salin-tempel alamat.
- **Pengaturan lengkap:** ukuran huruf, jarak, kiri atau kanan, arah muncul, animasi masuk, dan latar chat.
- **Gaya buatan sendiri:** tambah, ubah, dan hapus gaya CSS dengan pratinjau langsung.

---

## Momen penting tampil menonjol

<table>
<tr>
<td width="50%" valign="top">

**YouTube**
Super Chat dan Super Sticker tampil besar dengan nominal dan warnanya. Member baru ikut disorot.

**TikTok**
Hadiah, penonton bergabung, suka, ikuti, bagikan, dan langganan. Tiap jenis bisa diberi warna dan latar sendiri.

</td>
<td width="50%" valign="top">

**Alert hadiah**
Hadiah TikTok muncul sebagai alert. Ukuran, arah, dan lamanya bisa diatur.

**Twitch dan Kick** *(eksperimental)*
Bits, subscribe, gift sub, raid, follow, dan hadiah poin tampil di chat.

</td>
</tr>
</table>

---

## Browser Dock: widget donasi di atas game

Tempel URL widget alert atau media share, misalnya **Saweria**. Widgetnya tampil di jendela sendiri di atas game, tanpa membuka browser.

- Bisa lebih dari satu dock, masing-masing dengan pengaturan sendiri
- Opacity isi dan latar diatur terpisah
- Saklar bisu, hotkey, dan menu di tray
- Ikut mode kunci: transparan, tembus klik, tidak mencuri fokus
- Posisi dan ukuran tersimpan

---

## Dashboard

Dari sini kamu membuka dan menutup jendela, memasang widget, mengecek status tiap platform, dan mengatur tampilan chat.

<div align="center">
<img src="docs/dashboard.png" alt="Dashboard ChatStream Labs" width="88%">
</div>

<br>

<table>
<tr>
<td width="50%">
<img src="docs/monitor.png" alt="Pengaturan tampilan Monitor">
<p align="center"><b>Monitor</b><br>chat pribadimu, dengan pratinjau langsung</p>
</td>
<td width="50%">
<img src="docs/overlay.png" alt="Pengaturan Overlay">
<p align="center"><b>Overlay</b><br>chat untuk penonton di OBS</p>
</td>
</tr>
</table>

> Tangkapan layar memakai nama dan chat contoh.

---

## Laporan penonton

Setiap sesi live tercatat otomatis. Buka **Laporan penonton** untuk melihat grafik penonton, puncak, rata-rata, jumlah chat, hadiah, Super Chat, dan riwayat tiap sesi.

---

## Mulai dalam 3 langkah

1. **Pasang** aplikasinya dari halaman [Releases](../../releases).
2. **Isi username** akun live di Dashboard, tab *Koneksi*, lalu klik **Sambungkan**.
3. **Buka jendela chat**, atau tambahkan overlay ke OBS.

Mau membalas chat dari aplikasi? Fitur **Kirim Chat** bekerja lewat ekstensi Chrome. Fitur ini eksperimental dan mati secara bawaan. Nyalakan di Dashboard, tab Koneksi.

---

## Perlu kamu tahu

- Cara mengambil chat YouTube dan TikTok **tidak resmi**. Keduanya bisa berhenti bekerja sewaktu-waktu dan bisa melanggar ketentuan layanan platform. Risikonya ada di kamu.
- Aplikasi belum bertanda tangan digital, jadi Windows SmartScreen bisa memberi peringatan saat instal. Pilih **Run anyway** kalau kamu percaya sumbernya.
- Twitch dan Kick masih **eksperimental** dan belum diuji dengan live sungguhan.
