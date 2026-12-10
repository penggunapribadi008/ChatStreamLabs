// Tes ujung-ke-ujung: menjalankan SERVER (Rust csl-server ATAU node sidecar.js lama) dengan cangkang palsu, lalu mencatat balasan HTTP, event SSE, dan hook ke cangkang.
// e2e-golden.json = transkrip yang direkam dari server JS LAMA (src/server.js, sebelum dihapus) pada skenario yang sama; server Rust harus menghasilkan transkrip identik.
//   node shell/server/tests/e2e.js check <path csl-server>      -> membandingkan dengan e2e-golden.json (dipakai CI), keluar 1 kalau beda
//   node shell/server/tests/e2e.js rust  <path csl-server>      -> mencetak transkrip (untuk merekam ulang golden SETELAH perubahan perilaku yang disengaja)
const {spawn}=require('child_process'),fs=require('fs'),os=require('os'),path=require('path'),http=require('http');
const mode=process.argv[2]==='check'?'rust':process.argv[2],check=process.argv[2]==='check',bin=process.argv[3];
const root=path.join(__dirname,'..','..','..');
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'e2e-')),data=path.join(dir,'data'),app=path.join(dir,'app');
fs.mkdirSync(data);fs.mkdirSync(app);
const PORT=4310;
fs.writeFileSync(path.join(data,'config.json'),JSON.stringify({port:PORT,youtube:'',tiktok:'',twitch:'',kick:'',kickRoom:''}));
fs.writeFileSync(path.join(app,'index.html'),'<html><body class="dock p-polos">INDEX</body></html>');
fs.writeFileSync(path.join(app,'ctl.html'),'<html>CTL</html>');fs.writeFileSync(path.join(app,'galert.html'),'<html>GALERT</html>');
['yt','tt','tw','kick','icon'].forEach(n=>fs.writeFileSync(path.join(app,n+'.png'),Buffer.from([137,80,78,71,1,2,3])));
const extsrc=path.join(dir,'ext');fs.mkdirSync(extsrc);fs.writeFileSync(path.join(extsrc,'manifest.json'),'{"v":1}');fs.writeFileSync(path.join(extsrc,'bg.js'),'//bg');
let p;
const env={...process.env,CG_DATA:data,CSL_EXT_SRC:extsrc,NODE_PATH:[process.env.NODE_PATH,process.env.WS_PATH||'/tmp/nm/node_modules'].filter(Boolean).join(path.delimiter)};
// Skenario ini mengendalikan koneksi sendiri. Timer Dashboard 12 dtk bisa menyela transkrip pada runner lambat.
if(mode==='rust'){env.CSL_APP_DIR=app;p=spawn(bin,['--manual-ready'],{stdio:['pipe','pipe','pipe'],env});}

else{console.error('mode js sudah tidak ada (server JS lama dihapus)');process.exit(2);}
const hooks=[],send=o=>p.stdin.write(JSON.stringify(o)+'\n');
let buf='',readyRes;const ready=new Promise(r=>readyRes=r);
p.stdout.on('data',d=>{buf+=d;let i;while((i=buf.indexOf('\n'))>=0){const l=buf.slice(0,i);buf=buf.slice(i+1);let m;try{m=JSON.parse(l);}catch{continue;}
  if(m.t==='ready')readyRes(m);
  else if(m.t==='hook'){hooks.push({name:m.name,args:m.args,ask:!!m.id});
    if(m.id){const v={setHotkeys:{lock:true},donate:{ok:true,id:m.args[1]},saveCss:{saved:'x'},checkUpdate:'none',netFetch:{status:0,text:''}}[m.name];send({t:'reply',id:m.id,value:v});}}}});
