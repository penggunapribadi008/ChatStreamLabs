// Memeriksa HTML yang dilayani untuk Chat Dock (?view=dock&locked=1): harus bebas panel "Memuat..." buram (kelas boot0), dan jendela lain tidak berubah.
//   node shell/server/tests/check-locked.js <path csl-server> <folder app berisi index.html>
const {spawn}=require('child_process'),fs=require('fs'),os=require('os'),path=require('path'),http=require('http');
const [bin,app]=[process.argv[2],process.argv[3]];let fails=0;const ck=(c,m)=>{if(!c){console.log('GAGAL:',m);fails++;}else console.log('ok:',m);};
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'cl-')),data=path.join(dir,'data');fs.mkdirSync(data);fs.writeFileSync(path.join(data,'config.json'),JSON.stringify({port:4350}));
const p=spawn(bin,[],{stdio:['pipe','pipe','pipe'],env:{...process.env,CG_DATA:data,CSL_APP_DIR:app}});
const get=u=>new Promise(r=>http.get({host:'127.0.0.1',port:4350,path:u},x=>{let b='';x.on('data',d=>b+=d);x.on('end',()=>r(b));}).on('error',()=>r('')));
let buf='';p.stdout.on('data',async d=>{buf+=d;if(!buf.includes('"ready"'))return;buf='';
  const dock=await get('/?view=dock&locked=1&pin=1'),dock2=await get('/?view=dock&locked=1'),prev=await get('/?view=dock&locked=1&preview=1'),ov=await get('/?view=overlay'),plain=await get('/?view=dashboard'),root=await get('/');
  ck(dock.includes('<body class="dock p-polos boot0">')&&dock.includes('body.boot0 #boot{display:none}')&&dock.includes('html body.boot0.dock{background:transparent}'),'Chat Dock (locked=1): boot0 + gaya transparan');
  ck(dock2.includes('boot0'),'Chat Dock tanpa pin: boot0 juga');
  ck(!prev.includes('boot0')&&!ov.includes('boot0')&&!plain.includes('boot0')&&!root.includes('boot0'),'preview, overlay, Dashboard, root: TIDAK berubah');
  ck(plain.includes('<body class="dock p-polos th-spatial">'),'Dashboard tetap th-spatial');
  ck([dock,dock2,prev,ov,root].every(h=>!h.includes('id="panel"') && h.includes('id="msgs"') && h.includes('id="fltb"')),'Dock dan overlay memuat elemen live saja');
  ck(plain.includes('id="panel"') && plain.includes('id="conn"'),'Dashboard memuat pengaturan dan koneksi');
  ck(dock.includes('id="boot"')&&dock.includes('Memuat'),'elemen #boot tetap ada (pesan galat bootFail tetap bisa tampil)');
  p.stdin.write(JSON.stringify({t:'quit'})+'\n');setTimeout(()=>{console.log(fails?fails+' tes gagal':'tes Chat Dock lulus');process.exit(fails?1:0);},300);});
