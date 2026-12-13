# Login YouTube ChatStream Labs tanpa CMD

## Batas penggunaan

Uji dengan akun cadangan di Google Auth Platform, Audience, Testing. Siapkan YouTube Data API v3, klien OAuth Desktop dan akun di Test users. Gunakan klien yang berhasil saat pengujian lokal dan secret aktif yang belum pernah dibagikan. Verifikasi Google dan audit keamanan layanan masih diperlukan sebelum distribusi umum.

## Uji pribadi di Windows tanpa CMD

Untuk pemilik aplikasi saja, gunakan build dengan CSL_GOOGLE_CLIENT_ID terisi dan CSL_YOUTUBE_OAUTH_HOST kosong. Tidak ada secret yang perlu dimasukkan ke GitHub.

1. Tutup CSL termasuk dari tray. Buka Control Panel → Credential Manager → Windows Credentials → Add a generic credential.
2. Isi Internet or network address dengan ChatStreamLabs.YouTube. Isi User name dengan Client ID lengkap dari Google Auth Platform → Clients → ChatStream Labs Desktop. Isi Password dengan Client Secret aktif milik klien yang sama. Jangan masukkan sandi akun Google.
3. Simpan, buka CSL dari ikon biasa, sambungkan live milikmu dan klik Login dengan Google. Jika tombol masih mati, periksa nama entri, kecocokan Client ID dengan build, dan secret. Tutup aplikasi sepenuhnya setelah mengubah entri.
4. Untuk berhenti menggunakan konfigurasi ini, cabut izin di CSL, keluar dari tray dan hapus entri di Credential Manager.

Hanya gunakan pada akun Windows tepercaya. Aplikasi lain yang berjalan sebagai pengguna Windows yang sama dapat mengakses kredensial generik. Peluncur uji lama tetap didukung dan didahulukan jika dipakai. Build dengan host Cloudflare mengabaikan kedua sumber lokal. Sesi Google disimpan dengan DPAPI Windows hingga izin dicabut atau Google meminta login ulang. Jangan bagikan secret kepada pengguna umum.

## Persiapan satu kali oleh pemilik aplikasi untuk build publik

