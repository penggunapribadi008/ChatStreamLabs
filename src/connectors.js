// Konektor baca-chat YouTube dan TikTok (v15.4.2). Kode SAMA dipakai dua tempat:
//   1) src/conn-worker.js, di proses terpisah (utilityProcess): memuat pustaka + mengurai payload TIDAK lagi memblokir proses utama Electron
//      (dulu terasa sebagai buka aplikasi lama dan lag saat chat dock dibuka / digembok, lihat AGENTS.md bagian 6 jebakan 7 dan bagian 31);
//   2) src/server.js sebagai CADANGAN di proses utama, kalau proses terpisah tidak bisa jalan.
// Konektor tidak mengenal server: semua keluaran lewat objek `api`:
//   api.alive() = masih generasi yang berlaku?  api.status(platform,teks)  api.push(pesan)  api.viewers(platform,n)  api.like(n)  api.live(idVideoYouTube)
// startYT/startTT mengembalikan fungsi stop(), atau null kalau pustaka gagal dimuat (statusnya sudah dilaporkan lewat api.status).
const first=u=>{if(!u)return'';for(const k of['avatarThumb','avatarMedium','avatarLarge','profilePicture']){const i=u[k];if(i){const x=(i.urlList&&i.urlList[0])||(i.urls&&i.urls[0])||i.url;if(x)return x;}}return'';};

let likeBuf=new Map(),likeT=null,likeTot=new Map(),roomLikes=0; // roomLikes (v15.6.3) = total like seluruh live ini
// v15.5.3: selain name/others/n (dipakai chat, overlay, alert), pesan like membawa `list` = sampai 8 penyuka teratas di jendela 5 detik itu, tiap isi [nama, jumlah, TOTAL like orang itu sejak live ini].
//   Dock memakai daftar ini untuk notif di bawah "Total penonton" (1 nama saja, nama yang baru tampil dilewati). Total per orang direset tiap startTT (live baru).
function likeAdd(api,name,n){likeBuf.set(name,(likeBuf.get(name)||0)+n);likeTot.set(name,(likeTot.get(name)||0)+n);if(likeTot.size>5000)likeTot.delete(likeTot.keys().next().value);
  if(!likeT)likeT=setTimeout(()=>{likeT=null;const a=[...likeBuf].sort((x,y)=>y[1]-x[1]);likeBuf=new Map();if(!a.length)return;api.push({p:'tiktok',kind:'like',name:a[0][0],others:a.length-1,n:a.reduce((s,x)=>s+x[1],0),list:a.slice(0,8).map(([nm,c])=>[nm,c,likeTot.get(nm)||c])});},5000);}
