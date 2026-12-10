// node tests/heart-parity.js <build/index.html> <heart-replay.exe>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
const {JSDOM} = require(require.resolve('jsdom',{paths:[process.env.JSDOM_PATH || process.cwd()]}));
const [page,binary] = process.argv.slice(2);
const html = fs.readFileSync(page,'utf8');
function run(preview,events) {
  const dom = new JSDOM(html,{url:'http://localhost/?view=dock&static=1'+(preview?'&preview=1':''),
    runScripts:'dangerously',pretendToBeVisual:true,beforeParse(w){
      w.fetch=async()=>({ok:true,json:async()=>({})});
      w.ResizeObserver=class{observe(){} disconnect(){}};
      w.matchMedia=()=>({matches:false,addEventListener(){}});
    }});
  const w=dom.window;
  let now=0,serial=0,seed=7;
  const jobs=new Map();
  function schedule(fn,ms,interval) {
    jobs.set(++serial,{fn,due:now+Math.trunc(ms),interval});
    return serial;
  }
  w.setInterval=(fn,ms)=>schedule(fn,ms,ms);
  w.setTimeout=(fn,ms)=>schedule(fn,ms,0);
  w.clearTimeout=w.clearInterval=id=>jobs.delete(id);
  // heartBurst mengacak urutan hati identik. Gunakan deret terpisah untuk gaya setiap hati.
  function randomStyle(){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;}
  const rust=JSON.parse(execFileSync(binary,[],{input:JSON.stringify(events.map(e=>({...e,preview}))),encoding:'utf8'}));
  const template=w.document.createElement("template"); template.innerHTML=rust.svg;
  assert.equal(rust.frames.length,events.length);
  for(const [i,e] of events.entries()) {
    w.Math.random=randomStyle;
    for(;;){
      const next=[...jobs].sort((a,b)=>a[1].due-b[1].due||a[0]-b[0])[0];
      if(!next||next[1].due>e.at)break;
      const [id,job]=next;now=job.due;
      if(job.interval)job.due+=job.interval;else jobs.delete(id);
      job.fn();
    }
    now=e.at;
    if('current' in e){
      w.eval('S.dock={ttLikeHeart:'+String(e.enabled!==false)+'}');
      w.Math.random=()=>0.5;
      w.likeFx(e.previous,e.current);
    }
    const hearts=[...w.document.querySelectorAll('#hrt > i')];
    const vars=['--hs','--hd','--hx','--hc'];
    const styles=hearts.map(h=>vars.map(k=>k+':'+h.style.getPropertyValue(k)).join(';'));
    if(hearts.length)assert.ok(hearts[0].firstElementChild.isEqualNode(template.content.firstElementChild));
    const counter=w.document.getElementById('hrx');
    assert.deepEqual(rust.frames[i],{styles,text:counter.textContent,visible:counter.classList.contains('on')},'t='+now);
  }
  console.log(events.length+' keadaan cocok ('+(preview?'preview':'dock')+')');
}
const events=[];
function like(at,previous,current,enabled=true){events.push({at,previous,current,enabled});}
function tick(at){events.push({at});}
like(0,null,3000);like(1,3000,null);like(2,10,8);like(3,10,10);like(4,0,51);like(5,100,2101);
like(6,10,11,false);like(7,10,11);tick(76);tick(77);
like(78,11,12);like(79,12,2012);like(80,2012,4012);like(81,4012,6012);
for(let t=147;t<2050;t+=70)tick(t);
tick(2080);tick(2081);like(2150,0,50);tick(2200);tick(3000);tick(4150);tick(6000);
like(6100,80,81);tick(6170);tick(6200);like(6201,81,82);tick(6300);tick(10000);
run(false,events);
run(true,[{at:0,previous:10,current:20},{at:70},{at:2000}]);
process.exit(0);
