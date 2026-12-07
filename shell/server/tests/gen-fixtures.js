// Membuat berkas pembanding dari kode JS LAMA (src/platforms.js dan src/stats.js). Jalankan dari akar repo: node shell/server/tests/gen-fixtures.js
// Tes Rust (cargo test) membandingkan keluaran port Rust dengan berkas ini, jadi perilaku yang sudah teruji tidak berubah diam-diam.
const fs=require('fs'),path=require('path'),os=require('os');
const root=path.join(__dirname,'..','..','..'),out=path.join(__dirname,'fixtures');
const P=require(path.join(root,'src/platforms.js'));
const clean=x=>JSON.parse(JSON.stringify(x===undefined?null:x));
// ---- platforms
const irc=[
 '@badges=broadcaster/1,subscriber/12;display-name=Gamer\\sJaya;emotes=25:0-4,6-10;first-msg=1;msg-id=highlighted-message :gj!gj@gj.tmi.twitch.tv PRIVMSG #chan :Kappa Kappa halo',
 '@badges=moderator/1;display-name=BudiBits;bits=150 :b!b@b.tmi.twitch.tv PRIVMSG #chan :Cheer100 Kappa50 mantap',
 '@badges=vip/1;bits=1234;display-name=Si :s!s@s PRIVMSG #chan :cheer1000 cheer234 ok  ',
 ':nick!nick@nick.tmi.twitch.tv PRIVMSG #chan :\u0001ACTION melambai\u0001',
 '@display-name=Joko;msg-id=resub;msg-param-sub-plan=1000;msg-param-cumulative-months=12 :tmi.twitch.tv USERNOTICE #chan :makasih bang!',
 '@display-name=Sari;msg-id=subgift;msg-param-recipient-display-name=Tono :tmi.twitch.tv USERNOTICE #chan',
 '@display-name=Sari;msg-id=subgift;msg-param-community-gift-id=99 :tmi.twitch.tv USERNOTICE #chan',
 '@display-name=Sari;msg-id=submysterygift;msg-param-mass-gift-count=5;msg-param-sub-plan=1000 :tmi.twitch.tv USERNOTICE #chan',
 '@msg-id=raid;msg-param-displayName=Besar;msg-param-viewerCount=120 :tmi.twitch.tv USERNOTICE #chan',
 '@display-name=Mod1;msg-id=announcement;msg-param-color=PRIMARY :tmi.twitch.tv USERNOTICE #chan :Giveaway jam 8',
 '@display-name=Baru;msg-id=ritual;msg-param-ritual-name=new_chatter :tmi.twitch.tv USERNOTICE #chan',
 ':tmi.twitch.tv JOIN #chan','PING :tmi.twitch.tv','@a=b\\:c\\sd :x!x@x PRIVMSG #c :emoji \ud83d\ude00 Kappa',
 '@emotes=25:6-10;display-name=E :e!e@e PRIVMSG #c :\ud83d\ude00 Kappa'
];
const kick=[
 ['App\\Events\\ChatMessageEvent',JSON.stringify({content:'halo [emote:37226:KEKW] dunia',sender:{username:'fans',identity:{badges:[{type:'moderator'},{type:'og'}]}}})],
 ['App\\Events\\ChatMessageEvent',{content:'objek langsung',sender:{username:'o'}}],
 ['App\\Events\\KicksGiftedEvent',JSON.stringify({message:'gg [emote:1:A]',sender:{username:'Putri'},gift:{amount:1500,name:'Rocket'}})],
 ['App\\Events\\GiftedSubscriptionsEvent',JSON.stringify({gifter_username:'Bayu',gifted_usernames:['a','b','c']})],
 ['App\\Events\\GiftedSubscriptionsEvent',JSON.stringify({gifter_username:'Bayu',gifted_count:4})],
 ['App\\Events\\SubscriptionEvent',JSON.stringify({username:'Wulan',months:3})],
 ['App\\Events\\StreamHostEvent',JSON.stringify({host_username:'Tono',number_viewers:80,optional_message:'ayo'})],
 ['App\\Events\\RewardRedeemedEvent',JSON.stringify({username:'Lia',reward_title:'Pilih lagu',user_input:'Dewa 19'})],
 ['App\\Events\\FollowersUpdated',JSON.stringify({username:'Andre',followed:true})],
 ['App\\Events\\FollowersUpdated',JSON.stringify({username:'Andre',followed:false})],
 ['App\\Events\\Lainnya','{}'],['App\\Events\\ChatMessageEvent','bukan json']
];
const fx={irc:irc.map(l=>({line:l,out:clean(P.twitchLine(l))})),kick:kick.map(([ev,d])=>({ev,data:d,out:clean(P.kickEvent(ev,d))}))};
fs.writeFileSync(path.join(out,'platforms.json'),JSON.stringify(fx));
// ---- stats
let T=1700000000000;const realNow=Date.now;Date.now=()=>T;
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'st-')),file=path.join(dir,'analytics.json');
const S=require(path.join(root,'src/stats.js'))(file);
const msgs=[
 {p:'youtube',name:'Budi',text:'mantap'},{p:'youtube',name:'Sinta',text:'makasih',sc:{amount:'Rp50.000',color:'#ffca28'}},
 {p:'youtube',name:'Dina',text:'',sc:{amount:'$5.00',color:'#fff'},sticker:true},{p:'youtube',name:'Eko',text:'x',sc:{amount:'\u20ac1,50',color:'#fff'}},
 {p:'youtube',name:'Fajar',text:'x',sc:{amount:'Rp1.234.567,89',color:'#fff'}},{p:'youtube',name:'Gita',text:'',member:true,newMember:true},{p:'youtube',name:'Hana',text:'hi',member:true},
 {p:'youtube',name:'Owner',text:'halo',owner:true},{p:'youtube',name:'Nightbot',text:'sub!',bot:true},
 {p:'tiktok',name:'dewi',text:'game apa?'},{p:'tiktok',name:'rizky',kind:'join'},{p:'tiktok',name:'Budi',kind:'gift',gift:'Rose',n:5,coins:5},{p:'tiktok',name:'Budi',kind:'gift',gift:'Lion',n:1,coins:29999},
 {p:'tiktok',name:'dewi',kind:'follow'},{p:'tiktok',name:'Andi',kind:'share'},{p:'tiktok',name:'Rina',kind:'sub'},{p:'tiktok',name:'Sinta',kind:'like',others:3,n:48},
 {p:'twitch',name:'gamer',text:'Kappa',member:true},{p:'twitch',name:'bits',text:'x',sc:{amount:'500 bits',color:'#9c3ee8',bits:500}},{p:'twitch',name:'Joko',kind:'sub',months:12},
 {p:'twitch',name:'Sari',kind:'gift',n:5},{p:'twitch',name:'Besar',kind:'raid',n:120},{p:'twitch',name:'Mod1',kind:'announce',text:'Giveaway mulai jam 8 malam!'},{p:'twitch',name:'Baru',kind:'first'},
 {p:'kick',name:'kf',text:'halo',mod:true},{p:'kick',name:'Putri',text:'',sc:{amount:'100 Kicks',color:'#53fc18',kicks:100}},{p:'kick',name:'Wulan',kind:'sub',months:3},
 {p:'kick',name:'Tono',kind:'raid',n:80},{p:'kick',name:'Lia',kind:'reward',title:'Pilih lagu'},{p:'kick',name:'Andre',kind:'follow'},{p:'kick',name:'Bayu',kind:'gift',n:3},{p:'kick',name:'tes',text:'x',test:true}
];
const script=[];
const op=(o)=>{script.push({at:T,...o});};
for(let i=0;i<90;i++){T+=15000;
  const v=[100+i,200+(i%7)*3,i%5===0?null:10+i,i%3===0?null:5];
  if(i>=60)v[0]=null; op({op:'tick',v});S.tick(...v);
  const m=msgs[i%msgs.length];op({op:'add',m});S.add(m);
  if(i%4===0){op({op:'like',n:i+1});S.like(i+1);}
  if(i===30){op({op:'end'});S.end();}
}
const viewers={youtube:150,tiktok:210,twitch:33,kick:null};
S.flush();
const first=S.get('cur',viewers);
const saved=fs.readFileSync(file,'utf8');
T+=40*60000;S.tick(null,null,null,null); // lewat 30 menit diam: sesi berakhir
const after=S.get('cur',viewers);
const ids=(after.list||[]).map(x=>x.id);
const per={};ids.forEach(id=>per[id]=clean(S.get(id,viewers)));
Date.now=realNow;
fs.writeFileSync(path.join(out,'stats.json'),JSON.stringify({script,viewers,final:T,get_cur:clean(first),after:clean(after),per,saved:JSON.parse(saved)}));
console.log('fixture dibuat:',script.length,'langkah;',ids.length,'sesi');
