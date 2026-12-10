// node tests/dock-view-parity.js <build/index.html> <dock-view-replay.exe>
const assert=require('node:assert/strict');
const fs=require('node:fs');
const {execFileSync}=require('node:child_process');
const {JSDOM}=require(require.resolve('jsdom',{paths:[process.env.JSDOM_PATH||process.cwd()]}));
const [page,bin]=process.argv.slice(2);
const html=fs.readFileSync(page,'utf8');
const platforms=['youtube','tiktok','twitch','kick'];
const now=1900000000000;
const changes=[
  {},
  {settings:{fs:19,chatBg:true,chatBgColor:'#ffffff',chatBgOp:100},filter:'youtube',since:now-3661000,
    viewers:{youtube:300,tiktok:30},likes:{tiktok:1234567},status:{youtube:'Terhubung (room 1)',tiktok:'offline'}},
  {settings:{fsName:13,fsText:18,gap:6,bg:75,anim:'auto',order:'top',time:true,chatBg:true,chatBgColor:'#eeeeee',chatBgOp:40},
    scroll:[70,1000,200],enabled:{kick:true,twitch:true},viewers:{kick:0,twitch:1000},since:now+2000,
    status:{youtube:'channel tidak ketemu - coba lagi 12 detik',tiktok:'GAGAL',twitch:"isn't online",kick:'menghubungkan'}},
  {settings:{order:'top',chatBg:false,viewers:false,avatar:true,botTag:false,hideBots:true,ttLikeTot:false},scroll:[69,1000,200],
    global:{sendOn:true,lockScroll:false},enabled:{tiktok:false},filter:'tiktok',since:now-360000001,
    status:{youtube:'YouTube minta persetujuan - coba lagi 15 detik',kick:'nama channel kembar - coba lagi segera'}},
  {settings:{preset:'kustom',anim:'fade'},global:{templates:[{id:'kustom',css:'body{color:red}'}]},scroll:[730,1000,200],
    filter:'kick',viewers:{youtube:0,kick:2500,tiktok:9000},likes:{tiktok:0},status:{youtube:'username tidak dikenali',kick:'not found'}},
  {enabled:{youtube:false,tiktok:false,twitch:false,kick:false},filter:'kick',scroll:[731,1000,200],viewers:{youtube:500}},
  {enabled:{tiktok:true,youtube:true},global:{lockScroll:false},scroll:[0,1000,200],settings:{anim:'',chatBg:true,chatBgColor:'#8d8d8d',chatBgOp:100}},
  {enabled:{twitch:true,kick:true},global:{sendOn:true},settings:{chatBg:true,chatBgColor:'#8c8c8c',chatBgOp:100},
    status:{youtube:'tidak ditemukan',tiktok:'COBA LAGI',twitch:'Not online',kick:'nama channel kembar - coba lagi 9 detik'}},
];
function props(style){return Object.fromEntries(Array.from(style).map(k=>[k,style.getPropertyValue(k)]));}
let tested=0;
for(const locked of [false,true])for(const preview of [false,true]){
  const cases=changes.map((change,i)=>({settings:{},global:{},filter:'all',scroll:[650,1000,200],now,booting:i===0,
    pinned:i%3!==1,locked,preview,...change}));
  const rust=JSON.parse(execFileSync(bin,[],{input:JSON.stringify(cases),encoding:'utf8'}));
  assert.equal(rust.length,cases.length);
  const dom=new JSDOM(html,{url:'http://localhost/?view=dock&static=1'+(locked?'&locked=1':'')+(preview?'&preview=1':''),
    runScripts:'dangerously',pretendToBeVisual:true,beforeParse(w){
      w.fetch=async()=>({ok:true,json:async()=>({})});
      w.matchMedia=()=>({matches:false,addEventListener(){}});
      w.ResizeObserver=class{observe(){}disconnect(){}};
    }});
  const w=dom.window,d=w.document,id=k=>d.getElementById(k),list=id('list');
  w.Date.now=()=>now;
  for(const [i,c] of cases.entries()){
    w.fixture=c;
    for(const [k,v] of Object.entries({scrollTop:c.scroll[0],scrollHeight:c.scroll[1],clientHeight:c.scroll[2]}))
      Object.defineProperty(list,k,{value:v,configurable:true,writable:true});
    w.eval("S={dock:fixture.settings,global:fixture.global};setEN(fixture.enabled);filt=fixture.filter;pinned=fixture.pinned;booting=fixture.booting;fltBuild();applyStyle();viewers=fixture.viewers||{};likes=fixture.likes||{};since=fixture.since??null;showSt(fixture.status||{});showSince()");
    const rows=platforms.map((p,k)=>{
      const el=id('st_'+p).firstElementChild;
      return [!id(['chy','cht','cw','ck'][k]).classList.contains('off'),id(['vy','vt','vw','vk'][k]).textContent,
        el?[el.classList[1]||'',el.textContent]:null];
    });
    const latest=[id('tobottom').textContent,id('tobottom').style.display==='block'];
    w.toLatest();latest.push(list.scrollTop);
    const result={classes:[...d.body.classList],root:props(d.documentElement.style),body:props(d.body.style),
      filter:w.eval('filt'),options:[...id('fltp').children].map(e=>e.dataset.f),rows,total:id('vs').textContent,
      likes:id('vl').textContent,since:id('cts').classList.contains('off')?null:id('vts').textContent,latest};
    assert.deepEqual(rust[i],result,'locked='+locked+' preview='+preview+' kasus '+i);
    assert.equal(id('usercss').textContent,'');
    tested++;
  }
}
console.log(tested+' keadaan tampilan Dock cocok dengan app.js');
process.exit(0);
