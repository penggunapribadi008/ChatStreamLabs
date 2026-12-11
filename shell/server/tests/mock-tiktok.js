// Menguji konektor TikTok (Rust) terhadap server TikTok + Euler PALSU lokal. Pesan dienkode dengan pustaka JS asli (tiktok-live-proto), jadi bentuk bingkai nyata.
//   WS_PATH=<node_modules> node shell/server/tests/mock-tiktok.js <path csl-server>        (jalankan dari akar repo setelah npm ci)
const {spawn}=require('child_process'),fs=require('fs'),os=require('os'),path=require('path'),http=require('http'),zlib=require('zlib');
const WS=require(path.join(process.env.WS_PATH||path.join(__dirname,'../../../node_modules'),'ws'));
let sessionHeaders={};
const bin=process.argv[2];process.on('uncaughtException',e=>{if(!/ECONNRESET|socket hang up/.test(String(e&&e.code||e)))throw e;});
let fails=0;const ck=(c,m)=>{if(!c){console.log('GAGAL:',m);fails++;}else console.log('ok:',m);};
const {fieldsOf}=require('../tools/pb-fields.js');
(async()=>{
const P=await import('tiktok-live-proto/v3');
const defaults=M=>{const o={};for(const f of fieldsOf(M)){switch(f.kind){case 'str':o[f.name]='';break;case 'bytes':o[f.name]=new Uint8Array();break;case 'bool':o[f.name]=false;break;case 'int':o[f.name]=0;break;case 'i64str':o[f.name]='0';break;case 'repmsg':case 'repstr':case 'repnum':o[f.name]=[];break;case 'map':o[f.name]={};break;case '?':o[f.name]=/Buffer\.from\(reader\.bytes/.test(f.type||'')?new Uint8Array():undefined;break;}}return o;};
const full=(M,p)=>{const o=defaults(M),fs_=fieldsOf(M);for(const [k,v] of Object.entries(p||{})){const f=fs_.find(x=>x.name===k);if(f&&f.kind==='msg')o[k]=full(f.type,v);else if(f&&f.kind==='repmsg')o[k]=v.map(x=>full(f.type,x));else o[k]=v;}return o;};
const enc=(M,p)=>Buffer.from(P[M].encode(full(M,p)).finish());
const user=(n,x={})=>({nickname:n,displayId:'id_'+n,avatarThumb:{urlList:['https://p16/'+n+'.jpg']},...x});
const msg=(method,M,p)=>({method,payload:enc(M,p),msgId:'1',msgType:0,offset:'0',isHistory:false,sampleFlag:0});
const fetchResult=(o)=>enc('ProtoMessageFetchResult',o);
const frame=(o)=>Buffer.from(P.WebcastPushFrame.encode({seqId:'0',logId:'0',payloadEncoding:'pb',payloadType:'msg',payload:Buffer.from([]),service:'0',method:'0',headers:[],...o}).finish());
// ---- server palsu
const seen={euler:[],ws:[],cookie:null,wsurl:null};
const web=http.createServer((q,r)=>{
  if(/^\/@someuser\/live/.test(q.url))return r.end('<html><script id="SIGI_STATE" type="application/json">'+JSON.stringify({LiveRoom:{liveRoomUserInfo:{user:{roomId:'7777'},liveRoom:{status:2}}}})+'</script></html>');
  if(/^\/webcast\/room\/info\//.test(q.url)){seen.info=q.url;r.setHeader('content-type','application/json');return r.end(JSON.stringify({data:{status:2,title:'t',stats:{like_count:5000},owner:{like_count:99999}}}));}
  r.statusCode=404;r.end();}).listen(0);
const wss=new WS.Server({port:0,perMessageDeflate:false});
let ackSeen=null,hbSeen=0,enterSeen=null;
wss.on('connection',(s,req)=>{seen.wsurl=req.url;seen.cookie=req.headers.cookie;seen.ua=req.headers['user-agent'];
  s.on('message',m=>{const f=P.WebcastPushFrame.decode(new Uint8Array(m));const t=f.payloadType;
    if(t==='im_enter_room'){enterSeen=P.WebcastImEnterRoomMessage.decode(f.payload);
      const body={messages:[
        msg('WebcastChatMessage','WebcastChatMessage',{user:user('Budi',{userAttr:{isAdmin:true}}),content:'Halo dunia'}),
        msg('WebcastMemberMessage','WebcastMemberMessage',{user:user('Rizky')}),
        msg('WebcastLikeMessage','WebcastLikeMessage',{user:user('Dewi'),count:7,total:'12345'}),
        msg('WebcastRoomUserSeqMessage','WebcastRoomUserSeqMessage',{total:'321'}),
        msg('WebcastGiftMessage','WebcastGiftMessage',{user:user('Sinta'),giftId:'1',repeatCount:2,repeatEnd:1,gift:{name:'Rose',diamondCount:1,image:{urlList:['https://p16/rose.png']}}}),
        msg('WebcastSocialMessage','WebcastSocialMessage',{user:user('Andi'),common:{displayText:{key:'pm_main_follow_message_viewer_2'}}}),
        msg('WebcastSocialMessage','WebcastSocialMessage',{user:user('Rina'),common:{displayText:{key:'pm_mt_guidance_share'}}}),
        msg('WebcastSocialMessage','WebcastSocialMessage',{user:user('Reno'),common:{displayText:{key:'pm_mt_guidance_share_repost'}}}),
        msg('WebcastSubNotifyMessage','WebcastSubNotifyMessage',{user:user('Sub')}),
        {method:'WebcastUnknownThing',payload:Buffer.from([1,2,3]),msgId:'2',msgType:0,offset:'0',isHistory:false,sampleFlag:0}
      ],cursor:'C2',internalExt:'ext=2',needAck:true};
      s.send(frame({logId:'55',payload:zlib.gzipSync(fetchResult(body))}));}
    else if(t==='ack'){ackSeen={logId:String(f.logId),payload:Buffer.from(f.payload).toString()};
      // setelah ack, kirim kontrol "stream berakhir" (dilepas lewat tombol uji: ditunda supaya heartbeat sempat terlihat)
      setTimeout(()=>{s.send(frame({logId:'56',payload:fetchResult({messages:[msg('WebcastControlMessage','WebcastControlMessage',{action:3})],cursor:'C3',internalExt:'ext=3',needAck:false})}));},11500);}
    else if(t==='hb')hbSeen++;});});
const euler=http.createServer((q,r)=>{seen.euler.push(q.url+' | '+q.headers['user-agent']+' | '+q.headers.accept);
  if(/^\/webcast\/rooms\/7777\/connect/.test(q.url)){
    const body=fetchResult({messages:[msg('WebcastChatMessage','WebcastChatMessage',{user:user('Awal'),content:'pesan awal'})],cursor:'C1',internalExt:'ext=1',pushServer:'ws://127.0.0.1:'+wss.address().port+'/push',routeParams:{room_id:'7777',extra:'yes',kosong:''},needAck:false});
    r.setHeader('x-set-tt-cookie','ttwid=abc123; Path=/; Domain=.tiktok.com');r.setHeader('x-room-id','7777');return r.end(body);}
  r.statusCode=404;r.end('{}');}).listen(0);
// ---- aplikasi
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'mt-')),data=path.join(dir,'data'),app=path.join(dir,'app');fs.mkdirSync(data);fs.mkdirSync(app);fs.writeFileSync(path.join(app,'index.html'),'<head></head>');
const PORT=4340;fs.writeFileSync(path.join(data,'config.json'),JSON.stringify({port:PORT,youtube:'',tiktok:'@someuser',twitch:'',kick:'',kickRoom:''}));
const env={...process.env,CG_DATA:data,CSL_APP_DIR:app,CSL_TEST_TT_WEB:'http://127.0.0.1:'+web.address().port,CSL_TEST_TT_WEBCAST:'http://127.0.0.1:'+web.address().port,CSL_TEST_EULER:'http://127.0.0.1:'+euler.address().port};
const p=spawn(bin,[],{stdio:['pipe','pipe','pipe'],env});let err='';p.stderr.on('data',d=>err+=d);let rr;const ready=new Promise(r=>rr=r);let buf='';
p.stdout.on('data',d=>{buf+=d;let i;while((i=buf.indexOf('\n'))>=0){const l=buf.slice(0,i);buf=buf.slice(i+1);try{if(JSON.parse(l).t==='ready')rr();}catch{}}});
await ready;
const dashboard=await (await fetch('http://127.0.0.1:'+PORT+'/?view=dashboard')).text();
const session=dashboard.match(/name="csl-session" content="([0-9a-f]+)"/);
if(session) sessionHeaders={'X-CSL-Session':session[1]};
const events=[];const sseReq=http.get({host:'127.0.0.1',port:PORT,path:'/events'},rs=>{let b='';rs.on('data',d=>{b+=d;let i;while((i=b.indexOf('\n\n'))>=0){const f=b.slice(0,i);b=b.slice(i+2);if(f.startsWith('data: '))events.push(JSON.parse(f.slice(6)));}});});
sseReq.on('error',()=>{}); // server dimatikan di akhir tes: putus koneksi (ECONNRESET di Windows) bukan kegagalan
await new Promise(r=>setTimeout(r,300));
const post=(pth,b)=>new Promise(res=>{const s=JSON.stringify(b),r=http.request({host:'127.0.0.1',port:PORT,path:pth,method:'POST',headers:{...sessionHeaders,'Content-Type':'application/json','Content-Length':Buffer.byteLength(s)}},x=>{x.resume();x.on('end',res);});r.on('error',()=>res());r.write(s);r.end();});
await post('/ready',{});await post('/connect',{youtube:'',tiktok:'@someuser',twitch:'',kick:'',kickRoom:''});
await new Promise(r=>setTimeout(r,6500));
const msgs=()=>events.filter(e=>e.type==='msg').map(e=>e.data).filter(m=>m.p==='tiktok');
const stat=()=>[...events].reverse().find(e=>e.type==='status').data.tiktok;
ck(stat()==='terhubung','status terhubung ('+stat()+')');
ck(seen.euler.some(u=>/client=ttlive-node/.test(u)&&/client_enter=true/.test(u)&&/platform=web/.test(u)&&/user_agent=Mozilla/.test(u)&&/application\/protobuf,application\/json/.test(u)),'permintaan tanda tangan ke Euler: '+(seen.euler[0]||'').slice(0,160));
ck(/room_id=7777/.test(seen.info||'')&&/aid=1988/.test(seen.info||'')&&/device_id=\d{19}/.test(seen.info||''),'info room memakai params klien');
ck(seen.wsurl&&/room_id=7777/.test(seen.wsurl)&&/cursor=C1/.test(seen.wsurl)&&/internal_ext=ext%3D1/.test(seen.wsurl)&&/extra=yes/.test(seen.wsurl)&&!/kosong=/.test(seen.wsurl)&&/compress=gzip/.test(seen.wsurl)&&/version_code=270000$/.test(seen.wsurl),'URL WebSocket: '+(seen.wsurl||'').slice(0,200));
ck(/ttwid=abc123/.test(seen.cookie||'')&&!/tt-target-idc/.test(seen.cookie||''),'cookie WS = cookie dari sign server, tanpa sesi ('+seen.cookie+')');
ck(enterSeen&&String(enterSeen.roomId)==='7777'&&enterSeen.identity==='audience'&&String(enterSeen.liveId)==='12','im_enter_room: '+JSON.stringify(enterSeen&&{room:String(enterSeen.roomId),id:enterSeen.identity}));
ck(ackSeen&&ackSeen.logId==='55'&&ackSeen.payload==='ext=2','ack dikirim untuk logId 55 dengan internalExt: '+JSON.stringify(ackSeen));
const M=msgs();const by=f=>M.find(f);
ck(by(m=>m.text==='pesan awal'&&m.name==='Awal'),'pesan awal dari sign server diproses');
const c=by(m=>m.text==='Halo dunia');ck(c&&c.name==='Budi'&&c.mod===true&&c.avatar==='https://p16/Budi.jpg','chat: '+JSON.stringify(c&&[c.name,c.mod,c.avatar]));
ck(by(m=>m.kind==='join'&&m.name==='Rizky'),'member -> join');
ck(by(m=>m.kind==='follow'&&m.name==='Andi'),'social follow');
ck(by(m=>m.kind==='share'&&m.name==='Rina'),'social share');
ck(by(m=>m.kind==='repost'&&m.name==='Reno')&&!by(m=>m.kind==='share'&&m.name==='Reno'),'social repost (bukan share)');
const g=by(m=>m.kind==='gift');ck(g&&g.name==='Sinta'&&g.gift==='Rose'&&g.n===2&&g.coins===2&&g.img==='https://p16/rose.png','hadiah: '+JSON.stringify(g));
ck(!by(m=>m.name==='Sub'),'subNotify tidak menghasilkan event (sama seperti aplikasi sebelumnya)');
const vw=[...events].reverse().find(e=>e.type==='viewers');ck(vw&&vw.data.tiktok===321,'penonton 321 dari total ('+JSON.stringify(vw&&vw.data)+')');
const lk=[...events].reverse().find(e=>e.type==='likes');ck(lk&&lk.data.tiktok===12345,'total like dari event like (12345): '+JSON.stringify(lk&&lk.data));
await new Promise(r=>setTimeout(r,5200));
const lm=msgs().find(m=>m.kind==='like');ck(lm&&lm.name==='Dewi'&&lm.n===1&&lm.others===0&&JSON.stringify(lm.list)==='[["Dewi",1,1]]','like digabung per 5 dtk: '+JSON.stringify(lm&&[lm.name,lm.n,lm.list]));
await new Promise(r=>setTimeout(r,2000));
ck(hbSeen>=1,'heartbeat dikirim tiap 10 dtk ('+hbSeen+')');
await new Promise(r=>setTimeout(r,2500));
ck(/terputus - coba lagi 15 detik/.test(stat()),'stream berakhir -> terputus, coba lagi 15 dtk ('+stat()+')');
const st=fs.readFileSync(path.join(data,'log.txt'),'utf8');ck(/likes: sumber=/.test(st),'catatan sumber like ditulis ke log.txt');
p.stdin.write(JSON.stringify({t:'quit'})+'\n');await new Promise(r=>setTimeout(r,300));
console.log(fails?fails+' tes gagal':'semua tes TikTok lulus');if(fails)console.log(err.split('\n').slice(-12).join('\n'));process.exit(fails?1:0);
})().catch(e=>{console.error(e);process.exit(1);});
