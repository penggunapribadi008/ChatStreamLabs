// Prototipe tahap 3: menjalankan app.js ASLI di jsdom dengan chat contoh, lalu menyimpan DOM hasilnya sebagai HTML statis (tanpa script).
// HTML statis itu dirender oleh Blitz (blitz-shot) untuk menilai apakah CSS Chat Dock tampil benar tanpa mesin browser.
//   node shell/proto/snapshot.js <index.html> <keluaran.html> [dock|overlay]
const {JSDOM}=require(require.resolve('jsdom',{paths:[process.env.JSDOM_PATH||'/tmp/nm/node_modules']}));
const fs=require('fs');const [idx,out,mode]=[process.argv[2],process.argv[3],process.argv[4]||'dock'];
const html=fs.readFileSync(idx,'utf8');
const now=Date.now();
const H=[
 {p:'youtube',name:'Budi Santoso',text:'mantap bang, gas terus!',avatar:''},
 {p:'tiktok',name:'dewi.anggraini',text:'kak main game apa hari ini?'},
 {p:'youtube',name:'Andi Pratama',text:'selamat datang semuanya',mod:true},
 {p:'youtube',name:'Sinta_Rahma',text:'Terima kasih banyak kak, semangat terus!',sc:{amount:'Rp50.000',color:'#ffca28'}},
 {p:'twitch',name:'gamer_jaya',text:'gas terus bang Kappa',vip:true},
 {p:'kick',name:'Putri',text:'semangat live-nya',sc:{amount:'100 Kicks',color:'#53fc18',kicks:100}},
 {p:'tiktok',name:'Budi',kind:'gift',gift:'Rose',n:5,coins:5},
 {p:'twitch',name:'Rina_K',text:'nonton dari tadi, seru!',member:true},
 {p:'tiktok',name:'rizkyy_',kind:'join'},
 {p:'twitch',name:'StreamerBesar',kind:'raid',n:120},
].map((m,i)=>({...m,t:now-(10-i)*4000,id:i+1}));
const init={settings:{dock:{},overlay:{},global:{}},cfg:{enabled:{youtube:true,tiktok:true,twitch:true,kick:true},youtube:'@x',tiktok:'@y',twitch:'z',kick:'k',kickRoom:'',port:3000,wanted:3000,avoid:[]},
  history:H,status:{youtube:'terhubung',tiktok:'terhubung',twitch:'terhubung',kick:'terhubung'},viewers:{youtube:1234,tiktok:567,twitch:89,kick:12},likes:{tiktok:45678},since:now-3600000};
const locked=mode==='dock'?'locked=1&pin=1':'';
const dom=new JSDOM(html,{url:'http://localhost:3000/?view='+mode+(locked?'&'+locked:''),runScripts:'dangerously',pretendToBeVisual:true,
 beforeParse(w){
  w.EventSource=class{constructor(){setTimeout(()=>this.onmessage&&this.onmessage({data:JSON.stringify({type:'init',data:init})}),20);} close(){}};
  w.fetch=()=>Promise.resolve({ok:true,json:async()=>({}),text:async()=>''});
  w.ResizeObserver=class{observe(){}disconnect(){}unobserve(){}};
  w.matchMedia=w.matchMedia||(()=>({matches:false,addEventListener(){},removeEventListener(){}}));
  w.scrollTo=()=>{};w.HTMLElement.prototype.scrollTo=function(){};w.HTMLElement.prototype.scrollIntoView=function(){};
  w.addEventListener('error',e=>console.error('galat halaman:',e.message));
 }});
setTimeout(()=>{
  const d=dom.window.document;
  d.querySelectorAll('script').forEach(s=>s.remove());
  const n=d.querySelectorAll('.m').length;
  const boot=d.getElementById('boot');
  fs.writeFileSync(out,'<!doctype html>'+d.documentElement.outerHTML);
  console.log('snapshot:',out,'| pesan di DOM:',n,'| body class =',d.body.className,'| boot tersembunyi:',boot?boot.style.display:'-');
  process.exit(0);},900);