// v1.0.2: gambar YouTube (Super Sticker, emblem member, emoji kustom channel) ikut dibawa ke chat, seperti gambar gift TikTok. Alamat dari YouTube kadang berawalan "//" (tanpa https:); hanya https yang diterima.
const yImg=o=>{let u=String((o&&(o.url||(o.thumbnail&&o.thumbnail.url)))||'');if(u.startsWith('//'))u='https:'+u;return /^https:\/\//.test(u)?u:undefined;};
// teks pesan + posisi emoji kustom ([mulai,akhir,url] dalam hitungan karakter, format yang sama dengan emote Twitch/Kick: fillText di app.js)
function yMsg(c){let t='';const emo=[];for(const x of (c.message||[])){const s=String(x.text||x.emojiText||x.alt||''),u=(x&&x.isCustomEmoji)?yImg(x):undefined,a=Array.from(t).length;t+=s;if(u&&s)emo.push([a,a+Array.from(s).length,u]);}return{t,emo:emo.length?emo:undefined};}
// v1.1.15: pencarian live YouTube yang lebih tahan banting.
//   Masalah lama: pustaka youtube-chat mengambil halaman YouTube sebagai "axios" polos (tanpa User-Agent browser, bahasa, cookie persetujuan) dan hanya mengerti @handle / ID channel / ID video.
//   Akibatnya kadang tersambung kadang tidak (YouTube kadang menjawab halaman lain), channel tanpa username (hanya ID UC...) dan nama tampilan channel tidak terbaca.
//   Sekarang: (1) semua permintaan ke www.youtube.com (termasuk milik pustaka) memakai header browser; (2) ID live dicari sendiri dengan beberapa cara, hasilnya diberikan ke pustaka sebagai {liveId};
//   (3) nama channel (mis. "Mori Calliope Ch. hololive") dicari lewat pencarian YouTube dan hanya dipakai kalau judul channel PERSIS sama (supaya tidak nyasar ke channel orang lain);
//   (4) error sesaat saat chat berjalan tidak lagi langsung memutus sambungan.
const YUA='Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36';
let ytAx;
function ytHttp(){
  if(ytAx!==undefined)return ytAx;
  try{ytAx=require('axios');}catch{ytAx=null;return ytAx;}
  try{ytAx.interceptors.request.use(c=>{try{if(/^https:\/\/www\.youtube\.com\//.test(String(c.url||''))){const h=c.headers,set=(k,v)=>{if(h&&typeof h.set==='function')h.set(k,v,false);else if(h&&!h[k])h[k]=v;};set('User-Agent',YUA);set('Accept-Language','en-US,en;q=0.9');set('Cookie','CONSENT=YES+1; SOCS=CAI');}}catch{}return c;});}catch{}
  return ytAx;
}
const yEnc=encodeURIComponent,yNorm=x=>String(x||'').normalize('NFKC').toLowerCase().replace(/\s+/g,' ').trim();
// ID video live dari isi halaman .../live atau /watch. Hanya menolak kalau ADA tanda jelas bukan live (tayang ulang / belum mulai); tanda "live" yang hilang dari markup YouTube tidak boleh membuat gagal.
function ytLiveId(h){
  h=String(h||'');
  const m=h.match(/<link\s+rel=["']canonical["']\s+href=["']https:\/\/www\.youtube\.com\/watch\?v=([\w-]{11})["']/i)||h.match(/<meta\s+property=["']og:url["']\s+content=["']https:\/\/www\.youtube\.com\/watch\?v=([\w-]{11})["']/i)||h.match(/"videoDetails":\{"videoId":"([\w-]{11})"/);
  if(!m)return null;
  if(/["']isReplay["']\s*:\s*true/.test(h)||/["']isLiveNow["']\s*:\s*false/.test(h)||/["']isUpcoming["']\s*:\s*true/.test(h))return null;
  return m[1];
}
// daftar channel dari halaman hasil pencarian: [{id,title,handle}]
function ytChannels(h){
  const out=[],m=String(h||'').match(/var ytInitialData\s*=\s*(\{[\s\S]+?\});\s*<\/script>/)||String(h||'').match(/ytInitialData["']?\]?\s*=\s*(\{[\s\S]+?\});\s*<\/script>/);
  if(!m)return out;let j;try{j=JSON.parse(m[1]);}catch{return out;}
  const txt=t=>t?(t.simpleText||(t.runs||[]).map(r=>r.text).join('')):'';
  const walk=(o,d)=>{if(!o||typeof o!=='object'||d>14)return;
    if(o.channelRenderer&&o.channelRenderer.channelId){const c=o.channelRenderer,be=c.navigationEndpoint&&c.navigationEndpoint.browseEndpoint;out.push({id:c.channelId,title:txt(c.title),handle:(be&&be.canonicalBaseUrl)||''});return;}
    for(const k in o)walk(o[k],d+1);};
  walk(j,0);return out;
}
async function ytSearchChannel(get,q){
  const r=await get('https://www.youtube.com/results?search_query='+yEnc(q)+'&sp=EgIQAg%253D%253D');
  if(r.status!==200)return{err:'pencarian YouTube menjawab '+r.status};
  const L=ytChannels(r.data),n=yNorm(q),hq=n.startsWith('@')?n:'@'+n.replace(/\s/g,'');
  const hit=L.filter(c=>yNorm(c.title)===n||yNorm(decodeURIComponent((c.handle||'').replace(/^\//,'')))===hq);
  if(hit.length===1)return{id:hit[0].id};
  if(hit.length>1)return{err:'nama channel kembar ('+hit.length+' channel), pakai ID channel UC... dari URL'};
  return{err:L.length?'channel tidak ketemu dengan nama persis "'+q+'", pakai link atau ID channel (UC...)':'channel tidak ketemu: "'+q+'" (pencarian kosong), pakai link atau ID channel (UC...)'};
}
// target: {liveId}|{channelId}|{handle[,alt]}|{legacy}|{name}. Hasil: {id} (video live) | {err,soft?,hard?}. memo.cid = ID channel yang sudah ditemukan lewat nama (tidak dicari ulang tiap percobaan).
async function ytFind(t,memo,note){
  if(t.liveId)return{id:t.liveId};
  const H=ytHttp();if(!H)return{err:'modul axios tidak tersedia'};
  const get=url=>H.get(url,{timeout:15000,responseType:'text',transformResponse:[x=>x],validateStatus:()=>true,maxRedirects:5});
  let path=memo.cid?'/channel/'+memo.cid:t.channelId?'/channel/'+t.channelId:t.handle?'/@'+yEnc(String(t.handle).replace(/^@/,'')):t.legacy?'/'+t.legacy.split('/').map(yEnc).join('/'):'';
  if(path){
    const r=await get('https://www.youtube.com'+path+'/live');
    if(r.status===404){if(!(t.alt||t.name)||memo.cid)return{err:'channel tidak ketemu, cek username / link / ID channel',hard:true};path='';}
    else if(r.status>=400)return{err:'YouTube menjawab '+r.status};
    else{
      const h=String(r.data||'');
      if(/consent\.youtube\.com/.test(String((r.request&&r.request.res&&r.request.res.responseUrl)||''))||/action=["']https:\/\/consent\.youtube\.com/.test(h))return{err:'YouTube minta persetujuan cookie dulu (coba buka youtube.com di browser)'};
      const id=ytLiveId(h);if(id)return{id};
      if(note&&!memo.noted){memo.noted=true;note('youtube: halaman '+path+'/live terbuka tapi tidak ada live ('+h.length+' karakter)');}
      return{err:'belum live (offline)',soft:true};
    }
  }
  const q=t.name||t.alt,f=await ytSearchChannel(get,q);
  if(f.err)return{err:f.err,hard:true};
  memo.cid=f.id;if(note)note('youtube: nama "'+q+'" -> channel '+f.id);
  return ytFind(t,memo,note);
}
function startYT(t,api){
  let LiveChat;try{({LiveChat}=require('youtube-chat'));}catch(e){api.status('youtube','modul gagal dimuat: '+String(e&&e.message||e).split('\n')[0]);return null;}
  ytHttp(); // pasang header browser sebelum pustaka dipakai
  let stopped=false,cur=null;const memo={};
  const attempt=async()=>{
    if(stopped||!api.alive())return;
    let dead=false,started=false,errs=[],lc=null;
    const retry=(msg,ms)=>{if(dead)return;dead=true;try{lc&&lc.stop()}catch{}if(stopped||!api.alive())return;ms=ms||15000;api.status('youtube',msg+' - coba lagi '+Math.round(ms/1000)+' detik');setTimeout(attempt,ms);};
    cur=()=>{dead=true;try{lc&&lc.stop()}catch{}};
    api.status('youtube','menyambung...');
    let f;try{f=await ytFind(t,memo,api.note);}catch(e){f={err:'gagal: '+String(e&&e.message||e).split('\n')[0]};}
    if(stopped||!api.alive()||dead)return;
    if(f.err)return retry(f.err,f.hard?60000:15000);
    try{lc=new LiveChat({liveId:f.id});}catch(e){return retry('gagal: '+(e&&e.message||e));}
    lc.on('start',id=>{started=true;if(id)api.live(id);api.status('youtube','terhubung');});
    lc.on('chat',c=>api.push({p:'youtube',member:!!c.isMembership,newMember:!!(c.isMembership&&!c.superchat&&!(c.message||[]).some(x=>String(x.text||x.emojiText||x.alt||'').trim())),sticker:!!(c.superchat&&c.superchat.sticker),stk:yImg(c.superchat&&c.superchat.sticker),mbd:yImg(c.author&&c.author.badge&&c.author.badge.thumbnail),emo:yMsg(c).emo,sc:c.superchat?{amount:String(c.superchat.amount||''),color:/^#?[0-9a-f]{6}$/i.test(c.superchat.color||'')?('#'+String(c.superchat.color).replace('#','')):'#ffca28'}:undefined,name:c.author.name,avatar:(c.author.thumbnail&&c.author.thumbnail.url)||'',mod:!!c.isModerator,owner:!!c.isOwner,text:yMsg(c).t||((c.superchat&&c.superchat.sticker)?'[Super Sticker]':'')}));
    // v1.1.15: sebelum "start" satu error = gagal. Sesudah tersambung, error sesaat (sinyal putus 1-2 detik) diabaikan; baru dianggap putus kalau 6 error dalam 20 detik (mis. live sudah berakhir).
    lc.on('error',e=>{const msg='gagal: '+(e&&e.message||e);if(!started)return retry(msg);const n=Date.now();errs=errs.filter(x=>n-x<20000);errs.push(n);if(errs.length>=6)retry(msg+' (berulang)');});
    lc.on('end',()=>retry('live berakhir/terputus'));
    lc.start().then(ok=>{if(!ok)retry('live tidak ditemukan (sudah mulai?)');}).catch(e=>retry('gagal: '+(e&&e.message||e)));
  };attempt();
  return ()=>{stopped=true;if(cur)cur();};
}
function startTT(user,api){
  likeTot=new Map();likeBuf=new Map();roomLikes=0; // v15.6.6: likeBuf live sebelumnya ikut dibuang. v15.5.3: total like per orang dihitung ulang untuk tiap live; v15.6.3: total like seluruh live juga
  let lib;try{lib=require('tiktok-live-connector');}catch(e){api.status('tiktok','modul gagal dimuat: '+String(e&&e.message||e).split('\n')[0]);return null;}
  let stopped=false,cur=null,fails=0; // v1.1.17: fails = gagal beruntun, jeda coba lagi 15 -> 30 -> 60 detik (dulu tetap 15; terlalu sering bisa memicu batas dari TikTok); reset saat tersambung
  const {TikTokLiveConnection,WebcastEvent,ControlEvent}=lib;
  const attempt=()=>{
    if(stopped||!api.alive())return;
    const c=new TikTokLiveConnection(user,{});let dead=false;
    // v15.6.5: total like harus SAMA dengan angka di live TikTok (yang sudah berjalan berjam-jam), bukan mulai dari 0.
    //   Sumber angka asli hanya dua: (1) field totalLikeCount di tiap event like, (2) info room TikTok (saat tersambung dan diperiksa berkala).
    //   Sebelum angka asli didapat, angka TIDAK ditampilkan (tetap "-") dan like yang masuk tidak dijumlahkan dari 0 lagi.
    //   Nama field info room beda antar versi, jadi dicari di beberapa tempat (kedalaman terbatas, cabang pemilik/hadiah/dll dilewati) dan diambil yang terbesar.
    let lpoll=null,lfail=0,lnone=0,synced=false,noTot=false;const stopPoll=()=>{if(lpoll){clearInterval(lpoll);lpoll=null;}};
    const numOf=v=>{if(typeof v==='object'&&v&&typeof v.toNumber==='function'){try{v=v.toNumber();}catch{return null;}}if(v&&typeof v==='object'&&typeof v.low==='number'&&typeof v.high==='number')v=v.high*4294967296+(v.low>>>0);if(typeof v!=='number'&&typeof v!=='string'&&typeof v!=='bigint')return null;if(v==='')return null;const n=Number(v);return Number.isFinite(n)&&n>=0?n:null;};
    const LKEY=/^(total_?)?likes?(_?(count|cnt|num|total))?$/i,LSKIP=/^(owner|user|author|anchor|host|gift|battle|link|cover|avatar|badge|fans|rank|top_?viewer|room_?auth)/i;
    const findLikes=(o,d)=>{if(!o||typeof o!=='object'||d>4||(Array.isArray(o)&&o.length>20))return null;let best=null;
      for(const k of Object.keys(o)){const v=o[k];let n=null;if(LKEY.test(k))n=numOf(v);else if(v&&typeof v==='object'&&!LSKIP.test(k))n=findLikes(v,d+1);if(n!=null&&(best==null||n>best))best=n;}return best;};
    const likesOf=r=>{if(!r||typeof r!=='object')return null;return findLikes(r.data&&typeof r.data==='object'?r.data:r,0);};
    const setLk=(n,src)=>{if(n==null||n<=0)return false; // v15.6.6: angka 0 dari info room bukan angka asli: jangan jadi titik awal (penyebab total like mulai dari 0 lalu hanya bertambah dari like yang masuk)
      if(!synced){synced=true;roomLikes=Math.max(roomLikes,n);if(api.note)api.note('likes: sumber='+src+', total di live='+roomLikes);if(api.likes)api.likes('tiktok',roomLikes);return true;}
      if(n>roomLikes){roomLikes=n;if(api.likes)api.likes('tiktok',roomLikes);}return true;};
    const takeLikes=r=>{const n=likesOf(r);if(n!=null){lnone=0;return setLk(n,'info room');}
      if(++lnone===3&&api.note){try{const d=r&&r.data&&typeof r.data==='object'?r.data:r||{};api.note('likes: info room TikTok tidak memuat jumlah like; field data = '+Object.keys(d).slice(0,40).join(',')+(d.stats&&typeof d.stats==='object'?' | stats = '+Object.keys(d.stats).slice(0,40).join(','):''));}catch{}}return false;};
    const pollOnce=()=>{if(dead||stopped||!api.alive()){stopPoll();return;}Promise.resolve().then(()=>c.fetchRoomInfo()).then(r=>{lfail=0;takeLikes(r);}).catch(e=>{if(lfail===0&&api.note)api.note('likes: fetchRoomInfo gagal: '+String(e&&e.message||e).slice(0,200));if(++lfail>=3)stopPoll();});};
    const startPoll=()=>{stopPoll();if(typeof c.fetchRoomInfo!=='function')return;lpoll=setInterval(pollOnce,45000);if(lpoll.unref)lpoll.unref();if(!synced){const t=setTimeout(pollOnce,3000);if(t.unref)t.unref();}};
    const retry=msg=>{if(dead)return;dead=true;stopPoll();try{c.disconnect()}catch{}if(stopped||!api.alive())return;api.viewers('tiktok',null);const d=Math.min(60000,15000*Math.pow(2,Math.min(fails++,2)));api.status('tiktok',msg+' - coba lagi '+Math.round(d/1000)+' detik');setTimeout(attempt,d);};
    cur=()=>{dead=true;stopPoll();try{c.disconnect()}catch{}};
    c.on(WebcastEvent.CHAT,d=>{const u=d.user||{};api.push({p:'tiktok',name:u.nickname||u.displayId||u.uniqueId||'?',avatar:first(u),mod:!!(u.isModerator||u.isModeratorOfAnchor||(u.userAttr&&u.userAttr.isAdmin)),text:String(d.content??d.comment??'')});});
    // Semua handler aktivitas dibungkus safe(): bentuk payload bisa beda antar versi, dan tidak boleh sampai menjatuhkan aplikasi.
    const E=WebcastEvent||{},safe=f=>(...a)=>{try{f(...a);}catch(e){console.log('[tiktok] '+(e&&e.message||e));}},nm=u=>(u&&(u.nickname||u.displayId||u.uniqueId))||'?';
    c.on(E.MEMBER||'member',safe(d=>api.push({p:'tiktok',kind:'join',name:nm(d.user)})));
    c.on(E.FOLLOW||'follow',safe(d=>api.push({p:'tiktok',kind:'follow',name:nm(d.user)})));
    // v15.3.3: "posting ulang" (repost). Pengenalan berdasarkan teks displayType/label pada payload share/social (TEBAKAN, belum diuji dengan live TikTok sungguhan). Event yang sama dari dua jalur tidak dihitung dua kali.
    const rp=d=>/repost|re-?share/i.test([d&&d.displayType,d&&d.label,d&&d.action,d&&d.common&&d.common.displayText&&d.common.displayText.key].filter(x=>typeof x==='string').join(' ')),rpAt=new Map(),repost=d=>{const n=nm(d.user),t=Date.now();if(t-(rpAt.get(n)||0)<3000)return;rpAt.set(n,t);api.push({p:'tiktok',kind:'repost',name:n});};
    c.on(E.SHARE||'share',safe(d=>{if(rp(d))repost(d);else api.push({p:'tiktok',kind:'share',name:nm(d.user)});}));
    c.on(E.SOCIAL||'social',safe(d=>{if(rp(d))repost(d);}));
    c.on(E.SUBSCRIBE||'subscribe',safe(d=>api.push({p:'tiktok',kind:'sub',name:nm(d.user)})));
    c.on(E.GIFT||'gift',safe(d=>{
      const gd=d.giftDetails||d.gift||{},type=gd.giftType!=null?gd.giftType:d.giftType;
      if(type===1&&!d.repeatEnd)return; // streak masih berjalan: tunggu event akhir supaya tidak terhitung berkali-kali
      const n=Number(d.repeatCount)||1,dia=Number(gd.diamondCount!=null?gd.diamondCount:d.diamondCount)||0;
      const gi=gd.giftImage||gd.image||d.giftImage||{},img=gd.giftPictureUrl||d.giftPictureUrl||gi.giftPictureUrl||(gi.urlList&&gi.urlList[0])||(gd.icon&&gd.icon.urlList&&gd.icon.urlList[0])||'';
      api.push({p:'tiktok',kind:'gift',name:nm(d.user),gift:String(gd.giftName||gd.name||d.giftName||'hadiah'),n,coins:dia*n,img:/^https?:\/\//.test(img)?img:undefined});}));
    // like datang bertubi-tubi: dihitung semua untuk statistik, tapi ditampilkan sebagai satu baris per 5 detik
    // v15.6.5: totalLikeCount = total like seluruh live menurut TikTok, dipakai apa adanya begitu ada (angka asli, bukan mulai dari 0).
    //   Kalau event tidak membawanya: sesudah angka asli pernah didapat (info room) like yang masuk ditambahkan ke angka itu; sebelum itu tidak ada yang ditampilkan.
    c.on(E.LIKE||'like',safe(d=>{const n=Number(d.likeCount)||1;api.like(n);likeAdd(api,nm(d.user),n);
      const tc=[d.totalLikeCount,d.total,d.totalLikes].map(numOf).find(x=>x!=null&&x>0); // v15.6.6: nama field total dicoba beberapa, angka berbentuk Long {low,high} ikut terbaca
      if(tc==null&&!noTot){noTot=true;if(api.note)api.note('likes: event like tanpa total; field = '+Object.keys(d).slice(0,40).join(','));}
      if(tc!=null&&tc>0){if(!synced&&api.note)api.note('likes: sumber=event like (totalLikeCount), total di live='+tc);synced=true;if(tc>roomLikes){roomLikes=tc;if(api.likes)api.likes('tiktok',roomLikes);}}
      else{roomLikes+=n;if(api.likes)api.likes('tiktok',roomLikes);}})); // v15.6.6: like yang masuk selalu dihitung dan tampil; begitu angka asli didapat (event/info room), angka langsung melompat ke angka asli (setLk memakai yang terbesar)
    c.on(E.ROOM_USER||'roomUser',safe(d=>{
      // hanya penonton yang sedang menonton (viewerCount/total); popularity & totalUser bersifat kumulatif, sengaja tidak dipakai
      const a=[d.viewerCount,d.total].map(x=>x==null?NaN:Number(x)).filter(x=>Number.isFinite(x)&&x>=0);
      const n=a.find(x=>x>0);if(n!==undefined)api.viewers('tiktok',n);else if(a.length)api.viewers('tiktok',0);}));
    c.on(ControlEvent.DISCONNECTED,()=>retry('terputus'));
    api.status('tiktok','menyambung...');
    c.connect().then(st=>{fails=0;api.status('tiktok','terhubung');if(api.likes&&!synced)api.likes('tiktok',roomLikes); // v15.6.6: setelah pindah live, total like tampil (0 dulu) dan melompat ke angka asli begitu didapat, tidak tertahan "-"
      try{takeLikes((st&&st.roomInfo)||c.roomInfo);}catch{}startPoll();}).catch(e=>retry('gagal: '+(e&&e.message||e)));
  };attempt();
  return ()=>{stopped=true;if(cur)cur();};
}
module.exports={startYT,startTT,ytFind,ytLiveId,ytChannels};
