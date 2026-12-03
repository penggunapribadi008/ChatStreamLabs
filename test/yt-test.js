// Tes v1.1.15: pembacaan isian YouTube (ytTarget) dan pencarian live (ytFind) tanpa internet (axios dipalsukan lewat adapter).
//   node test/yt-test.js
const fs=require('fs'),path=require('path'),assert=require('assert');
let n=0;const ok=(c,m)=>{n++;if(!c){console.error('GAGAL: '+m);process.exit(1);}};
const S=fs.readFileSync(path.join(__dirname,'../src/server.js'),'utf8');
const a=S.indexOf('function ytTarget(s)'),b=S.indexOf('function ttTarget(s)');
const ytTarget=new Function(S.slice(a,b)+';return ytTarget;')();
const same=(i,o,m)=>{try{assert.deepStrictEqual(ytTarget(i),o);n++;}catch(e){console.error('GAGAL ytTarget('+JSON.stringify(i)+') = '+JSON.stringify(ytTarget(i))+', seharusnya '+JSON.stringify(o)+' ('+(m||'')+')');process.exit(1);}};
const CID='UCL_qhgtOy0dy1Agp8vkySQg';
same('@MoriCalliope',{handle:'@MoriCalliope'});
same('https://www.youtube.com/@MoriCalliope',{handle:'@MoriCalliope'});
same('https://www.youtube.com/@MoriCalliope/streams',{handle:'@MoriCalliope'});
same('https://www.youtube.com/channel/'+CID,{channelId:CID},'link channel tanpa username');
same('youtube.com/channel/'+CID+'/live',{channelId:CID});
same('https://www.youtube.com/channel/'+CID+'/videos?view=2',{channelId:CID});
same(CID,{channelId:CID},'ID channel saja (yang di URL)');
same('  '+CID+'  ',{channelId:CID});
same('https://www.youtube.com/watch?v=dQw4w9WgXcQ',{liveId:'dQw4w9WgXcQ'});
same('https://youtu.be/dQw4w9WgXcQ?t=5',{liveId:'dQw4w9WgXcQ'});
same('https://www.youtube.com/live/dQw4w9WgXcQ',{liveId:'dQw4w9WgXcQ'});
same('https://www.youtube.com/c/NamaLama',{legacy:'c/NamaLama'});
same('https://www.youtube.com/user/NamaLama/live',{legacy:'user/NamaLama'});
same('https://www.youtube.com/@%E5%90%8D%E5%89%8D',{handle:'@名前'},'handle unicode dari URL');
same('namakamu',{handle:'@namakamu',alt:'namakamu'},'kata biasa: handle dulu, lalu dicari sebagai nama');
same('Mori Calliope Ch. hololive',{name:'Mori Calliope Ch. hololive'},'nama tampilan dengan spasi');
same('',null);same('https://example.com/abc',null);
const hand=ytTarget('@MoriCalliope');ok(hand.handle==='@MoriCalliope','handle');

