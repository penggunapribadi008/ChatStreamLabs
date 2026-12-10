// Bukti kesamaan: app.js ASLI (jsdom) vs dock-core (Rust) untuk pesan chat Dock. HTML kedua sisi dikanonkan (atribut/kelas/gaya diurutkan) lalu dibandingkan.
//   TZ=Asia/Jakarta node shell/dock-core/tests/dock-parity.js <index.html> <path dock-render>      (butuh jsdom: npm i jsdom, atau JSDOM_PATH)
const {JSDOM}=require(require.resolve('jsdom',{paths:[process.env.JSDOM_PATH||'/tmp/nm/node_modules',process.cwd()+'/node_modules']}));
const fs=require('fs'),os=require('os'),path=require('path'),{execFileSync}=require('child_process');
const [idx,bin]=[process.argv[2],process.argv[3]];const html=fs.readFileSync(idx,'utf8');
const T0=Date.UTC(2026,11,8,3,5,0);
const U='https://example.com/';
const M=[
 {p:'youtube',name:'Budi Santoso',text:'mantap bang, gas terus!'},
 {p:'tiktok',name:'dewi.anggraini',text:'kak main game apa hari ini?'},
 {p:'youtube',name:'Andi Pratama',text:'selamat datang <semuanya> & "kawan"',mod:true},
 {p:'youtube',name:'Nightbot',text:'Jangan lupa subscribe!',bot:true},
 {p:'youtube',name:'Owner Chan',text:'halo',owner:true},
 {p:'youtube',name:'Sinta_Rahma',text:'Terima kasih banyak kak!',sc:{amount:'Rp50.000',color:'#ffca28'}},
 {p:'youtube',name:'Warna Salah',text:'sc warna rusak',sc:{amount:'$5.00',color:'merah'}},
 {p:'youtube',name:'Stiker',text:'',sticker:true,stk:U+'s.png',sc:{amount:'$2.00',color:'#1565c0'}},
 {p:'youtube',name:'Stiker Teks',text:'makasih',sticker:true,stk:U+'s2.png',sc:{amount:'$2.00',color:'#1565c0'}},
 {p:'youtube',name:'Stiker Default',text:'[Super Sticker]',sticker:true,stk:U+'s3.png',sc:{amount:'$1.00',color:'#1565c0'}},
 {p:'youtube',name:'Member Baru',text:'',member:true,mbd:U+'mb.png'},
 {p:'youtube',name:'Member Biasa',text:'hai member',member:true,mbd:'http://tidak-aman/mb.png'},
 {p:'youtube',name:'Emoji Yt',text:'halo :wow: dunia',emo:[[5,10,U+'e1.png']]},
 {p:'twitch',name:'gamer_jaya',text:'gas terus bang Kappa',vip:true,emo:[[19,24,U+'kappa.png']]},
 {p:'twitch',name:'Rina_K',text:'nonton dari tadi',member:true},
 {p:'twitch',name:'BudiBits',text:'mantap',sc:{amount:'500 bits',color:'#9c3ee8',bits:500}},
 {p:'twitch',name:'Sorot',text:'pesan disorot',hl:true},
 {p:'twitch',name:'Me Aksi',text:'melambai',me:true},
 {p:'kick',name:'kick_fans',text:'halo dari Kick!',mod:true},
 {p:'kick',name:'Putri',text:'semangat',sc:{amount:'100 Kicks',color:'#53fc18',kicks:100}},
 {p:'kick',name:'Raja VIP',text:'vip kick',vip:true,member:true},
 {p:'tiktok',name:'Avatar Ada',text:'ada foto',avatar:'https://p16.example.com/a"b.jpg'},
 {p:'tiktok',name:'émile ñandú',text:'nama beremoji aksen'},
 {p:'tiktok',name:'',text:'tanpa nama'},
 {p:'tiktok',name:'Emoji Tiktok',text:'😀 halo 😀',emo:[[0,1,U+'a.png'],[7,8,U+'b.png'],[3,99,U+'rusak.png'],[2,3,'http://x/y.png']]},
 {p:'tiktok',name:'Teks Kosong',text:''},
].map((m,i)=>({...m,t:T0+i*61000,id:i+1}));
const activities = [
  {p:'youtube',kind:'gift',gift:'Mawar <&>',n:3},
  {p:'tiktok',kind:'join'}, {p:'tiktok',kind:'like',n:1234},
  {p:'tiktok',kind:'gift',gift:'Rose',coins:12345,n:2,img:U+'gift.webp?a=1&b=2'},
  {p:'tiktok',kind:'gift',img:'data:text/html,ignore',coins:1},
  {p:'tiktok',kind:'follow'}, {p:'tiktok',kind:'share'}, {p:'tiktok',kind:'repost'}, {p:'tiktok',kind:'sub'},
  {p:'twitch',kind:'sub',plan:'Prime'}, {p:'twitch',kind:'sub',months:3,plan:'2000',text:'<hello>'},
  {p:'twitch',kind:'gift',to:'Rina'}, {p:'twitch',kind:'gift',n:2000,plan:'3000'},
  {p:'twitch',kind:'raid',n:12345}, {p:'twitch',kind:'announce',text:'Pengumuman!'}, {p:'twitch',kind:'first'},
  {p:'kick',kind:'gift',n:3}, {p:'kick',kind:'sub',months:3}, {p:'kick',kind:'sub'},
  {p:'kick',kind:'follow'}, {p:'kick',kind:'raid'}, {p:'kick',kind:'raid',n:6789},
  {p:'kick',kind:'reward',title:'Main lagi',text:'ayo!'}, {p:'lain',kind:'gift'},
];
M.push(...activities.map((m,i)=>({...m,name:i%2?'A <&> B':'',t:T0+i,id:100+i})));
const VARIANTS={
 bawaan:{},
 diubah:{ytGift:true,ttGiftMin:5,ttAct:false,ttGiftFc:'#2468ab',ttGiftBg:false,ttShare:true,twAct:false,kkGiftMin:4,ytScBg:'custom',ytScBgC:'#12ab34',ytScBgOp:55,ytScFcOn:true,ytScFc:'#ff0000',ytScAmt:false,ytMemNameOn:true,ytMemC:'#00aaff',ytMemBadge:true,ytModNameOn:false,ytModBadge:false,ytModC:'#abcdef',twVipBadge:false,twHl:false,twMemBadge:false,twMemNameOn:true,twMemC:'#111111',kkVipBadge:false,kkMemBadge:false,twBitsBg:'none',twBitsAmt:false,twBitsFcOn:true,twBitsFc:'#00ff00',twBitsBgOp:33,kkKicks:false,kkKicksBgOp:50.5},
 matiSticker:{ytSticker:false,ytSc:false,twBits:false},
};
// catatan: atribut referrerpolicy diabaikan di kedua sisi: jsdom tidak memantulkan properti referrerPolicy ke atribut (browser sungguhan memantulkannya)
const canon=(el)=>{
  if(el.nodeType===3)return {t:el.textContent};
  const st={};for(let i=0;el.style && i<el.style.length;i++){const k=el.style[i];st[k]=el.style.getPropertyValue(k).replace(/"/g,'');}
  const at={};for(const a of el.attributes){if(a.name==='class')at.class=[...el.classList].sort().join(' ');else if(a.name!=='style'&&a.name!=='referrerpolicy')at[a.name]=a.value;}
  const kids=[];for(const c of el.childNodes)kids.push(canon(c));
  // gabungkan teks bersebelahan
  const merged=[];for(const k of kids){if(k.t!==undefined&&merged.length&&merged[merged.length-1].t!==undefined)merged[merged.length-1].t+=k.t;else merged.push(k);}
  return {tag:el.tagName,at:Object.fromEntries(Object.entries(at).sort()),st:Object.fromEntries(Object.entries(st).sort()),kids:merged};};
const fromHtml=(h)=>{const d=new JSDOM('<body></body>').window.document;const c=d.createElement('div');c.innerHTML=h;return [...c.children].map(canon);};
async function runJs(variant){
  const init={settings:{dock:{...variant,max:200},overlay:{},global:{}},cfg:{enabled:{youtube:true,tiktok:true,twitch:true,kick:true},youtube:'',tiktok:'',twitch:'',kick:'',kickRoom:'',port:3000,wanted:3000,avoid:[]},history:M,status:{},viewers:{},likes:{},since:null};
  const observers=[];
  const dom=new JSDOM(html,{url:'http://localhost:3000/?view=dock&locked=1',runScripts:'dangerously',pretendToBeVisual:true,beforeParse(w){
    w.MutationObserver=class extends w.MutationObserver{constructor(callback){super(callback);observers.push(this);}};
    w.Date.now=()=>T0+3600000;w.EventSource=class{constructor(){setTimeout(()=>this.onmessage&&this.onmessage({data:JSON.stringify({type:'init',data:init})}),20);}close(){}};
    w.fetch=()=>Promise.resolve({ok:true,json:async()=>({}),text:async()=>''});w.ResizeObserver=class{observe(){}disconnect(){}unobserve(){}};
    w.matchMedia=w.matchMedia||(()=>({matches:false,addEventListener(){},removeEventListener(){}}));w.scrollTo=()=>{};w.HTMLElement.prototype.scrollTo=function(){};w.HTMLElement.prototype.scrollIntoView=function(){};}});
  await new Promise(r=>setTimeout(r,1200));
  const out=[...dom.window.document.querySelectorAll('#msgs > .m.msg, #msgs > .cs-act')].map(canon);for(const observer of observers)observer.disconnect();dom.window.close();return out;}
(async()=>{let fails=0,total=0;
  for(const [name,variant] of Object.entries(VARIANTS)){
    const f1=path.join(os.tmpdir(),'ds.json'),f2=path.join(os.tmpdir(),'dm.json');fs.writeFileSync(f1,JSON.stringify(variant));fs.writeFileSync(f2,JSON.stringify(M));
    const rust=JSON.parse(execFileSync(bin,[f1,f2,'420'],{encoding:'utf8'})).flatMap(fromHtml);
    const js=await runJs(variant);
    let bad=0;
    if(js.length!==rust.length){console.log(`GAGAL [${name}]: jumlah pesan JS=${js.length} Rust=${rust.length}`);bad++;}
    for(let i=0;i<Math.min(js.length,rust.length);i++){total++;const a=JSON.stringify(js[i]),b=JSON.stringify(rust[i]);if(a!==b){bad++;if(bad<4){console.log(`GAGAL [${name}] pesan #${i}:\n JS  :${a.slice(0,700)}\n RUST:${b.slice(0,700)}`);}}}
    console.log(`${bad?'GAGAL':'ok'}: varian "${name}": ${js.length} pesan dibandingkan`+(bad?` (${bad} beda)`:''));fails+=bad;}
  console.log(fails?fails+' perbedaan':'dock-core identik dengan app.js ('+total+' pesan)');process.exit(fails?1:0);})();
