# Rilis Windows ChatStream Labs

## Persiapan pemilik

Lindungi branch `main` dan tag `v*` di GitHub Rulesets. Batasi perubahan pada pengelola tepercaya, blokir force push dan penghapusan. Wajibkan pemeriksaan build. Jika ada peninjau kedua, wajibkan persetujuannya dan batalkan persetujuan lama setelah perubahan baru. Batasi akses tulis dan penerbitan rilis, aktifkan 2FA dan periksa perubahan workflow, dependensi, serta skrip build. Pengaturan ini diterapkan di GitHub oleh admin repo.

Gunakan PowerShell 7 dan Node 22 atau lebih baru pada komputer tepercaya. Jalankan skrip penandatangan yang sudah diperiksa. Simpan salinan tepercaya terpisah dari perubahan kontribusi. Buat kunci satu kali di luar repo. Gunakan frasa sandi unik minimal 16 karakter, simpan di pengelola sandi, dan cadangkan berkas terenkripsi secara offline.

```powershell
$keyFile = Join-Path $env:USERPROFILE 'ChatStreamLabs-release.pem'
Read-Host 'Frasa sandi baru' -MaskInput | node scripts/sign-release.js init $keyFile
Read-Host 'Ulangi frasa sandi' -MaskInput | node scripts/sign-release.js public $keyFile
```

Kedua perintah harus menghasilkan teks publik Base64 yang sama. Simpan hanya teks publik tersebut di GitHub Settings → Secrets and variables → Actions → Variables, nama `CSL_UPDATE_PUBLIC_KEY`. Simpan kunci privat dan frasa sandi hanya pada perangkat tepercaya. Kunci publik ditanam ke server Rust saat build. Pertahankan pasangan kunci yang sama untuk rilis selanjutnya.

## Buat dan uji kandidat

1. Push ke main dan pull request menjalankan build dan tes. Untuk mengambil installer pilih Actions → Build Tauri → Run workflow → main. Build manual memerlukan kunci publik. Unduh artefak selama tujuh hari dan ekstrak file EXE.
2. Periksa commit, hasil tes, nama dan versi installer. Bandingkan SHA-256 dengan hasil build yang dipercaya. Uji installer di lingkungan terisolasi sebelum menyetujui. Tanda tangan hanya mengesahkan berkas yang dipilih pemilik. Tinjau kode dan hasil build terlebih dahulu.
3. Pada komputer penandatangan, sesuaikan nama dan lokasi file contoh berikut. Isi kunci publik dari salinan tepercaya yang dipakai saat build.

```powershell
$keyFile = Join-Path $env:USERPROFILE 'ChatStreamLabs-release.pem'
$env:CSL_UPDATE_PUBLIC_KEY = Read-Host 'Kunci publik Base64'
$installer = 'C:\Rilis\ChatStream-Labs_1.2.45_x64-setup.exe'
Get-FileHash -Algorithm SHA256 -LiteralPath $installer
Read-Host 'Frasa sandi' -MaskInput | node scripts/sign-release.js sign $keyFile $installer
```

4. Buat GitHub Release secara manual dengan tag sesuai versi, misalnya `v1.2.45`, pada commit yang diuji. Unggah EXE asli dengan nama persis sama. Tempel keluaran lengkap perintah sign ke badan rilis sebagai teks biasa. Awali baris `SHA-256:` dan `CSL-Ed25519:` dari kolom pertama. Simpan draf hingga pemilik menyetujui. Updater hanya mengambil rilis biasa yang lebih baru.
5. Uji pembaruan dari versi lama yang sudah menyimpan kunci publik tersebut. Saat pengguna menyetujui, aplikasi memeriksa ulang versi, hash, tanda tangan dan isi berkas lalu menjalankan installer Windows secara langsung.

## Batas perlindungan

Build yang sudah terpasang sebelum perubahan ini masih menggunakan pemeriksaan lama. Untuk migrasi pertama, distribusikan installer melalui kanal tepercaya dan cocokkan SHA-256 melalui kanal independen. Verifikasi Ed25519 berlaku mulai pembaruan berikutnya dari aplikasi yang telah menyimpan kunci publik. Windows Authenticode memerlukan sertifikat tersendiri. Jika kunci hilang atau bocor, hentikan publikasi dan distribusikan build pengganti melalui kanal tepercaya.

