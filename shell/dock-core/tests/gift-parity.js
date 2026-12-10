// node tests/gift-parity.js <build/index.html> <gift-replay.exe>
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {execFileSync} = require('node:child_process');
const {JSDOM} = require(require.resolve('jsdom',{paths:[process.env.JSDOM_PATH || process.cwd()]}));
const [page,binary] = process.argv.slice(2);
const html = fs.readFileSync(page,'utf8');
const now = 20000;
const cases = [];
function add(settings={},message={},context={}) {
  cases.push({now,settings:{fade:1.25,...settings},m:{p:'tiktok',kind:'gift',name:'Rina <&>',gift:'Rose',coins:5,n:2,t:now,...message},...context});
}
for(const p of ['tiktok','youtube']){
  const flag=p==='tiktok'?'ttGift':'ytGift';
  for(const enabled of [false,true])for(const alert of [false,true]){
    for(const context of [{},{preview:true},{replay:true}]) add({[flag]:enabled,[flag+'Al']:alert},{p},context);
  }
}
for(const t of [null,0,now-8000,now-8001,now-8500,now+1])add({},{t});
for(const coins of [0,4,5,6])add({ttGiftMin:5},{coins});
for(const img of ['a.HEIC?x=1&y=2','t.image','a.webp','a.PNG','photo.JPEG','q','p.heif#v','a.png?file=.jpg'])
  add({},{img:'https://cdn.example/'+img});
for(const img of ['data:image/png,x','HTTP://cdn.example/t.jpg',null])add({},{img});
add({ttGiftAlSz:150,ttGiftAlOrder:'top',ttGiftAlMax:4,ttGiftAlDur:9},{others:3,img:null});
add({ttGiftAl:false},{sample:true});add({fade:0});add({fade:-1});add({ttAct:false});
add({},{p:'twitch',kind:'raid'});add({},{p:'kick',kind:'reward'});add({},{p:'unknown'});
add({},{p:'twitch',kind:'gift'});add({kkGiftMin:3},{p:'kick',kind:'gift'});
add({ytGift:true,ttGiftMin:100},{p:'youtube',coins:0});add({ttGift:false,ttGaDur:7});
const frames=JSON.parse(execFileSync(binary,[],{input:JSON.stringify(cases),encoding:'utf8'}));
assert.equal(frames.length,cases.length);
for(const preview of [false,true]){
  const dom=new JSDOM(html,{url:'http://localhost/?view=dock&static=1'+(preview?'&preview=1':''),
    runScripts:'dangerously',pretendToBeVisual:true,beforeParse(w){
      w.fetch=async()=>({ok:true,json:async()=>({})});
      w.ResizeObserver=class{observe(){}disconnect(){}};
      w.matchMedia=()=>({matches:false,addEventListener(){}});
    }});
  const w=dom.window, doc=w.document, box=doc.getElementById('msgs');
  for(const [i,c] of cases.entries()){
    if(!!c.preview!==preview)continue;
    box.replaceChildren();
    let time=now;
    const posts=[],timers=[];
    w.Date.now=()=>time;
    w.fetch=async(path,options)=>{posts.push([path,JSON.parse(options.body)]);return {ok:true};};
    w.setTimeout=(fn,ms)=>timers.push({due:time+Math.trunc(ms),fn});
    w.caseSettings=c.settings;
    const s=w.eval("S.dock=window.caseSettings;cur('dock')");
    w.addAct(c.m,!!c.replay,s,false);
    const rust=frames[i], row=box.firstElementChild;
    assert.deepEqual(posts,rust.post?[rust.post]:[],'POST kasus '+i);
    assert.equal(!!row,!!rust.card,'baris kasus '+i);
    if(!row)continue;
    const rendered=doc.createElement('div');rendered.innerHTML=rust.card.html;
    assert.equal(rendered.textContent,row.textContent);
    assert.equal(rendered.firstElementChild.className,row.className);
    const img=row.querySelector('.ai img'),urls=[];
    if(img){
      assert.equal(rendered.querySelector('.ai img').getAttribute('src'),img.getAttribute('src'));
      while(img.parentNode){
        assert.ok(urls.length<5);
        urls.push(img.getAttribute('src'));img.dispatchEvent(new w.Event('error'));
      }
      assert.equal(row.querySelector('.ai').textContent,'🎁');
    }
    assert.deepEqual(urls,rust.card.images,'gambar kasus '+i);
    let fade=null,remove=null;
    while(timers.length){
      const timer=timers.shift();time=timer.due;timer.fn();
      if(!row.parentNode)remove=time;else if(row.classList.contains('out'))fade=time;
    }
    assert.equal(fade,rust.card.fade,'fade kasus '+i);
    assert.equal(remove,rust.card.remove,'hapus kasus '+i);
  }
}
console.log(cases.length+' skenario aktivitas Dock cocok dengan app.js');
process.exit(0);
