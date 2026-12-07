// Tes pekerja TikTok (src/tt-worker.js) tanpa jaringan dan tanpa npm install. Jalankan: node test/tt-worker-test.js
// Pustaka tiktok-live-connector sengaja TIDAK ada di folder tes, jadi konektor melapor "modul gagal dimuat" lewat protokol (membuktikan jalur status + `my`).
const {spawn}=require('child_process'),fs=require('fs'),os=require('os'),path=require('path');
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'ttw-'));
for(const f of['tt-worker.js','connectors.js'])fs.copyFileSync(path.join(__dirname,'../src',f),path.join(dir,f));
const p=spawn(process.execPath,[path.join(dir,'tt-worker.js')],{stdio:['pipe','pipe','pipe'],cwd:dir});
const got=[];let buf='',fails=0;const ck=(c,m)=>{if(!c){console.log('GAGAL',m);fails++;}};
p.stdout.on('data',d=>{buf+=d;let i;while((i=buf.indexOf('\n'))>=0){const l=buf.slice(0,i);buf=buf.slice(i+1);try{got.push(JSON.parse(l));}catch{ck(false,'stdout bukan JSON: '+l);}}});
const send=o=>p.stdin.write(JSON.stringify(o)+'\n');
setTimeout(()=>{send({cmd:'tt',user:'tester',my:7});send('bukan json');send({cmd:'stop',k:'tiktok'});send({cmd:'warm',tt:true});},200);
setTimeout(()=>{
  ck(got[0]&&got[0].t==='ready','pesan ready pertama');
  const st=got.find(m=>m.t==='status');
  ck(st&&st.k==='tiktok'&&st.my===7&&st.p==='tiktok'&&/modul gagal dimuat/.test(st.v),'status membawa k, my, p dan teks: '+JSON.stringify(st));
  send({cmd:'quit'});
},1000);
p.on('exit',c=>{ck(c===0,'keluar bersih dengan kode 0 (kode '+c+')');console.log(fails?fails+' tes gagal':'tes tt-worker lulus');process.exit(fails?1:0);});
