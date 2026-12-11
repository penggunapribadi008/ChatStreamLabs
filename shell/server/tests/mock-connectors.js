// Menguji konektor YouTube / Twitch / Kick pada server Rust dengan server PALSU lokal (tanpa internet).
//   WS_PATH=<folder node_modules berisi ws> node shell/server/tests/mock-connectors.js <path csl-server>
// Bentuk data meniru balasan asli masing-masing layanan.
const {spawn}=require('child_process'),fs=require('fs'),os=require('os'),path=require('path'),http=require('http');
const WS=require(path.join(process.env.WS_PATH||'/tmp/nm/node_modules','ws'));
let sessionHeaders={};
const bin=process.argv[2];
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'mc-')),data=path.join(dir,'data'),app=path.join(dir,'app');fs.mkdirSync(data);fs.mkdirSync(app);
fs.writeFileSync(path.join(app,'index.html'),'<head></head>');
const PORT=4320;
fs.writeFileSync(path.join(data,'config.json'),JSON.stringify({port:PORT,youtube:'@tester',tiktok:'',twitch:'Gamer_X',kick:'kick_fan',kickRoom:''}));
process.on('uncaughtException',e=>{if(!/ECONNRESET|socket hang up/.test(String(e&&e.code||e)))throw e;});
let fails=0;const ck=(c,m)=>{if(!c){console.log('GAGAL:',m);fails++;}else console.log('ok:',m);};
// ---- YouTube palsu
let polls=0;
const emoji=(id)=>({emoji:{emojiId:id,isCustomEmoji:true,shortcuts:[':wow:'],image:{thumbnails:[{url:'//yt3.ggpht.com/emo1'},{url:'//yt3.ggpht.com/emo2'}]}}});
const act=(r)=>({addChatItemAction:{item:r}});
const base={id:'x',authorExternalChannelId:'UC1',authorPhoto:{thumbnails:[{url:'https://p/1'},{url:'https://p/2'}]},timestampUsec:'1700000000000000'};
const chatBody=()=>({continuationContents:{liveChatContinuation:{continuations:[{timedContinuationData:{continuation:'NEXT'+(++polls),timeoutMs:5000}}],actions:[
  act({liveChatTextMessageRenderer:{...base,authorName:{simpleText:'Budi'},message:{runs:[{text:'halo '},emoji('e1'),{text:' dunia'}]},authorBadges:[{liveChatAuthorBadgeRenderer:{icon:{iconType:'MODERATOR'},tooltip:'Moderator'}}]}}),
  act({liveChatPaidMessageRenderer:{...base,authorName:{simpleText:'Sinta'},message:{runs:[{text:'makasih'}]},purchaseAmountText:{simpleText:'Rp50.000'},bodyBackgroundColor:4294953512}}),
  act({liveChatPaidStickerRenderer:{...base,authorName:{simpleText:'Dina'},purchaseAmountText:{simpleText:'$5.00'},sticker:{thumbnails:[{url:'//stk/1'}],accessibility:{accessibilityData:{label:'stiker'}}},backgroundColor:4278190335}}),
  act({liveChatMembershipItemRenderer:{...base,authorName:{simpleText:'Gita'},headerSubtext:{simpleText:'Welcome'},authorBadges:[{liveChatAuthorBadgeRenderer:{customThumbnail:{thumbnails:[{url:'//mb/1'},{url:'//mb/2'}]},tooltip:'Member (1 bulan)'}}]}}),
  {removeChatItemAction:{}}
]}}});
const yt=http.createServer((q,r)=>{let b='';q.on('data',d=>b+=d);q.on('end',()=>{
  const u=q.url;
  if(q.method==='GET'&&/^\/@tester\/live/.test(u))return r.end('<html><link rel="canonical" href="https://www.youtube.com/watch?v=ABCDEFGHIJK"><script>var x={"isLiveNow":true}</script></html>');
  if(q.method==='GET'&&/^\/watch\?v=ABCDEFGHIJK/.test(u))return r.end('<html><link rel="canonical" href="https://www.youtube.com/watch?v=ABCDEFGHIJK">"INNERTUBE_API_KEY":"KEY123","clientVersion":"2.2025.1.1","continuation":"START"</html>');
  if(q.method==='POST'&&/get_live_chat\?key=KEY123/.test(u))return r.setHeader('content-type','application/json'),r.end(JSON.stringify(chatBody()));
  if(q.method==='POST'&&/updated_metadata/.test(u))return r.end(JSON.stringify({actions:[{updateViewershipAction:{viewCount:{videoViewCountRenderer:{viewCount:{simpleText:'1.234 orang menonton'}}}}}]}));
  r.statusCode=404;r.end();});}).listen(0);
