// Regresi rilis publik. Seluruh data akun dan konfigurasi di sini merupakan data uji.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {spawn} = require('node:child_process');
const {createInterface} = require('node:readline');
const {once} = require('node:events');
const {setTimeout: delay} = require('node:timers/promises');

async function verify(upgrade) {
  const [bin, app] = process.argv.slice(2);
  assert.ok(!fs.existsSync(path.join(app,'extension','manifest.json')), 'Resource installer masih memuat ekstensi aktif');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'csl-public-'));
  const extension = path.join(dir, 'extension');
  if (upgrade) fs.mkdirSync(extension);
  const write = (name, value) => fs.writeFileSync(path.join(dir, name), JSON.stringify(value));
  const legacy = {sendOn:true, autoOpen:true, autoConn:true, obsPass:'sandi-uji'};
  if (upgrade) write('settings.json', {global:legacy});
  if (upgrade) write('config.json', {port:4358, youtube:'@contoh', tiktok:'contoh'});
  if (upgrade) write('extension/manifest.json', {name:'ChatStream Labs - Pengirim Chat', manifest_version:3});
  const child = spawn(bin, [], {env:{...process.env, CSL_GOOGLE_CLIENT_ID:"", CSL_TWITCH_CLIENT_ID:"", CG_DATA:dir, CSL_APP_DIR:app}, stdio:['pipe','pipe','inherit']});
  const closed = once(child,'exit');
  const hooks = [];
  const lines = createInterface({input:child.stdout});
  const ready = new Promise(resolve => lines.on('line', line => {
    const message = JSON.parse(line);
    if (message.t === 'ready') resolve(message.port);
    if (message.t === 'hook') hooks.push(message);
  }));
  const stop = setTimeout(() => child.kill(), 30000);
  try {
    const port = await Promise.race([ready,closed.then(([code])=>{throw Error('Server berhenti: '+code);})]);
    const base = 'http://127.0.0.1:'+port;
    const html = await (await fetch(base+'/?view=dashboard')).text();
    const token = html.match(/<meta name="csl-session" content="([0-9a-f]{32})">/)[1];
    const overlay = await (await fetch(base+'/?view=overlay')).text();
    assert.ok(!overlay.includes(token));
    const post = (route, body, headers={'X-CSL-Session':token}) => fetch(base+route,{
      method:'POST',headers,body:JSON.stringify(body)
    });
    assert.equal((await post('/ready',{},{})).status,403);
    assert.equal((await post('/official/authorize',{platform:'youtube'},{})).status,403);
    for (const platform of ['youtube','twitch','tiktok','kick']) {
      const result = await (await post('/official/authorize',{platform})).json();
      assert.ok(result.error);
    }
    assert.ok(!hooks.some(h=>h.name==='open'));
    assert.equal((await post('/send',{targets:['youtube'],text:'uji'})).status,403);
    assert.equal((await fetch(base+'/ext')).status,403);
    assert.equal((await post('/settings',{view:'global',values:legacy})).status,200);
    assert.equal((await post('/ready',{})).status,200);
    const cfg = {youtube:'@contoh',tiktok:'contoh',twitch:'contoh',kick:'contoh'};
    for (const platform of Object.keys(cfg)) assert.equal((await post('/platform',{platform,on:false})).status,200);
    assert.equal((await post('/connect',cfg)).status,200);
    const urls = await (await fetch(base+'/urls')).json();
    for (const [platform,domain] of Object.entries({youtube:'www.youtube.com',tiktok:'www.tiktok.com',twitch:'www.twitch.tv',kick:'kick.com'})) {
      assert.equal(new URL(urls[platform]).hostname,domain);
      assert.deepEqual(await (await post('/open',{what:platform})).json(),{ok:true});
    }
    for(let i=0;i<50 && hooks.filter(x=>x.name==='open').length<4;i++) await delay(10);
    assert.deepEqual(hooks.filter(x=>x.name==='open').map(x=>x.args[0]),Object.values(urls));
    const stream = (await fetch(base+'/events')).body.getReader();
    let initial='';
    while (!initial.includes('\n\n')) initial+=Buffer.from((await stream.read()).value).toString();
    await stream.cancel();
    const data = JSON.parse(initial.split('\n')[0].slice(6)).data;
    assert.ok(!Object.hasOwn(data.settings.global,'obsPass'));
    for(const key of ['autoConn','sendOn','autoOpen']) assert.equal(data.settings.global[key],false);
    for(const platform of Object.keys(cfg)) assert.equal(data.status[platform],'nonaktif');
    // Interaksi Dashboard diuji dengan DOM dan server asli. Hook open ditangkap cangkang uji.
    const {JSDOM, VirtualConsole} = require('jsdom');
    const errors = [];
    const virtualConsole = new VirtualConsole();
    virtualConsole.on('jsdomError', error => errors.push(error.message));
    let events;
    const observers=[];
    const dom = new JSDOM(html,{url:base+'/?view=dashboard',runScripts:'dangerously',
      pretendToBeVisual:true,virtualConsole,beforeParse(window){
        window.MutationObserver=class extends window.MutationObserver {
          constructor(callback){super(callback);observers.push(this);}
        };
        window.EventSource=class {constructor(){events=this;}};
        window.fetch=(url,options)=>fetch(new URL(url,base),options);
        window.ResizeObserver=class {observe(){} disconnect(){}};
      }});
    try {
      const page=dom.window.document;
      events.onmessage({data:JSON.stringify({type:'init',data})});
      assert.equal(dom.window.__ready,true);
      assert.equal(page.getElementById('conn').textContent,'Sambungkan');
      assert.ok(page.getElementById('sendOn').disabled);
      assert.equal(page.getElementById('disc').hidden,false);
      const sender = page.querySelector('[data-sender=youtube]');
      const permission = page.getElementById(sender.querySelector('button').getAttribute('aria-describedby'));
      assert.match(permission.textContent, /menghapus video/);
      assert.ok(sender.querySelector('button').disabled);
      assert.match(sender.textContent, /Client ID/);
      const settings = structuredClone(data.settings);
      settings.global.senders.youtube = {configured:true, pending:false, account:null};
      events.onmessage({data:JSON.stringify({type:'settings',data:settings})});
      events.onmessage({data:JSON.stringify({type:'status',data:{youtube:'terhubung'}})});
      assert.equal(sender.querySelector('button').disabled, false);
      settings.global.senders.youtube.account = 'Kanal uji';
      events.onmessage({data:JSON.stringify({type:'settings',data:settings})});
      assert.match(sender.textContent, /Kanal uji/);
      assert.equal(sender.querySelector('button').textContent, 'Cabut izin');
      events.onmessage({data:JSON.stringify({type:'settings',data:data.settings})});
      const gameInput = page.getElementById('cdmGame');
      for (const enabled of [true, false]) {
        dom.window.cdOpen();
        assert.equal(gameInput.checked, !enabled);
        gameInput.checked = enabled;
        await page.getElementById('cdmSave').onclick();
        assert.equal(page.getElementById('cdModal').hidden, true);
        assert.equal(JSON.parse(fs.readFileSync(path.join(dir,'settings.json'))).global.gameInput, enabled);
      }
      page.getElementById('yt').value='@kanaluji';
      await page.getElementById('conn').onclick();
      await page.getElementById('op_youtube').onclick();
      assert.equal((await (await fetch(base+'/urls')).json()).youtube,'https://www.youtube.com/@kanaluji/live');
      assert.deepEqual(errors,[]);
    } finally {
      observers.forEach(observer=>observer.disconnect());
      await delay(0);
      dom.window.close();
    }

    const manifest = upgrade ? JSON.parse(fs.readFileSync(path.join(extension,'manifest.json'))) : {};
    if(!upgrade) assert.ok(!fs.existsSync(extension));
    assert.ok(!manifest.permissions && !manifest.content_scripts && !manifest.background);
    assert.equal(JSON.parse(fs.readFileSync(path.join(dir,'settings.json'))).global.obsPass,'sandi-uji');
    console.log('Mode publik lulus: migrasi, kontrol sesi, empat kanal tersimpan, ekstensi dan data OBS.');
  } finally {
    clearTimeout(stop);
    if(child.exitCode===null && !child.killed) child.stdin.end('{"t":"quit"}\n');
    await closed;
    fs.rmSync(dir,{recursive:true,force:true});
  }
}
verify(false).then(()=>verify(true)).catch(e=>{console.error(e);process.exitCode=1;});

