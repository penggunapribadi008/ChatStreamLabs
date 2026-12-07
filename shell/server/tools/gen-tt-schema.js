// Membuat src/tt_schema.rs (tabel skema protobuf TikTok) dari tiktok-live-proto v3, HANYA untuk pesan dan field yang dipakai aplikasi.
// Jalankan dari akar repo setelah `npm ci`:  node shell/server/tools/gen-tt-schema.js
// Catatan lisensi: tiktok-live-proto berlisensi AGPL-3.0; yang diambil hanya nomor + nama field (antarmuka protokol TikTok), bukan kodenya.
const fs=require('fs'),path=require('path');const {fieldsOf}=require('./pb-fields.js');
const ALLOW=require('./tt-allow.js');
const kindOf=f=>{switch(f.kind){case 'str':return 'K::Str';case 'bytes':return 'K::Bytes';case 'bool':return 'K::Bool';case 'int':return 'K::Int';
  case 'i64str':return f.wire==='uint64'?'K::U64':'K::I64';case 'msg':return `K::Msg("${f.type}")`;case 'repmsg':return `K::RepMsg("${f.type}")`;case 'repstr':return 'K::RepStr';case 'map':return 'K::Map';
  case '?':if(/Buffer\.from\(reader\.bytes/.test(f.type||''))return 'K::Bytes';throw new Error('jenis tak dikenal: '+JSON.stringify(f));default:throw new Error('jenis tak dikenal: '+JSON.stringify(f));}};
let out=`// DIBUAT OTOMATIS oleh shell/server/tools/gen-tt-schema.js dari tiktok-live-proto v3. JANGAN diedit tangan.
// Hanya pesan/field yang dipakai aplikasi; field lain dilewati saat dekode.
#[derive(Clone, Copy, Debug)]
pub enum K { Str, Bytes, Bool, Int, I64, U64, Msg(&'static str), RepMsg(&'static str), RepStr, Map }
pub struct F { pub n: u32, pub name: &'static str, pub k: K }
pub fn schema(msg: &str) -> Option<&'static [F]> {
    Some(match msg {
`;
for(const [m,names] of Object.entries(ALLOW)){
  const fs_=fieldsOf(m);if(!fs_)throw new Error('pesan tidak ada: '+m);
  const rows=names.map(n=>{const f=fs_.find(x=>x.name===n);if(!f)throw new Error(m+'.'+n+' tidak ada');return `F { n: ${f.num}, name: "${n}", k: ${kindOf(f)} }`;});
  out+=`        "${m}" => &[\n${rows.map(r=>'            '+r+',').join('\n')}\n        ],\n`;
}
out+='        _ => return None,\n    })\n}\n';
fs.writeFileSync(path.join(__dirname,'../src/tt_schema.rs'),out);console.log('tt_schema.rs dibuat untuk',Object.keys(ALLOW).length,'pesan');