// ---- Kick palsu (API + Pusher)
const kapi=http.createServer((q,r)=>{if(/\/api\/v2\/channels\/kick-fan$/.test(q.url)){r.setHeader('content-type','application/json');return r.end(JSON.stringify({id:55,chatroom:{id:77},livestream:{viewer_count:12}}));}r.statusCode=404;r.end();}).listen(0);
const kws=new WS.Server({port:0});const ksub=[];
kws.on('connection',s=>{s.send(JSON.stringify({event:'pusher:connection_established',data:'{}'}));
  s.on('message',m=>{const j=JSON.parse(m);if(j.event==='pusher:subscribe'){ksub.push(j.data.channel);if(/^chatrooms\./.test(j.data.channel)){s.send(JSON.stringify({event:'pusher_internal:subscription_succeeded',channel:j.data.channel,data:'{}'}));
    setTimeout(()=>s.send(JSON.stringify({event:'App\\Events\\ChatMessageEvent',channel:j.data.channel,data:JSON.stringify({content:'halo [emote:1:KEKW]',sender:{username:'fans',identity:{badges:[{type:'moderator'}]}}})})),100);}}});});
// ---- Twitch palsu
const tws=new WS.Server({port:0});const tgot=[];
tws.on('connection',s=>{s.on('message',m=>{const l=String(m);tgot.push(l);if(l.startsWith('JOIN')){
  s.send(':justinfan1!justinfan1@justinfan1.tmi.twitch.tv JOIN #gamer_x\r\n');
  s.send('PING :tmi.twitch.tv\r\n');
  s.send('@badges=subscriber/1;display-name=Gamer;emotes=25:0-4 :g!g@g.tmi.twitch.tv PRIVMSG #gamer_x :Kappa mantap\r\n');}});});
