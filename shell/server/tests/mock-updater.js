// Menguji `csl-server updater` terhadap GitHub palsu lokal: rilis lebih baru ditemukan, unduhan diverifikasi SHA-256, checksum salah/tidak ada ditolak, pra-rilis diabaikan.
//   node shell/server/tests/mock-updater.js <path csl-server>
const http=require('http'),crypto=require('crypto'),fs=require('fs'),os=require('os'),path=require('path'),{execFile}=require('child_process');
const bin=process.argv[2];const data=crypto.randomBytes(120*1024),sha=crypto.createHash('sha256').update(data).digest('hex');
let mode='ok',fails=0;const ck=(c,m)=>{if(!c){console.log('GAGAL:',m);fails++;}else console.log('ok:',m);};
const srv=http.createServer((q,r)=>{
  const base='http://127.0.0.1:'+srv.address().port;
  if(q.url.startsWith('/repos/o/r/releases')){
    const rel=(tag,pre,body)=>({tag_name:tag,draft:false,prerelease:pre,body,assets:[{name:'ChatStream-Labs_'+tag.slice(1)+'_x64-setup.exe',size:data.length,browser_download_url:base+'/dl/setup.exe'}]});
    const b=mode==='nosha'?'tanpa checksum':mode==='bad'?'SHA-256: '+'0'.repeat(64):'SHA-256: '+sha;
    return r.end(JSON.stringify([rel('v9.9.9',true,'SHA-256: '+sha),rel('v1.5.0',false,b),rel('v1.0.0',false,b)]));}
  if(q.url==='/dl/setup.exe')return r.end(data);r.statusCode=404;r.end();});
srv.listen(0,async()=>{
  const env={...process.env,CSL_GH_API:'http://127.0.0.1:'+srv.address().port};
  const run=a=>new Promise(res=>execFile(bin,['updater',...a],{env,encoding:'utf8'},(e,out)=>{try{res(out.trim().split('\n').map(l=>JSON.parse(l)));}catch{res([{status:'crash',e:String(e)}]);}}));
  let o=await run(['check','o/r','1.2.0']);ck(o[0].status==='available'&&o[0].tag==='v1.5.0'&&o[0].version==='1.5.0','rilis biasa lebih baru ditemukan, pra-rilis v9.9.9 dilewati: '+JSON.stringify(o[0]));
  o=await run(['check','o/r','1.5.0']);ck(o[0].status==='none','versi sama = tidak ada pembaruan');
  const dest=path.join(fs.mkdtempSync(path.join(os.tmpdir(),'upd-')),'setup.exe');
  o=await run(['download','o/r',dest]);ck(o[o.length-1].status==='done'&&fs.existsSync(dest)&&fs.readFileSync(dest).equals(data)&&o.some(x=>x.p===100),'unduhan cocok SHA-256 diterima dan dipindah ke tujuan');
  const d2=dest+'2';mode='bad';o=await run(['download','o/r',d2]);ck(o[o.length-1].status==='error'&&/checksum/.test(o[o.length-1].error)&&!fs.existsSync(d2)&&!fs.existsSync(d2+'.part'),'checksum salah ditolak, berkas dihapus: '+JSON.stringify(o[o.length-1]));
  mode='nosha';o=await run(['download','o/r',d2]);ck(o[o.length-1].status==='error'&&/checksum/.test(o[o.length-1].error)&&!fs.existsSync(d2),'tanpa checksum dibatalkan');
  o=await run(['check','a b/c','1.0.0']);ck(o[0].status==='error','nama repo tidak sah ditolak');
  srv.close();console.log(fails?fails+' tes gagal':'semua tes updater lulus');process.exit(fails?1:0);});
