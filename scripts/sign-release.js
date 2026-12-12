// Jalankan lokal dari salinan tepercaya. Frasa sandi masuk lewat stdin.
const crypto = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

function publicKey(key) {
  const jwk = crypto.createPublicKey(key).export({format:'jwk'});
  if (jwk.crv !== 'Ed25519') throw Error('Kunci harus Ed25519.');
  return Buffer.from(jwk.x, 'base64url').toString('base64');
}

function releaseNotes(name, sha, key) {
  const match = /^ChatStream-Labs_(\d+\.\d+\.\d+)_x64-setup\.exe$/.exec(name);
  if (!match || !/^[a-f0-9]{64}$/.test(sha)) throw Error('Nama installer atau SHA-256 tidak valid.');
  const tag = 'v' + match[1];
  const payload = Buffer.from('ChatStream Labs Windows x64\n' + tag + '\n' + name + '\n' + sha + '\n');
  const signature = crypto.sign(null, payload, key).toString('base64');
  return 'ChatStream Labs ' + tag + '\n\nSHA-256: ' + sha + '\nCSL-Ed25519: ' + signature;
}

async function main() {
  const [action, file, installer] = process.argv.slice(2);
  if (!file || !['init','sign','public'].includes(action)) throw Error('Pilih init, public, atau sign serta lokasi kunci pribadi.');
  const absolute = path.resolve(file);
  const relative = path.relative(path.resolve(__dirname,'..'), absolute);
  if (!relative.startsWith('..' + path.sep) && !path.isAbsolute(relative)) {
    throw Error('Simpan kunci di luar folder proyek.');
  }
  const passphrase = fs.readFileSync(0, 'utf8').replace(/\r?\n$/, '');
  if (passphrase.length < 16) throw Error('Pakai frasa sandi minimal 16 karakter.');
  if (action === 'init') {
    const {privateKey} = crypto.generateKeyPairSync('ed25519');
    const pem = privateKey.export({type:'pkcs8',format:'pem',cipher:'aes-256-cbc',passphrase});
    fs.writeFileSync(absolute, pem, {flag:'wx',mode:0o600});
    console.log(publicKey(privateKey));
    return;
  }
  const key = crypto.createPrivateKey({key:fs.readFileSync(absolute),passphrase});
  if (action === 'public') return console.log(publicKey(key));
  if (publicKey(key) !== process.env.CSL_UPDATE_PUBLIC_KEY) throw Error('Kunci tidak cocok dengan CSL_UPDATE_PUBLIC_KEY.');
  const hash = crypto.createHash('sha256');
  for await (const block of fs.createReadStream(installer)) hash.update(block);
  console.log(releaseNotes(path.basename(installer), hash.digest('hex'), key));
}

module.exports = {publicKey, releaseNotes};
if (require.main === module) main().catch(error => {
  console.error(error.message);
  process.exitCode = 1;
});
