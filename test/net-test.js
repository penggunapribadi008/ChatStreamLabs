// Tes v1.1.17: pembaca username (TikTok/Twitch/Kick) + perilaku sambung ulang Twitch, Kick, TikTok TANPA jaringan (ws, fetch, pustaka TikTok dan waktu dipalsukan).
//   node test/net-test.js
const fs=require('fs'),os=require('os'),path=require('path'),http=require('http'),Module=require('module');
let fails=0,n=0;const ck=(c,m)=>{n++;if(!c){console.log('GAGAL',m);fails++;}};
// ---- 1) pembaca isian (fungsi diambil dari server.js)
const SRC=fs.readFileSync(path.join(__dirname,'../src/server.js'),'utf8');
const L=nm=>SRC.split('\n').find(l=>l.startsWith('function '+nm+'('));
const T=new Function(L('ttTarget')+L('twTarget')+L('kkTarget')+';return{tt:ttTarget,tw:twTarget,kk:kkTarget};')();
ck(T.tt('@pekora.ch')==='pekora.ch'&&T.tt('https://www.tiktok.com/@dewi.anggraini/live?x=1')==='dewi.anggraini'&&T.tt('Nama Tampilan')===null,'TikTok: @user, link live, nama berspasi ditolak');
ck(T.tw('https://www.twitch.tv/popout/pekora/chat?popout=')==='pekora','Twitch: link popout terbaca sebagai nama kanal, bukan "popout"');
ck(T.tw('https://www.twitch.tv/moderator/Pekora')==='pekora'&&T.tw('#Pekora')==='pekora'&&T.tw('twitch.tv/pekora')==='pekora'&&T.tw('Nama Tampilan')===null,'Twitch: moderator, #nama, link biasa, nama berspasi ditolak');
ck(T.kk('https://kick.com/popout/some_user/chat')==='some-user'&&T.kk('kick.com/some_user')==='some-user'&&T.kk('Nama Tampilan')===null,'Kick: popout, garis bawah jadi tanda hubung');
// ---- 2) alat uji: ws, fetch, pustaka TikTok, jam
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'nt-'));process.env.CG_DATA=dir;
const WSI=[];
class W{constructor(u){this.url=u;this.h={};this.sent=[];this.closed=false;if(u!==undefined)WSI.push(this);}on(e,f){(this.h[e]=this.h[e]||[]).push(f);return this;}send(x){this.sent.push(String(x));}close(){this.closed=true;}emit(e,...a){(this.h[e]||[]).forEach(f=>f(...a));}}
class Sv extends W{constructor(){super();this.clients=new Set();}}W.WebSocketServer=Sv;W.Server=Sv;
const TTI=[];let ttMode='fail';
class TTC{constructor(u){this.u=u;this.h={};TTI.push(this);}on(e,f){this.h[e]=f;return this;}disconnect(){}connect(){return ttMode==='ok'?Promise.resolve({}):Promise.reject(new Error('offline'));}}
const FAKE={ws:W,'tiktok-live-connector':{TikTokLiveConnection:TTC,WebcastEvent:{},ControlEvent:{DISCONNECTED:'disc'}}};
const oload=Module._load;Module._load=function(r,...a){return FAKE[r]||oload.call(this,r,...a);};
let clock=Date.now();Date.now=()=>clock;
const RT=[],WD=[];const rST=global.setTimeout,rSI=global.setInterval;
global.setTimeout=function(f,ms,...a){if(typeof f==='function'&&f.name==='attempt'){const o={f,ms};RT.push(o);return{unref(){},ref(){}};}return rST.call(this,f,ms,...a);};
global.setInterval=function(f,ms,...a){if(typeof f==='function'&&ms===30000){const o={f};WD.push(o);return{unref(){},ref(){},o};}return rSI.call(this,f,ms,...a);};
const rCI=global.clearInterval;global.clearInterval=h=>{if(h&&h.o){h.o.dead=true;return;}return rCI(h);};
const tick=ms=>{clock+=ms;WD.filter(w=>!w.dead).forEach(w=>w.f());};
const lastRetry=()=>RT[RT.length-1];
fs.writeFileSync(path.join(dir,'config.json'),JSON.stringify({port:39630,twitch:'pekora',kick:'some_user',enabled:{youtube:false,tiktok:false,twitch:true,kick:true}}));
global.fetch=async url=>({ok:true,json:async()=>({id:5,chatroom:{id:99}})});
const S=require('../src/server.js');
const getStatus=()=>new Promise(res=>{const r=http.get({host:'127.0.0.1',port:S.port,path:'/events'},x=>{let b='';x.on('data',d=>{b+=d;const m=b.match(/data: (.*)\n\n/);if(m){r.destroy();res(JSON.parse(m[1]).data.status);}});});});
const wait=ms=>new Promise(r=>rST(r,ms));
(async()=>{
  await S.ready;
  const connect=o=>new Promise(res=>{const r=http.request({host:'127.0.0.1',port:S.port,path:'/connect',method:'POST',headers:{'Content-Type':'application/json'}},x=>{x.resume();x.on('end',res);});r.end(JSON.stringify(Object.assign({youtube:'',tiktok:'',twitch:'',kick:'',kickRoom:''},o)));}); // memulai sambungan seperti tombol Simpan di Koneksi
  await connect({twitch:'pekora'});await wait(300); // Twitch dites sendiri dulu (jam palsu menggerakkan semua pengawas sekaligus)
  // ---- Twitch
  const tw=()=>WSI.filter(w=>/twitch/.test(w.url)),kk=()=>WSI.filter(w=>/pusher/.test(w.url));
  ck(tw().length===1,'Twitch: satu sambungan dibuat saat start');
  let w=tw()[0];w.emit('open');ck(w.sent.some(x=>/JOIN #pekora/.test(x)),'Twitch: JOIN kanal dikirim');
  w.emit('message',':justinfan1!justinfan1@justinfan1.tmi.twitch.tv JOIN #pekora\r\n');
  ck(/^terhubung/.test((await getStatus()).twitch),'Twitch: status terhubung setelah JOIN');
  tick(250000);ck(w.sent.some(x=>/^PING/.test(x)),'Twitch: diam 4 menit -> kirim PING sendiri');
  tick(180000);let st=(await getStatus()).twitch;ck(/tidak ada kabar/.test(st)&&/coba lagi 10 detik/.test(st)&&w.closed,'Twitch: diam 7 menit -> dianggap putus, coba lagi 10 detik ('+st+')');
  ck(lastRetry().ms===10000,'Twitch: jeda pertama 10 dtk');
  // gagal beruntun: 20, 40, 40
  const failTw=()=>{lastRetry().f();const x=tw()[tw().length-1];x.emit('error',new Error('x'));return lastRetry().ms;};
  const ds=[failTw(),failTw(),failTw()];ck(ds.join(',')==='20000,40000,40000','Twitch: jeda makin lama 20,40,40 dtk ('+ds+')');
  // berhasil -> reset
  lastRetry().f();w=tw()[tw().length-1];w.emit('open');w.emit('message',':a!a@a.tmi.twitch.tv JOIN #pekora\r\n');w.emit('close');
  ck(lastRetry().ms===10000,'Twitch: setelah berhasil JOIN, jeda kembali 10 dtk');
  // macet: tidak pernah open
  lastRetry().f();w=tw()[tw().length-1];tick(21000);st=(await getStatus()).twitch;ck(/koneksi macet/.test(st),'Twitch: tidak terbuka dalam 20 detik = macet, diulang');
  // ---- Kick (Twitch dikosongkan dulu supaya pengawasnya tidak ikut berbunyi)
  await connect({kick:'some_user'});await wait(300);
  ck(kk().length===1,'Kick: satu sambungan dibuat saat start');
  const cache=()=>{try{return JSON.parse(fs.readFileSync(path.join(dir,'kick-cache.json'),'utf8'));}catch{return null;}};
  ck(cache()&&cache()['some-user']&&cache()['some-user'].room===99,'Kick: ID chatroom dari API disimpan ke kick-cache.json');
  let k=kk()[0];k.emit('open');k.emit('message',JSON.stringify({event:'pusher:connection_established',data:'{}'}));
  ck(k.sent.some(x=>/chatrooms\.99\.v2/.test(x)),'Kick: subscribe ke chatroom 99');
  k.emit('message',JSON.stringify({event:'pusher_internal:subscription_succeeded',channel:'chatrooms.99.v2',data:'{}'}));
  ck(/^terhubung/.test((await getStatus()).kick),'Kick: terhubung');
  tick(250000);ck(k.sent.some(x=>/pusher:ping/.test(x)),'Kick: diam 4 menit -> kirim ping');
  tick(130000);st=(await getStatus()).kick;ck(/tidak ada kabar/.test(st)&&k.closed,'Kick: diam 6 menit -> sambung ulang ('+st+')');
  ck(lastRetry().ms===15000,'Kick: jeda pertama 15 dtk');
  // API menolak -> pakai simpanan
  global.fetch=async()=>({ok:false,status:403,json:async()=>({})});
  const before=kk().length;lastRetry().f();await wait(80);
  ck(kk().length===before+1,'Kick: API menolak (403) tapi tetap tersambung memakai ID chatroom simpanan');
  k=kk()[kk().length-1];k.emit('open'); // terbuka tapi tidak pernah masuk chatroom
  tick(26000);st=(await getStatus()).kick;ck(/tidak bisa masuk chatroom/.test(st),'Kick: tidak masuk chatroom dalam 25 detik = diulang ('+st+')');
  ck(!cache()||!cache()['some-user'],'Kick: ID simpanan yang tidak berhasil dibuang');
  ck(lastRetry().ms===30000,'Kick: gagal beruntun ke-2, jeda 30 dtk');
  // tanpa API dan tanpa simpanan -> pesan jelas dan jeda makin lama
  lastRetry().f();await wait(80);st=(await getStatus()).kick;ck(/gagal ambil info channel/.test(st),'Kick: tanpa API dan tanpa simpanan -> pesan jelas');
  const d1=lastRetry().ms;lastRetry().f();await wait(80);const d2=lastRetry().ms;ck(d1===60000&&d2===60000,'Kick: gagal beruntun ke-3 dst, jeda mentok 60 dtk ('+d1+','+d2+')');
  // ---- TikTok (connectors.js)
  const C=require('../src/connectors.js');const log=[];
  const stop=C.startTT('dewi',{alive:()=>true,status:(p,v)=>log.push(v),push(){},viewers(){},likes(){},like(){},note(){},live(){}});
  await wait(50);const ms=[];
  for(let i=0;i<4;i++){ms.push(lastRetry().ms);lastRetry().f();await wait(30);}
  ck(ms.join(',')==='15000,30000,60000,60000','TikTok: jeda gagal beruntun 15,30,60,60 dtk ('+ms+')');
  ttMode='ok';lastRetry().f();await wait(50);ck(/^terhubung/.test(log[log.length-1]),'TikTok: tersambung');
  ttMode='fail';TTI[TTI.length-1].h['disc']();ck(lastRetry().ms===15000,'TikTok: setelah berhasil, jeda kembali 15 dtk');
  stop();
  console.log(fails?fails+' tes gagal':'net-test: '+n+' cek lulus');process.exit(fails?1:0);
})().catch(e=>{console.error(e);process.exit(1);});
