// Membuat tests/fixtures/tt.json: pesan protobuf TikTok yang DIENKODE oleh pustaka JS asli (tiktok-live-proto) beserta hasil dekode pustaka itu.
// Tes Rust (cargo test) harus menghasilkan dekode yang sama (untuk field yang dipakai) dan bingkai keluar (heartbeat/enter/ack) yang sama byte-per-byte.
// Jalankan dari akar repo setelah `npm ci`:  node shell/server/tools/gen-tt-fixtures.js
const fs=require('fs'),path=require('path');const {fieldsOf}=require('./pb-fields.js');const ALLOW=require('./tt-allow.js');
const hex=u8=>Buffer.from(u8).toString('hex');
(async()=>{
const P=await import('tiktok-live-proto/v3');
// saring hasil dekode pustaka: hanya field yang diizinkan (rekursif)
const norm=(v)=>typeof v==='bigint'?v.toString():(v&&v.type==='Buffer')?Buffer.from(v.data).toString('base64'):v;
function filt(msg,obj){const names=ALLOW[msg];if(!names)return obj;const fs_=fieldsOf(msg);const o={};
  for(const n of names){const f=fs_.find(x=>x.name===n);let v=obj[n];if(v===undefined)continue;
    if(f.kind==='msg')o[n]=filt(f.type,v);
    else if(f.kind==='repmsg')o[n]=v.map(x=>filt(f.type,x));
    else if(f.kind==='bytes'||(f.kind==='?'&&/Buffer\.from\(reader\.bytes/.test(f.type||'')))o[n]=Buffer.from(v).toString('base64');
    else if(f.kind==='map')o[n]={...v};
    else o[n]=norm(v);}
  return o;}
// pustaka tidak punya fromPartial: lengkapi objek dengan nilai bawaan (dekode buffer kosong), rekursif untuk pesan bersarang
function defaults(M){const o={};for(const f of fieldsOf(M)){switch(f.kind){case 'str':o[f.name]='';break;case 'bytes':o[f.name]=new Uint8Array();break;case 'bool':o[f.name]=false;break;case 'int':o[f.name]=0;break;
  case 'i64str':o[f.name]='0';break;case 'repmsg':case 'repstr':case 'repnum':o[f.name]=[];break;case 'map':o[f.name]={};break;case '?':o[f.name]=/Buffer\.from\(reader\.bytes/.test(f.type||'')?new Uint8Array():undefined;break;default:break;}}return o;}
function full(M,partial){const o=defaults(M);const fs_=fieldsOf(M);
  for(const [k,v] of Object.entries(partial||{})){const f=fs_.find(x=>x.name===k);
    if(f&&f.kind==='msg')o[k]=full(f.type,v);else if(f&&f.kind==='repmsg')o[k]=v.map(x=>full(f.type,x));else o[k]=v;}
  return o;}
const mk=full;
const cases=[];
const add=(M,partial)=>{const bin=P[M].encode(mk(M,partial)).finish();const dec=P[M].decode(bin);cases.push({msg:M,hex:hex(bin),expect:JSON.parse(JSON.stringify(filt(M,dec),(k,v)=>typeof v==='bigint'?v.toString():v))});};
const user=(n,extra={})=>({nickname:n,displayId:'id_'+n,avatarThumb:{urlList:['https://p16/'+n+'.jpg','https://p19/x.jpg']},userAttr:{isAdmin:false},...extra});
add('WebcastChatMessage',{user:user('Budi'),content:'halo dunia \u{1F600}'});
add('WebcastChatMessage',{user:user('Mod',{userAttr:{isAdmin:true}}),content:''});
add('WebcastChatMessage',{content:'tanpa user'});
add('WebcastMemberMessage',{user:user('Rizky')});
add('WebcastSocialMessage',{user:user('Dewi'),common:{displayText:{key:'pm_main_follow_message_viewer_2'}},action:'1'});
add('WebcastSocialMessage',{user:user('Andi'),common:{displayText:{key:'pm_mt_guidance_share'}},action:'3'});
add('WebcastSocialMessage',{user:user('Rina'),common:{displayText:{key:'pm_mt_repost'}}});
add('WebcastGiftMessage',{user:user('Sinta'),giftId:'5655',repeatCount:5,repeatEnd:1,gift:{name:'Rose',diamondCount:1,image:{urlList:['https://p16/rose.png']},icon:{urlList:['https://p16/icon.png']}}});
add('WebcastGiftMessage',{user:user('Lion'),giftId:'6',repeatCount:1,repeatEnd:0,gift:{name:'Lion',diamondCount:29999}});
add('WebcastLikeMessage',{user:user('Like'),count:15,total:'1234567890123'});
add('WebcastLikeMessage',{user:user('Like2'),count:1,total:'0'});
add('WebcastRoomUserSeqMessage',{total:'4321',popularity:'99',totalUser:'88'});
add('WebcastRoomUserSeqMessage',{});
add('WebcastControlMessage',{action:3});
add('WebcastControlMessage',{action:4});
const inner=P.WebcastChatMessage.encode(mk('WebcastChatMessage',{user:user('Budi'),content:'x'})).finish();
add('ProtoMessageFetchResult',{messages:[{method:'WebcastChatMessage',payload:inner},{method:'WebcastUnknown',payload:Buffer.from([1,2,3])}],cursor:'CUR123',internalExt:'ext=abc',needAck:true,pushServer:'wss://webcast-ws.tiktok.com/webcast/im/ws_proxy/ws_reuse_supplement/',routeParams:{room_id:'777',foo:'bar'},fetchInterval:'1000',now:'1700000000000',isFirst:true});
add('WebcastPushFrame',{logId:'987654321',payloadEncoding:'pb',payloadType:'msg',payload:Buffer.from([10,20,30,40])});
add('WebcastPushFrame',{logId:'0',payloadEncoding:'pb',payloadType:'msg',payload:Buffer.alloc(0)});
// bingkai keluar yang dibuat pustaka
const base=(o)=>P.WebcastPushFrame.encode({seqId:'0',logId:'0',payloadEncoding:'pb',payloadType:'msg',payload:Buffer.from([]),service:'0',method:'0',headers:[],...o}).finish();
const enc=[];
const hb=(room,seq)=>P.HeartBeatMessage.encode({roomId:room,sendPacketSeqId:String(seq)}).finish();
enc.push({kind:'heartbeat',room:'7512345678901234567',seq:3,hex:hex(base({payloadType:'hb',payload:Buffer.from(hb('7512345678901234567',3))}))});
const enter=(room,uid)=>P.WebcastImEnterRoomMessage.encode({roomId:room,roomTag:'',liveRegion:'',liveId:'12',identity:'audience',cursor:'',accountType:'0',enterUniqueId:uid,filterWelcomeMsg:'0',isAnchorContinueKeepMsg:false}).finish();
enc.push({kind:'enter',room:'7512345678901234567',uid:'4611686018427387905',hex:hex(base({payloadType:'im_enter_room',payload:Buffer.from(enter('7512345678901234567','4611686018427387905'))}))});
enc.push({kind:'ack',logId:'123456',ext:'ext=abc&x=1',hex:hex(base({logId:'123456',payloadType:'ack',payload:Buffer.from(new TextEncoder().encode('ext=abc&x=1'))}))});
enc.push({kind:'ack0',logId:'0',ext:'e',hex:hex(base({logId:'0',payloadType:'ack',payload:Buffer.from(new TextEncoder().encode('e'))}))});
enc.push({kind:'heartbeat',room:'7512345678901234567',seq:1,hex:hex(base({payloadType:'hb',payload:Buffer.from(hb('7512345678901234567',1))}))});
fs.mkdirSync(path.join(__dirname,'../tests/fixtures'),{recursive:true});
fs.writeFileSync(path.join(__dirname,'../tests/fixtures/tt.json'),JSON.stringify({cases,enc}));
console.log('tt.json:',cases.length,'kasus dekode,',enc.length,'kasus enkode');
})().catch(e=>{console.error(e);process.exit(1);});
