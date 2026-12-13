// Membangun folder build/ (bahan UI untuk cangkang Tauri; dipanggil scripts/build-tauri.js). Server + konektor sudah Rust (shell/server), jadi tidak ada bundel JS server lagi.
//   src/ui/{style.css,body.html,app.js} -> build/index.html   (satu berkas, dilayani server lokal)
//   src/ui/{ctl,galert}.html -> build/{ctl,galert}.html   (halaman mungil jendela tombol & jendela alert, v15.5.0)
//   assets/*.png + src/splash.html -> build/
const fs=require('fs'),path=require('path');
const root=path.join(__dirname,'..'),out=path.join(root,'build'),VER=require('./version').check(true),ui=f=>fs.readFileSync(path.join(root,'src/ui',f),'utf8').split('{{VERSION}}').join(VER); // {{VERSION}} = versi dari package.json (tidak boleh ditulis manual)
fs.rmSync(out,{recursive:true,force:true});fs.mkdirSync(out,{recursive:true});
fs.writeFileSync(path.join(out,'index.html'),
  '<!doctype html><html lang="id"><head><meta charset="utf-8"><title>ChatStream Labs</title>\n<style>'+ui('style.css')+ui('interaction.css')+'</style><style id="usercss"></style></head>\n'+ui('body.html')+'<script>\n'+ui('app.js').replace('/* mount-interactions */',()=>ui('interaction.js'))+'</script></body></html>\n');
for(const f of['ctl.html','galert.html'])fs.writeFileSync(path.join(out,f),ui(f)); // v15.5.0: halaman mungil untuk jendela tombol (ctl) dan jendela alert; dulu keduanya memuat index.html penuh (±190 KB) di proses tampilan sendiri
for(const f of['yt.png','tt.png','tw.png','kick.png','icon.png'])fs.copyFileSync(path.join(root,'assets',f),path.join(out,f));
fs.writeFileSync(path.join(out,'splash.html'),fs.readFileSync(path.join(root,'src/splash.html'),'utf8').split('{{VERSION}}').join(VER)); // versi di pojok kanan bawah splash (v15.3.3)
for(const f of['splash-bg.webp','splash-logo.png'])fs.copyFileSync(path.join(root,'assets',f),path.join(out,f));
console.log('build/ siap');