p.stderr.on('data',d=>{if(process.env.E2E_DEBUG)process.stderr.write(d);});p.on('exit',c=>{if(process.env.E2E_DEBUG)process.stderr.write('proses keluar '+c+'\n');});
const req=(method,pth,body,headers={})=>new Promise(res=>{const b=body===undefined?undefined:(typeof body==='string'?body:JSON.stringify(body));
  const r=http.request({host:'127.0.0.1',port:PORT,path:pth,method,headers:{...(b?{'Content-Type':'application/json','Content-Length':Buffer.byteLength(b)}:{}),...headers}},rs=>{const c=[];rs.on('data',x=>c.push(x));rs.on('end',()=>res({status:rs.statusCode,ct:rs.headers['content-type']||'',body:Buffer.concat(c)}));});
  r.on('error',e=>res({status:0,ct:'',body:Buffer.from(String(e.code||e))}));if(b)r.write(b);r.end();});
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const events=[];
function sse(){const r=http.get({host:'127.0.0.1',port:PORT,path:'/events'},rs=>{let b='';rs.on('data',d=>{b+=d;let i;while((i=b.indexOf('\n\n'))>=0){const f=b.slice(0,i);b=b.slice(i+2);if(f.startsWith('data: ')){try{events.push(JSON.parse(f.slice(6)));}catch{}}}});});r.on('error',()=>{});}
// ID dock yang dibuat otomatis berbasis waktu ('d'+base36(waktu)+urutan) dan angka waktu/ID dinormalkan agar transkrip bisa dibandingkan antar-jalankan
const strip=o=>JSON.parse(JSON.stringify(o,(k,v)=>(k==='t'||k==='id'||k==='since')&&typeof v==='number'?'#':(typeof v==='string'&&/^d(?=[a-z0-9]*\d)[a-z0-9]{8,10}$/.test(v)?'#dockid':v)));
(async()=>{
  await ready;await sleep(300);sse();await sleep(300);
  const out=[],rec=async(name,r)=>{const x=await r;let b=x.body.toString('utf8');if(/json/.test(x.ct)){try{b=JSON.parse(b);}catch{}}out.push({name,status:x.status,ct:x.ct.replace(/;.*$/,''),body:/png/.test(x.ct)?x.body.length:b});};
  await rec('GET /state',req('GET','/state'));await rec('GET /account',req('GET','/account'));await rec('GET /urls',req('GET','/urls'));await rec('GET /dash-state',req('GET','/dash-state'));
  send({t:'state',dash:{chat:{open:true,locked:true},docks:{}}});send({t:'ver',v:'9.9.9'});await sleep(100);
  await rec('GET /dash-state 2',req('GET','/dash-state'));
  for(const [n,u] of [['root','/'],['overlay','/?view=overlay'],['ctl','/?view=ctl'],['galert','/?view=galert'],['locked','/?locked=1'],['preview','/?preview=1'],['yt','/yt.png'],['icon','/icon.png'],['nope','/nope']])await rec('GET '+n,req('GET',u));
  await rec('POST bad origin',req('POST','/settings',{view:'global',values:{x:1}},{Origin:'http://evil.example'}));
  await rec('POST good origin',req('POST','/log',{msg:'tes log'},{Origin:'http://localhost:'+PORT}));
  await rec('settings global',req('POST','/settings',{view:'global',values:{protect:false,botNames:'foo, BAR',autoConn:false}}));
  await rec('settings dock',req('POST','/settings',{view:'dock',values:{a:1}}));
  await rec('settings bad json',req('POST','/settings','{bukan json'));
  await rec('hotkeys',req('POST','/hotkeys',{hotkeys:{lock:'Ctrl+L','dock:zz:mute':'F1'}}));
  await rec('donate-docks',req('POST','/donate-docks',{docks:[{id:'a b!',name:'  Dock Satu  ',url:'https://example.com/x y',opacity:0,dockOp:'55',refW:100,refH:9000,mute:1,fit:false},{id:'a b!',url:'',auto:true}]}));
  await rec('donate-docks bad',req('POST','/donate-docks',{docks:[{name:'B',url:'ftp://x'}]}));
  await rec('donate-docks bad2',req('POST','/donate-docks',{docks:[{url:'javascript:alert(1)'}]}));
  await rec('port-set 80',req('POST','/port-set',{port:80}));await rec('port-set avoid',req('POST','/port-set',{port:3306}));await rec('port-set abc',req('POST','/port-set',{port:'abc'}));await rec('port-set 1.5',req('POST','/port-set',{port:2000.5}));
  await rec('port-set same',req('POST','/port-set',{port:PORT}));
  for(const w of ['twitch','chat','ext','tpladd','templates','report','preview','bogus'])await rec('open '+w,req('POST','/open',{what:w,id:'a b'}));
  await rec('platform bad',req('POST','/platform',{platform:'zzz'}));await rec('platform kick off',req('POST','/platform',{platform:'kick',on:false}));
  await rec('connect kosong',req('POST','/connect',{youtube:'',tiktok:'',twitch:'',kick:'',kickRoom:'a1b2'}));
  await rec('connect tt jelek',req('POST','/connect',{youtube:'',tiktok:'nama dengan spasi',twitch:'ab',kick:'',kickRoom:''}));
  await rec('disconnect',req('POST','/disconnect',{}));
  await rec('sample',req('POST','/sample',{m:{p:'youtube',name:'x',text:'y'},target:'dock'}));await rec('sample bad',req('POST','/sample',{m:{p:'zzz'},target:'dock'}));await rec('sample-clear',req('POST','/sample-clear',{}));
  await rec('galert',req('POST','/galert',{m:{name:'Budi'.repeat(30),gift:'Rose',n:'7',coins:12.6,others:-3,img:'https://x/y.png',t:5,dur:100,max:0,size:10,order:'top'}}));await rec('galert kosong',req('POST','/galert',{}));
  await rec('send',req('POST','/send',{text:'halo',targets:['youtube','tiktok','youtube','zzz']}));
  await rec('analytics-new',req('POST','/analytics-new',{}));await rec('update-check',req('POST','/update-check',{}));
  await rec('donate',req('POST','/donate',{act:'toggle',id:'d1'}));await rec('export-css',req('POST','/export-css',{name:'a/b:c*d',css:'body{}'}));
  await rec('obs-add',req('POST','/obs-add',{port:1,password:'x'}));
  await rec('protect-toggle chat',req('POST','/protect-toggle',{}));await rec('protect-toggle dock',req('POST','/protect-toggle?t=d9',{}));await rec('protect-toggle dock2',req('POST','/protect-toggle?t=d9',{}));
  for(const n of ['send-set','autoconn-set','autoopen-set'])await rec(n,req('POST','/'+n,{on:n==='autoopen-set'?false:true}));
  await rec('templates-restore',req('POST','/templates-restore',{}));
  for(const [n,b] of [['drag',{on:1,id:'x'}],['resize',{on:0,edge:'n',id:'x'}],['lock',{on:true}],['chat-focus',{on:1}],['settings-window',{}],['win',{which:'chat',act:'min'}],['shape',{rects:[[1,2,3,4]],list:{a:1}}],['shape2',{rects:5}]])await rec(n,req('POST','/'+(n==='shape2'?'shape':n),b));
  await rec('draft',req('POST','/draft',{text:'abc'}));await rec('draft-clear',req('POST','/draft-clear',{}));
  await rec('test',req('POST','/test',{}));await sleep(11800);
  await rec('analytics',req('GET','/analytics?id=cur'));await rec('analytics id',req('GET','/analytics?id=zzz'));
  await rec('GET /events not stripped?',req('GET','/state'));
  // mulai ulang data: baca berkas yang ditulis
  const rd=f=>{try{return JSON.parse(fs.readFileSync(path.join(data,f),'utf8'));}catch{return null;}};
  const files={config:rd('config.json'),settings:rd('settings.json'),ext:fs.readdirSync(path.join(data,'extension')).sort(),log:(fs.existsSync(path.join(data,'log.txt'))?fs.readFileSync(path.join(data,'log.txt'),'utf8').trim().split('\n').map(l=>l.replace(/^\S+ /,'')):null)};
  const ev=events.filter(e=>e.type!=='msg'||(e.data&&e.data.test!==true)).map(e=>strip(e));
  const msgs=events.filter(e=>e.type==='msg'&&e.data&&e.data.test===true).map(e=>({p:e.data.p,name:e.data.name,text:e.data.text,kind:e.data.kind,bot:e.data.bot}));
  send({t:'quit'});await sleep(400);
  const T=strip({out,hooks,files,events:ev,msgs});
  if(!check){console.log(JSON.stringify(T,null,1));process.exit(0);}
  const G=strip(JSON.parse(fs.readFileSync(path.join(__dirname,'e2e-golden.json'),'utf8')));let diffs=[];
  const preview=value=>value===undefined?'<absent>':JSON.stringify(value).slice(0,120);
  const df=(a,b,p)=>{if(diffs.length>12)return;if(typeof a!==typeof b||Array.isArray(a)!==Array.isArray(b)||(a===null)!==(b===null)){diffs.push(p+': '+preview(a)+' <> '+preview(b));return;}
    if(a&&typeof a==='object'){const ks=new Set([...Object.keys(a),...Object.keys(b)]);for(const k of ks)df(a[k],b[k],p+'/'+k);}else if(a!==b)diffs.push(p+': '+preview(a)+' <> '+preview(b));};
  df(G,JSON.parse(JSON.stringify(T)),'');
  console.log(diffs.length?'GAGAL: transkrip e2e berbeda dari golden:\n  '+diffs.join('\n  '):'ok: transkrip e2e identik dengan golden ('+T.out.length+' langkah, '+T.hooks.length+' hook, '+T.events.length+' event)');
  process.exit(diffs.length?1:0);
})();
