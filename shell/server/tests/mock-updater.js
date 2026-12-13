// Server GitHub lokal untuk build --features legacy-fixtures.
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const os = require('node:os');
const execFile = require('node:util').promisify(require('node:child_process').execFile);
const {releaseNotes, publicKey} = require('../../../scripts/sign-release.js');

const {privateKey} = crypto.generateKeyPairSync('ed25519');
const data = crypto.randomBytes(120 * 1024);
const sha = crypto.createHash('sha256').update(data).digest('hex');
const tag = 'v9998.1.0';
const name = 'ChatStream-Labs_' + tag.slice(1) + '_x64-setup.exe';
const signed = releaseNotes(name, sha, privateKey);
let crowded = false;
let body = signed;
let payload = data;
let base;
const server = http.createServer((req, res) => {
  if (req.url.startsWith('/repos/o/r/releases')) {
    const release = {tag_name:tag, body, assets:[{name,size:data.length,browser_download_url:base+'/setup.exe'}]};
    const newer = {...release,tag_name:'v9999.0.0',assets:[{...release.assets[0],name:'ChatStream-Labs_9999.0.0_x64-setup.exe'}]};
    if (!crowded) return res.end(JSON.stringify([{...newer,prerelease:true},{...newer,draft:true},release]));
    if(req.url.endsWith('/latest')) return res.end(JSON.stringify({...release,prerelease:false,draft:false}));
    return res.end(JSON.stringify([...Array(14).fill({...newer,prerelease:true}),{...newer,draft:true}]));
  }
  if (req.url === '/setup.exe') return res.end(payload);
  res.writeHead(404).end();
});
server.listen(0,'127.0.0.1', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(),'csl-sign-'));
  try {
    base = 'http://127.0.0.1:' + server.address().port;
    const env = {...process.env,CSL_GH_API:base,CSL_TEST_UPDATE_KEY:publicKey(privateKey)};
    async function run(...args) {
      const {stdout} = await execFile(process.argv[2],['updater',...args],{env,windowsHide:true});
      return JSON.parse(stdout.trim().split('\n').at(-1));
    }
    const approved = await run('check','o/r','1.2.0');
    assert.equal(approved.status,'available');
    assert.equal(approved.tag,tag);
    assert.equal(approved.sha256,sha);
    crowded = true;
    assert.equal((await run('check','o/r','1.2.0')).tag,tag);
    assert.equal((await run('check','o/r',tag)).status,'none');
    assert.equal((await run('check','a b/c','1.0.0')).status,'error');
    const file = path.join(dir,'setup.exe');
    assert.equal((await run('download','o/r',file,tag,sha)).status,'done');
    assert.deepEqual(fs.readFileSync(file),data);
    const bad = path.join(dir,'rejected.exe');
    async function reject(version=tag, hash=sha) {
      assert.equal((await run('download','o/r',bad,version,hash)).status,'error');
      assert.ok(!fs.existsSync(bad) && !fs.existsSync(bad+'.part'));
    }
    await reject('v9998.0.9');
    await reject(tag,'0'.repeat(64));
    payload = crypto.randomBytes(data.length);
    await reject();
    const forgedHash = crypto.createHash('sha256').update(payload).digest('hex');
    for (body of ['tanpa checksum','SHA-256: '+sha,signed.replace(sha,forgedHash),
      releaseNotes(name,sha,crypto.generateKeyPairSync('ed25519').privateKey),
      releaseNotes(name.replace('9998','9997'),sha,privateKey)]) {
      assert.equal((await run('check','o/r','1.2.0')).status,'error');
      await reject(tag,body.includes(forgedHash) ? forgedHash : sha);
    }
    console.log('Tes updater lulus: rilis bertanda tangan, pra-rilis, perubahan versi, checksum, berkas dan kunci.');
  } catch (error) {
    console.error(error);
    process.exitCode = 1;
  } finally {
    server.close();
    fs.rmSync(dir,{recursive:true,force:true});
  }
});