1. Masuk ke [Cloudflare](https://dash.cloudflare.com/), aktifkan autentikasi dua langkah dan buka Workers & Pages. Buat Worker bernama csl-youtube-login. Gunakan contoh Hello World bila diminta. Buka Edit code, ganti seluruh contoh dengan isi services/youtube-login/worker.mjs dan pilih Deploy. Jangan menempelkan secret ke editor.
2. Di Worker tersebut buka Settings, Variables and Secrets. Tambahkan CSL_GOOGLE_CLIENT_ID sebagai Text dengan nilai yang sama persis seperti di GitHub. Tambahkan CSL_GOOGLE_DESKTOP_SECRET sebagai Secret dengan nilai Client Secret aktif untuk klien Desktop yang sama. Simpan dan deploy. Jangan kirimkan kedua nilai dalam screenshot. Jangan masukkan secret ke GitHub, file rilis, atau URL.
3. Matikan Workers Logs dan tracing di Observability jika aktif. Jangan mencatat body, header, respons token, kode OAuth atau data akun. Untuk uji awal, akses https://NAMA-WORKER.SUBDOMAIN.workers.dev/health tanpa parameter. Jika siap, terlihat version 2 dan Client ID publik. Ini hanya memeriksa konfigurasi dasar.
4. Di GitHub, Settings → Secrets and variables → Actions → Variables, pertahankan CSL_GOOGLE_CLIENT_ID. Tambahkan CSL_YOUTUBE_OAUTH_HOST dengan nama host Worker milikmu saja. Contoh csl-youtube-login.contoh.workers.dev tanpa https:// dan tanpa garis miring. Jangan gunakan Worker milik orang lain. Host ini akan menerima token pengguna.
5. Setelah patch di-commit dan di-push, jalankan Build Tauri secara manual dari main. Pemeriksaan /health harus lulus. Unduh artifact installer ChatStream-Labs, lalu instal. Build dengan host terkonfigurasi tidak membuat alat uji CMD. Tanpa host, alur developer lama tetap tersedia. Perubahan host membutuhkan build baru. Jangan lepas kepemilikan hostname yang masih digunakan versi terpasang.
6. Keluar sepenuhnya dari versi lama. Buka aplikasi lewat shortcut biasa. Aktifkan YouTube di Koneksi, klik Login dengan Google sebelum live lalu periksa izin dan akun. Tutup tab jika masih terbuka. Saat belum terhubung ke siaran, username mengikuti kanal akun. Jika Google tidak mengembalikan handle, CSL mengisi ID kanal. Pilihan kanal baca yang sedang aktif tetap dipertahankan.

## Pengujian akun dan siaran

- Periksa nama, handle dan foto kanal. Bila foto tidak tersedia, CSL memakai ikon YouTube. Tutup CSL dari tray dan buka lagi. Status Akun tertaut hanya menandakan ada sesi tersimpan.
- Sambungkan siaran sendiri. Setelah muncul Siap mengirim, uji kirim satu pesan lalu buat dan tutup polling di kanal uji. Setelah sekitar satu jam, pastikan kirim masih bisa tanpa membuka login. Saat akun Google berstatus Testing, Google dapat membatasi refresh token menjadi tujuh hari.
- Baca kanal lain, pastikan hanya bisa membaca. Klik Pakai kanal saya lalu Sambungkan untuk kembali. Putuskan menghentikan koneksi live tanpa menghapus sesi akun.
- Klik Cabut izin, buka kembali CSL dan pastikan akun sudah hilang. Jika pencabutan di Google gagal, hapus akses lewat https://myaccount.google.com/connections juga. Username untuk baca manual tetap mengikuti konfigurasi kanal.
- Sesi tersimpan di youtube-session-v2.dpapi dalam direktori data CSL. Jangan unggah folder data ke GitHub atau lampiran laporan masalah. DPAPI terikat pada akun Windows dan tidak mencegah akses program berbahaya yang berjalan sebagai pengguna yang sama.

## Sebelum penggunaan umum

- Untuk deployment melalui Wrangler dari services/youtube-login gunakan wrangler.jsonc. Tinjau namespace_id agar unik di akun. Konfigurasi ini memasang binding LOGIN_LIMITER dengan ambang 15 permintaan per menit per IP per lokasi Cloudflare. Editor dashboard yang hanya menyalin worker.mjs tidak memasang binding ini. Pasang pembatasan permintaan sebelum publikasi. Periksa juga batas paket dan biaya.
- Worker versi 2 menerima kode sekali pakai, verifier PKCE, alamat pengembalian lokal, Client ID serta metadata jaringan. /session meneruskan token akses dan refresh ke CSL. /refresh memproses refresh token untuk memperbarui izin. /token tetap melayani build lama tanpa refresh. Kode Worker tidak menyimpan token atau menulisnya ke log. Operator Cloudflare dan Worker harus dipercaya karena dapat memproses kredensial tersebut. Lindungi akses deploy dengan autentikasi dua langkah dan batasi hak admin.
- Penukaran hanya untuk satu klien, satu izin dan alamat callback lokal khusus YouTube. Pembatasan ini tidak membuktikan keaslian setiap instalasi desktop. Pantau penyalahgunaan dengan metrik agregat. Jika ada insiden, hentikan layanan, putar secret, evaluasi pencabutan akses dan beri tahu pengguna yang terdampak.
- Perbarui kebijakan privasi, persetujuan OAuth, daftar penyedia pemrosesan, penjelasan tujuan akses, retensi dan cara mencabut akses. Selesaikan verifikasi Google yang berlaku sebelum publikasi. Jangan menganggap lulus tes simulasi sebagai persetujuan Google.
- Permintaan kirim chat dan polling ditujukan langsung ke YouTube. Worker tidak menangani proses baca chat. Evaluasi kepatuhan konektor baca secara terpisah.

## Referensi

- [Google OAuth untuk desktop](https://developers.google.com/identity/protocols/oauth2/native-app)
- [Verifikasi izin sensitif](https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification)
- [Cloudflare Secrets](https://developers.cloudflare.com/workers/configuration/secrets/)
- [Pembatasan permintaan](https://developers.cloudflare.com/workers/runtime-apis/bindings/rate-limit/)