let ax;try{ax=require('axios');}catch{console.log('axios tidak terpasang: tes ytFind dilewati ('+n+' cek lulus)');process.exit(0);}
const C=require('../src/connectors.js');
const live='<html><head><link rel="canonical" href="https://www.youtube.com/watch?v=abcdefghijk"></head><body>"isLiveNow":true</body></html>';
const replay='<link rel="canonical" href="https://www.youtube.com/watch?v=abcdefghijk">"isReplay":true';
const offline='<html><link rel="canonical" href="https://www.youtube.com/channel/'+CID+'"></html>';
ok(C.ytLiveId(live)==='abcdefghijk','canonical live');
ok(C.ytLiveId(replay)===null,'tayang ulang ditolak');
ok(C.ytLiveId('<link rel="canonical" href="https://www.youtube.com/watch?v=abcdefghijk">"isUpcoming":true')===null,'belum mulai ditolak');
ok(C.ytLiveId(offline)===null,'channel offline');
ok(C.ytLiveId('"videoDetails":{"videoId":"abcdefghijk","title":"x"}')==='abcdefghijk','cadangan videoDetails');
const search=t=>'<script>var ytInitialData = '+JSON.stringify({contents:{a:[{channelRenderer:{channelId:CID,title:{simpleText:t},navigationEndpoint:{browseEndpoint:{canonicalBaseUrl:'/@MoriCalliope'}}}},{channelRenderer:{channelId:'UCxxxxxxxxxxxxxxxxxxxxxx',title:{simpleText:'Mori Calliope Fanclub'},navigationEndpoint:{browseEndpoint:{canonicalBaseUrl:'/@fans'}}}}]}})+';</script>';
ok(C.ytChannels(search('Mori Calliope Ch. hololive')).length===2,'daftar channel dari hasil pencarian');
let seen=[],routes={};
ax.defaults.adapter=async cfg=>{const u=String(cfg.url);seen.push({u,h:cfg.headers});const r=routes[u];const st=r?r.status:404;return{status:st,statusText:'',headers:{},config:cfg,data:r?r.data:'',request:{}};};
const R=(u,status,data)=>{routes['https://www.youtube.com'+u]={status,data};};
const run=async()=>{
  // 1. header browser ikut terpasang untuk youtube.com
  R('/channel/'+CID+'/live',200,live);
  let f=await C.ytFind({channelId:CID},{});
  ok(f.id==='abcdefghijk','channelId live -> id video');
  const h=seen[0].h;const g=k=>typeof h.get==='function'?h.get(k):h[k];
  ok(/Chrome/.test(g('User-Agent')||''),'User-Agent browser terpasang');ok(/en-US/.test(g('Accept-Language')||''),'Accept-Language terpasang');ok(/CONSENT/.test(g('Cookie')||''),'cookie persetujuan terpasang');
  // 2. handle live, handle offline, handle tidak ada
  R('/@live/live',200,live);R('/@off/live',200,offline);
  ok((await C.ytFind({handle:'@live'},{})).id==='abcdefghijk','handle live');
  f=await C.ytFind({handle:'@off'},{});ok(f.soft&&/belum live/.test(f.err),'handle offline = belum live (soft)');
  f=await C.ytFind({handle:'@tidakada'},{});ok(f.hard&&/tidak ketemu/.test(f.err),'handle tidak ada = pesan jelas (hard)');
  // 3. kata biasa tidak ada sebagai handle -> dicari sebagai nama (judul persis)
  const SQ=q=>'/results?search_query='+encodeURIComponent(q)+'&sp=EgIQAg%253D%253D';
  R(SQ('Mori Calliope Ch. hololive'),200,search('Mori Calliope Ch. hololive'));
  let memo={};f=await C.ytFind({name:'Mori Calliope Ch. hololive'},memo);ok(f.id==='abcdefghijk'&&memo.cid===CID,'nama persis -> channel -> live');
  // memo dipakai lagi: tidak mencari ulang
  seen=[];f=await C.ytFind({name:'Mori Calliope Ch. hololive'},memo);ok(!seen.some(x=>/results/.test(x.u)),'ID channel hasil pencarian diingat');
  // 4. nama tidak persis -> TIDAK menebak
  R(SQ('Mori Cal'),200,search('Mori Calliope Ch. hololive'));
  f=await C.ytFind({name:'Mori Cal'},{});ok(f.hard&&/tidak ketemu/.test(f.err)&&!f.id,'nama tidak persis ditolak, tidak menebak channel lain');
  // ...tapi nama yang sama dengan @handle channel (cocok persis) diterima
  R(SQ('Mori Calliope'),200,search('Mori Calliope Ch. hololive'));
  f=await C.ytFind({name:'Mori Calliope'},{});ok(f.id==='abcdefghijk','nama yang persis sama dengan @handle diterima');
  // 5. dua channel judul sama -> tidak menebak
  R(SQ('Kembar'),200,search('Kembar').replace('Mori Calliope Fanclub','Kembar'));
  f=await C.ytFind({name:'Kembar'},{});ok(f.hard&&/kembar/.test(f.err),'judul kembar ditolak');
  // 6. halaman persetujuan cookie
  R('/@consent/live',200,'<form action="https://consent.youtube.com/save">');
  f=await C.ytFind({handle:'@consent'},{});ok(/persetujuan/.test(f.err),'halaman consent dikenali');
  // 7. kata biasa: handle 404 lalu cari sebagai nama
  R(SQ('namakamu'),200,search('namakamu'));
  f=await C.ytFind({handle:'@namakamu',alt:'namakamu'},{});ok(f.id==='abcdefghijk','kata biasa: handle 404 -> dicari sebagai nama -> live ditemukan');
  R(SQ('zzzzz'),200,search('Mori Calliope Ch. hololive'));
  f=await C.ytFind({handle:'@zzzzz',alt:'zzzzz'},{});ok(f.hard&&/tidak ketemu/.test(f.err),'kata biasa yang tidak ada di mana pun: pesan jelas');
  console.log('yt-test: '+n+' cek lulus');
};
run().catch(e=>{console.error(e);process.exit(1);});
