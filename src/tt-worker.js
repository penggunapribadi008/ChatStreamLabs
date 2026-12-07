// Pekerja konektor TikTok (migrasi Rust tahap 1). Server sekarang Rust (shell/server); konektor TikTok adalah SATU-SATUNYA bagian yang masih Node,
// karena pustaka tiktok-live-connector (protobuf + tanda tangan, hasil reverse-engineering) belum diport; itu pekerjaan tahap 2.
// Server Rust menjalankan berkas ini HANYA kalau TikTok dipakai (node.exe tidak dijalankan kalau TikTok kosong / dimatikan).
// Protokol (JSON per baris; stdout KHUSUS untuk protokol, log biasa ke stderr):
//   dari server  : {cmd:'tt',user,my} | {cmd:'stop',k} | {cmd:'warm',tt} | {cmd:'quit'}
//   ke server    : {t:'ready'} | {t:'status'|'push'|'viewers'|'likes'|'like'|'note'|'error', k, my, ...}   (`my` = generasi sambungan; server membuang yang basi)
// stdin tertutup (server mati) = keluar.
'use strict';
console.log=(...a)=>{try{process.stderr.write(a.map(String).join(' ')+'\n');}catch{}};
const readline=require('readline');
const C=require('./connectors.js');
const out=m=>{try{process.stdout.write(JSON.stringify(m)+'\n');}catch{}};
const stops={tiktok:null};
const apiFor=(k,my)=>({
  alive:()=>true, // yang basi dihentikan lewat cmd 'stop' dan dibuang server lewat `my`
  status:(p,v)=>out({t:'status',k,my,p,v}),
  push:m=>out({t:'push',k,my,m}),
  viewers:(p,n)=>out({t:'viewers',k,my,p,n}),
  likes:(p,n)=>out({t:'likes',k,my,p,n}),
  like:n=>out({t:'like',k,my,n}),
  note:msg=>out({t:'note',k,my,msg}),
  live:()=>{}
});
const stop=k=>{const f=stops[k];stops[k]=null;if(f){try{f();}catch{}}};
const rl=readline.createInterface({input:process.stdin});
rl.on('line',line=>{
  let d;try{d=JSON.parse(line);}catch{return;}
  if(!d||typeof d!=='object')return;
  try{
    if(d.cmd==='tt'){stop('tiktok');stops.tiktok=C.startTT(d.user,apiFor('tiktok',d.my));}
    else if(d.cmd==='stop'){stop(d.k);}
    else if(d.cmd==='warm'){if(d.tt){try{require('tiktok-live-connector');}catch{}}}
    else if(d.cmd==='quit'){process.exit(0);}
  }catch(err){out({t:'error',msg:String(err&&err.message||err)});}
});
rl.on('close',()=>process.exit(0));
process.on('uncaughtException',err=>out({t:'error',msg:String(err&&err.stack||err).slice(0,500)}));
process.on('unhandledRejection',err=>out({t:'error',msg:String(err&&err.stack||err).slice(0,500)}));
out({t:'ready'});
