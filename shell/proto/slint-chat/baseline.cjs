const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const root = path.resolve(__dirname, '../../..');
const rows = require('./replay.json').rows;
const emote = 'data:image/svg+xml;base64,' + fs.readFileSync(path.join(__dirname, 'emote.svg')).toString('base64');

// Umpan lokal untuk membandingkan renderer. Halaman memakai app.js dan CSS Dock dari build yang sama.
function play(rows, emote) {
  const imageSrc = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src');
  Object.defineProperty(HTMLImageElement.prototype, 'src', {
    ...imageSrc, set(url) { imageSrc.set.call(this, url === 'https://fixture.invalid/emote' ? emote : url); }
  });
  window.EventSource = class {
    constructor() {
      const emit = (type, data) => this.onmessage({data: JSON.stringify({type, data})});
      let step = 0, likes = 0;
      setTimeout(() => {
        emit('init', {settings:{dock:{},overlay:{},global:{}},cfg:{enabled:{youtube:true,tiktok:true,twitch:false,kick:false}},status:{},history:[],likes:{tiktok:0}});
        const tick = () => {
          if (step === 0) emit('cmd', {name:'clear'});
          const r = rows[step];
          if (r) {
            const text = r.message + (r.emote ? ' :uji:' : '');
            emit('msg', {p:r.youtube?'youtube':'tiktok',name:r.author,text,mod:r.badge==='MOD',member:r.badge==='MEMBER',
              emo:r.emote?[[text.length-5,text.length,'https://fixture.invalid/emote']]:[], t:Date.now()});
          }
          emit('likes',{tiktok:likes+=4});
          step=(step+1)%(rows.length+2);
        };
        tick();
        setInterval(tick,1200);
      },0);
    }
  };
}

const html=fs.readFileSync(path.join(root,'shell/app/index.html'),'utf8')
  .replace(/<!-- admin-views:start -->[\s\S]*?<!-- admin-views:end -->/,'')
  .replace('<head>',()=>'<head><script>('+play.toString()+')('+JSON.stringify(rows)+','+JSON.stringify(emote)+')</script>');
const server=http.createServer((req,res)=>{
  const pathname=new URL(req.url,'http://localhost').pathname;
  if(pathname==='/'){res.setHeader('Content-Type','text/html; charset=utf-8');res.end(html);}
  else if(['/yt.png','/tt.png','/tw.png','/kick.png','/icon.png'].includes(pathname)){
    res.setHeader('Content-Type','image/png');res.end(fs.readFileSync(path.join(root,'assets',pathname.slice(1))));
  }else{res.writeHead(404);res.end();}
});
server.listen(0,'127.0.0.1',()=>console.log('http://127.0.0.1:'+server.address().port+'/?view=dock'));
