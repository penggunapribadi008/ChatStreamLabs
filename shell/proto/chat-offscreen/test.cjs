const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const {spawn,execFileSync} = require('node:child_process');
const assert = require('node:assert/strict');
const http = require('node:http');
const pause = ms => new Promise(resolve => setTimeout(resolve, ms));
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'csl-offscreen-'));
const ext = path.join(temp,'extension');
const live = process.argv.includes('--public');
const server = http.createServer((req,res)=>{
  res.setHeader('Content-Type','text/html');
  res.end(req.url.startsWith('/live_chat')
    ? '<yt-live-chat-text-input-field-renderer><div contenteditable="true" id="input">Tes</div></yt-live-chat-text-input-field-renderer>'
    : '<div data-e2e="comment-input"><textarea></textarea></div>');
});
async function main() {
  fs.cpSync(__dirname, ext, {recursive:true});
  if (!live) {
    await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
    const host = 'http://127.0.0.1:' + server.address().port;
    const manifest = require(path.join(ext,'manifest.json'));
    manifest.content_scripts[0].matches = ['http://127.0.0.1/*'];
    fs.writeFileSync(path.join(ext,'manifest.json'), JSON.stringify(manifest));
    const worker = path.join(ext,'worker.js');
    fs.writeFileSync(worker,fs.readFileSync(worker,'utf8').replaceAll(/https:\/\/www\.(youtube|tiktok)\.com/g,host));
    const inspect = path.join(ext,'inspect.js');
    fs.writeFileSync(inspect,fs.readFileSync(inspect,'utf8').replace("location.hostname === 'www.youtube.com'", "location.pathname === '/live_chat'"));
  }
  const browser = spawn(process.env.CSL_CHROME || 'C:/Program Files/Google/Chrome/Application/chrome.exe',
    ['--headless','--user-data-dir='+path.join(temp,'profile'),'--disable-background-networking','--no-first-run',
     '--remote-debugging-pipe','--enable-unsafe-extension-debugging','about:blank'],
    {stdio:['ignore','ignore','ignore','pipe','pipe'],windowsHide:true});
  const jobs = new Map();
  let buffer = '', seq = 0;
  browser.stdio[4].setEncoding('utf8').on('data',data=>{
    const packets = (buffer+data).split('\0');
    buffer = packets.pop();
    for (const packet of packets) {
      const msg=JSON.parse(packet);
      if (jobs.has(msg.id)) {
        jobs.get(msg.id)(msg);
        jobs.delete(msg.id);
      }
    }
  });
  function call(method,params={},sessionId) {
    return new Promise((resolve,reject)=>{
      const id=++seq;
      const timer=setTimeout(()=>reject(Error(method+' timeout')),18000);
      jobs.set(id,msg=>{
        clearTimeout(timer);
        if(msg.error) reject(Error(msg.error.message));
        else resolve(msg.result);
      });
      browser.stdio[3].write(JSON.stringify({id,method,params,sessionId})+'\0');
    });
  }
  async function sample(label) {
    const {processInfo}=await call('SystemInfo.getProcessInfo');
    const ids=processInfo.map(p=>Number(p.id)).join(',');
    const bytes=execFileSync('pwsh',['-NoProfile','-Command',
      '(Get-Process -Id '+ids+' -ErrorAction SilentlyContinue | Measure-Object WorkingSet64 -Sum).Sum'],{encoding:'utf8',windowsHide:true});
    const targets=(await call('Target.getTargets')).targetInfos;
    const offscreen=targets.some(t=>t.url.endsWith('/frame.html'));
    console.log(label,(Number(bytes)/1048576).toFixed(1),'MiB',processInfo.length,'proses', {offscreen});
    return offscreen;
  }
  try {
    const {id}=await call('Extensions.loadUnpacked',{path:ext});
    const {targetId}=await call('Target.createTarget',{url:'chrome-extension://'+id+'/probe.html'});
    const {sessionId}=await call('Target.attachToTarget',{targetId,flatten:true});
    await pause(1250);
    assert.equal(await sample('Awal'),false);
    for (const [platform,target] of [['youtube','jfKfPfyJRdk'],['tiktok','@tiktok']]) {
      const expression = 'chrome.runtime.sendMessage('+JSON.stringify({type:'probe',platform,target})+')';
      const response=await call('Runtime.evaluate',{expression,awaitPromise:true,returnByValue:true},sessionId);
      if(response.exceptionDetails) throw Error(response.exceptionDetails.exception.description);
      console.log(platform,response.result.value);
      assert.equal(await sample(platform),true);
      if(!live) assert.equal(response.result.value.ready,true);
    }
    await pause(17000);
    assert.equal(await sample('Idle'),false);
  } finally {
    await call('Browser.close').catch(()=>browser.kill());
  }
}
main().catch(e=>{console.error(e);process.exitCode=1}).finally(async()=>{
  server.close();
  await pause(1000);
  fs.rmSync(temp,{recursive:true,force:true,maxRetries:4});
});