const env={...process.env,CG_DATA:data,CSL_APP_DIR:app,CSL_TEST_YT:'http://127.0.0.1:'+yt.address().port,CSL_TEST_KICK_API:'http://127.0.0.1:'+kapi.address().port,CSL_TEST_KICK_WS:'ws://127.0.0.1:'+kws.address().port,CSL_TEST_TW_WS:'ws://127.0.0.1:'+tws.address().port};
const p=spawn(bin,[],{stdio:['pipe','pipe','pipe'],env});let err='';p.stderr.on('data',d=>err+=d);
const hooks=[];let buf='',rr;const ready=new Promise(r=>rr=r);
p.stdout.on('data',d=>{buf+=d;let i;while((i=buf.indexOf('\n'))>=0){const l=buf.slice(0,i);buf=buf.slice(i+1);try{const m=JSON.parse(l);if(m.t==='ready')rr();else hooks.push(m);}catch{}}});
const post=(pth,b)=>new Promise(res=>{const s=JSON.stringify(b),r=http.request({host:'127.0.0.1',port:PORT,path:pth,method:'POST',headers:{...sessionHeaders,'Content-Type':'application/json','Content-Length':Buffer.byteLength(s)}},x=>{x.resume();x.on('end',res);});r.on('error',()=>res());r.write(s);r.end();});
const events=[];
(async()=>{await ready;
const dashboard=await (await fetch('http://127.0.0.1:'+PORT+'/?view=dashboard')).text();
const session=dashboard.match(/name="csl-session" content="([0-9a-f]+)"/);
if(session) sessionHeaders={'X-CSL-Session':session[1]};
  const sseReq=http.get({host:'127.0.0.1',port:PORT,path:'/events'},rs=>{let b='';rs.on('data',d=>{b+=d;let i;while((i=b.indexOf('\n\n'))>=0){const f=b.slice(0,i);b=b.slice(i+2);if(f.startsWith('data: '))events.push(JSON.parse(f.slice(6)));}});});
sseReq.on('error',()=>{}); // server dimatikan di akhir tes: putus koneksi (ECONNRESET di Windows) bukan kegagalan
  await new Promise(r=>setTimeout(r,300));
  await post('/connect',{youtube:'@tester',tiktok:'',twitch:'Gamer_X',kick:'kick_fan',kickRoom:''});
  await new Promise(r=>setTimeout(r,6000));
  const msgs=events.filter(e=>e.type==='msg').map(e=>e.data);
  const st=[...events].reverse().find(e=>e.type==='status');
  ck(st&&st.data.youtube==='terhubung','YouTube terhubung ('+(st&&st.data.youtube)+')');
  ck(st&&st.data.twitch==='terhubung','Twitch terhubung ('+(st&&st.data.twitch)+')');
  ck(st&&st.data.kick==='terhubung','Kick terhubung ('+(st&&st.data.kick)+')');
  const y=msgs.filter(m=>m.p==='youtube');
  const b=y.find(m=>m.name==='Budi'),s=y.find(m=>m.name==='Sinta'),d=y.find(m=>m.name==='Dina'),g=y.find(m=>m.name==='Gita');
  ck(b&&b.text==='halo :wow: dunia'&&b.mod===true&&JSON.stringify(b.emo)==='[[5,10,"https://yt3.ggpht.com/emo1"]]','YouTube: teks + emoji kustom + moderator '+JSON.stringify(b&&[b.text,b.emo,b.mod]));
  ck(s&&s.sc&&s.sc.amount==='Rp50.000'&&s.sc.color==='#ffca28','YouTube: super chat '+JSON.stringify(s&&s.sc));
  ck(d&&d.sticker===true&&d.stk==='https://stk/1'&&d.text==='[Super Sticker]'&&d.sc.color==='#0000ff'&&d.sc.amount==='$5.00','YouTube: super sticker '+JSON.stringify(d&&[d.stk,d.text,d.sc]));
  ck(g&&g.member===true&&g.newMember===true&&g.mbd==='https://mb/2','YouTube: member baru '+JSON.stringify(g&&[g.member,g.newMember,g.mbd]));
  ck(y.length>=4&&polls>=2,'YouTube: polling berjalan, pesan unik per putaran ('+polls+' putaran)');
  const t=msgs.find(m=>m.p==='twitch'&&m.name==='Gamer');
  ck(t&&t.text==='Kappa mantap'&&t.member===true&&t.emo&&t.emo[0][2].includes('/25/'),'Twitch: PRIVMSG '+JSON.stringify(t&&[t.text,t.member,t.emo]));
  ck(tgot.some(l=>/^NICK justinfan\d+$/.test(l))&&tgot.includes('JOIN #gamer_x')&&tgot.includes('PASS SCHMOOPIIE'),'Twitch: login anonim + JOIN '+JSON.stringify(tgot));
  const k=msgs.find(m=>m.p==='kick');
  ck(k&&k.name==='fans'&&k.text==='halo KEKW'&&k.mod===true&&k.emo[0][2]==='https://files.kick.com/emotes/1/fullsize','Kick: chat + emote '+JSON.stringify(k));
  ck(ksub.includes('chatrooms.77.v2')&&ksub.includes('channel.55')&&ksub.includes('channel_55'),'Kick: subscribe '+JSON.stringify(ksub));
  const vw=[...events].reverse().find(e=>e.type==='viewers');
  ck(vw&&vw.data.youtube===1234,'YouTube: penonton '+JSON.stringify(vw&&vw.data));
  const kc=path.join(data,'kick-cache.json');ck(fs.existsSync(kc)&&JSON.parse(fs.readFileSync(kc,'utf8'))['kick-fan'].room===77,'Kick: ID chatroom disimpan');
  await post('/disconnect',{});await new Promise(r=>setTimeout(r,300));
  const st2=[...events].reverse().find(e=>e.type==='status');ck(st2&&st2.data.youtube==='terputus'&&st2.data.twitch==='terputus','Disconnect: semua terputus '+JSON.stringify(st2&&st2.data));
  p.stdin.write(JSON.stringify({t:'quit'})+'\n');await new Promise(r=>setTimeout(r,300));
  console.log(fails?fails+' tes gagal':'semua tes konektor lulus');if(fails)console.log(err.split('\n').slice(-15).join('\n'));process.exit(fails?1:0);
})();
