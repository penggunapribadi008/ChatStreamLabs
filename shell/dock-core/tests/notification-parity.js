// node tests/notification-parity.js <build/index.html> <notification-replay.exe>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
const {JSDOM} = require(require.resolve('jsdom', {paths:[process.env.JSDOM_PATH || process.cwd()]}));

const [page, binary] = process.argv.slice(2);
const dom = new JSDOM(fs.readFileSync(page,'utf8'), {
  url:'http://localhost/?view=dock&static=1', runScripts:'dangerously', pretendToBeVisual:true,
  beforeParse(w) {
    w.fetch = async () => ({ok:true,json:async()=>({})});
    w.ResizeObserver = class { observe(){} disconnect(){} };
    w.matchMedia = () => ({matches:false,addEventListener(){}});
  }
});
const w = dom.window;
const start = 100000;
const settings = {ttJoinMax:3,ttLike:true};
const steps = [];
function step(t, name, kind='join', fields={}, options={}) {
  steps.push({at:start+t,settings,...options,m:{p:'tiktok',kind,name,...fields}});
}
function tick(t) { steps.push({at:start+t}); }
step(0,'A'); step(10,'B'); step(20,'C'); step(30,'D'); step(40,'E');
step(50,'lama','join',{t:start-15001}); step(60,'ulang','join',{},{replay:true});
step(70,'X','like',{n:2}); step(90,'','like',{list:[['X',5],['Y',1,2000]]});
step(100,'X','like',{n:3}); step(110,'mati','like',{},{settings:{ttLike:false}});
tick(799); tick(800); tick(1599); tick(1600); tick(2400);
tick(6089); tick(6090); tick(6540); tick(6800); tick(7250);
step(7300,'F','join',{},{settings:{ttJoinMax:1,ttJoinFc:'#123456'}});
tick(13300); tick(13750); step(15069,'X','like',{n:1}); step(15070,'X','like',{n:1});
step(15100,'batas','join',{t:start+100}); step(15101,'lewat','join',{t:start+100});
step(15200,'mati','join',{},{settings:{ttJoin:false}}); tick(21550); tick(22000);

const rust = JSON.parse(execFileSync(binary,[],{input:JSON.stringify(steps),encoding:'utf8'}));
let now = start, serial = 0;
const timers = new Map();
w.Date.now = () => now;
w.setTimeout = (callback,delay) => { timers.set(++serial,{t:now+delay,callback}); return serial; };
w.clearTimeout = id => timers.delete(id);
function advance(to) {
  for (;;) {
    const next = [...timers].sort((a,b)=>a[1].t-b[1].t || a[0]-b[0])[0];
    if (!next || next[1].t>to) break;
    timers.delete(next[0]); now=next[1].t; next[1].callback();
  }
  now=to;
}
function canon(el,out) {
  if (!el) return null;
  return {classes:[...el.classList].filter(x=>x!=='out').sort(),platform:el.dataset.platform,
    color:el.style.color,background:el.style.background,logo:el.querySelector('.lg').getAttribute('src'),
    icon:el.querySelector('.ai').textContent,name:el.querySelector('b').textContent,
    text:el.querySelector('.at>span').textContent,out};
}
function fromRust(frame) {
  if (!frame) return null;
  const box=w.document.createElement('div'); box.innerHTML=frame.html;
  return canon(box.firstElementChild,frame.out);
}
assert.equal(rust.length,steps.length);
for (const [i,event] of steps.entries()) {
  advance(event.at);
  if (event.m) {
    const s=Object.assign({},w.eval("cur('dock')"),event.settings);
    w.addAct(event.m,!!event.replay,s,false);
  }
  const cards = id => [...w.document.querySelectorAll('#'+id+' > *')].map(el=>canon(el,el.classList.contains('out')));
  assert.deepEqual({joins:rust[i].joins.map(fromRust),like:fromRust(rust[i].like)},
    {joins:cards('ntj'),like:cards('ntl')[0] || null},'titik waktu '+(now-start));
}
console.log(steps.length+' keadaan notifikasi cocok dengan app.js');
process.exit(0);
