// Only contact the configured service from a manually started main-branch build.
const host=process.env.CSL_YOUTUBE_OAUTH_HOST?.trim();
if (!host) {
  console.log('Login YouTube tanpa alat developer belum diaktifkan.');
} else {
  if (!/^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.){2}workers\.dev$/.test(host))
    throw Error('CSL_YOUTUBE_OAUTH_HOST harus berupa nama host Worker tanpa https:// atau path.');
  const res=await fetch('https://'+host+'/health',{redirect:'error',signal:AbortSignal.timeout(10000)});
  if (!res.ok) throw Error('Layanan OAuth belum siap. Periksa konfigurasi Worker.');
  const data=await res.json();
  if (data.version!==2 || !data.client_id || data.client_id!==process.env.CSL_GOOGLE_CLIENT_ID)
    throw Error('Periksa versi Worker (minimal kode versi 2) dan kecocokan Client ID dengan build.');
  console.log('Konfigurasi Worker cocok. Login asli tetap harus diuji.');
}
