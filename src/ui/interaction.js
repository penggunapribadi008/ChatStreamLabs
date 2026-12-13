// One panel in the existing Dock. Platform text is escaped before rendering.
if(publicChat && view==='dock' && !isPrev && !isStatic){
  const icon=path=>'<svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="'+path+'"/></svg>';
  const bars=icon('M5 20v-7m7 7V4m7 16V9'),up=icon('m4 17 8-6 8 6M4 10l8-6 8 6');
  const cross=icon('M6 6l12 12M6 18 18 6'),refresh=icon('M20 10a8 8 0 1 0 0 5M20 4v6h-6');
  const safe=t=>String(t??'').replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
  const open=$('ixOpen'),mini=$('ixMini'),panel=$('ixPanel');
  open.hidden=true;open.innerHTML=bars;
  panel.innerHTML='<header><img src="/yt.png" alt="YouTube"><strong>Interaksi</strong><button class="ixRight ixPlain" data-act="hide" aria-label="Tutup">'+cross+'</button></header>'+
    '<div class="ixBody"><nav aria-label="Jenis interaksi"><button data-act="poll">'+bars+'Polling</button><button data-act="levels">'+up+'Level CSL</button></nav><div id="ixContent"></div><div id="ixError" role="status" hidden class="ixError"></div></div>';
  let tab='poll',poll=null,round=null,end=0,timer,goal=10,busy=false,confirmEnd=false;
  let question='',options=['',''],displayedSession,updated='',generation=0;
  const sender=()=>S.global?.senders?.youtube;
  const connected=()=>EN.youtube && status.youtube==='terhubung';
  const error=msg=>{$('ixError').textContent=msg;$('ixError').hidden=!msg;rq();};
  const button=(act,label,cls='')=>'<button type="button" data-act="'+act+'" class="'+cls+'">'+label+'</button>';
  function drawPoll(){
    const account=sender();
    displayedSession=account?.session;
    if(!account?.account || !displayedSession){
      return '<h3 class="ixQuestion">Hubungkan akun pengirim</h3><p class="ixSub">Login dengan Google di Koneksi, lalu sambungkan siaran milik akun itu.</p>';
    }
    let html='<div class="ixRow"><span class="ixName">'+safe(account.account)+'</span><button data-act="refresh" class="ixRight ixPlain" title="Periksa polling aktif">'+refresh+' Perbarui</button></div>';
    if(!poll){
      html+='<label class="ixTitle" for="ixQ">Pertanyaan <span id="ixLen">'+question.length+'/100</span></label><input id="ixQ" autocomplete="off" placeholder="Contoh: Main apa selanjutnya?" maxlength="100" value="'+safe(question)+'">'+
        '<div class="ixTitle">Pilihan <span>2–4 jawaban</span></div>';
      options.forEach((v,i)=>{
        html+='<div class="ixRow ixOption"><i>'+('ABCD'[i])+'</i><input aria-label="Pilihan '+(i+1)+'" data-index="'+i+'" maxlength="35" placeholder="Pilihan '+(i+1)+'" value="'+safe(v)+'">'+
          (i>1?'<button data-act="remove" data-index="'+i+'" aria-label="Hapus pilihan '+(i+1)+'" class="ixPlain">'+cross+'</button>':'')+'</div>';
      });
      if(options.length<4)html+=button('add',icon('M12 5v14M5 12h14')+'Tambah pilihan','ixAdd ixPlain');
      return html+'<div class="ixRow ixAction">'+button('create','Mulai polling di YouTube','ixPrimary')+'</div>';
    }
    const active=poll.status==='active',votes=poll.options.map(o=>o.tally==null?null:Number(o.tally));
    const total=votes.every(Number.isFinite)?votes.reduce((n,v)=>n+v,0):null;
    html+='<h3 class="ixQuestion">'+safe(poll.question)+'</h3>';
    poll.options.forEach((o,i)=>{
      const pct=total?Math.round(votes[i]*100/total):0;
      html+='<div class="ixResult"><div class="ixRow"><span>'+safe(o.optionText)+'</span><b class="ixRight">'+(total===null?'—':pct+'%')+'</b></div><div class="ixTrack"><div style="width:'+pct+'%"></div></div></div>';
    });
    html+='<p class="ixSub">'+(active?'Aktif':'Hasil akhir')+' · '+(total===null?'Suara belum tersedia':fmt(total)+' suara')+' · '+updated+'</p>';
    if(active && confirmEnd)html+='<p>Akhiri polling ini di YouTube?</p>';
    return html+'<div class="ixRow ixAction">'+(!active?button('new','Polling baru'):confirmEnd?button('cancel','Batal')+button('close','Ya, akhiri','ixPrimary'):button('ask','Akhiri polling'))+'</div>';
  }
  function drawLevel(){
    if(round){
      const live=end>Date.now();
      return '<div class="ixBanner"><div class="ixRow"><strong>Level '+round.level+'</strong><time class="ixRight" id="ixTime"></time></div><div class="ixTrack"><div style="width:'+round.count*100/round.goal+'%"></div></div><div class="ixSub">'+round.count+' dari '+round.goal+' penonton berbeda</div></div>'+
        '<p class="ixSub">'+(live?'Saat target tercapai, waktu kembali ke 5 menit dan target naik 5 penonton, maksimal 100.':'Waktu habis. Tantangan selesai.')+'</p>'+
        '<div class="ixRow ixAction">'+button('stop',live?'Hentikan tantangan':'Selesai')+'</div>';
    }
    return '<div class="ixBanner"><div class="ixRow"><strong>Ramai bareng</strong><time class="ixRight">05:00</time></div><div class="ixSub">Ajak penonton berbeda mengirim chat untuk naik level. Setiap akun dihitung sekali per level.</div></div>'+
      '<div class="ixTitle">Target awal <span>Penonton</span></div><div class="ixRow">'+[5,10,20].map(n=>'<button class="ixGoal" aria-pressed="'+(goal===n)+'" data-act="goal" data-n="'+n+'">'+n+'</button>').join('')+'</div>'+
      '<p class="ixSub" style="margin-top:12px">Hanya terlihat di CSL. Tidak menambah XP atau membuka emoji YouTube.</p><div class="ixRow ixAction">'+button('start','Mulai tantangan','ixPrimary')+'</div>';
  }
  function tick(){
    const sec=Math.max(0,Math.ceil((end-Date.now())/1000));
    const clock=sec?Math.floor(sec/60)+':'+String(sec%60).padStart(2,'0'):'Selesai';
    if($('ixTime'))$('ixTime').textContent=clock;
    if($('ixClock'))$('ixClock').textContent=clock;
    if(!sec && timer){clearInterval(timer);timer=null;if(tab==='levels'&&!panel.hidden)draw();}
  }
  function setRound(value){
    clearInterval(timer);timer=null;
    round=value;end=Date.now()+(round?.remaining||0);
    mini.hidden=!round||open.hidden;
    if(round){
      mini.innerHTML=up+'Level '+round.level+'<span><i style="width:'+round.count*100/round.goal+'%"></i></span>'+round.count+'/'+round.goal+'<time id="ixClock"></time>';
      if(round.remaining>0)timer=setInterval(tick,1000);
      tick();
    }
    if(!panel.hidden&&tab==='levels')draw();
    rq();
  }
  function draw(){
    panel.querySelectorAll('nav button').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.act===tab)));
    $('ixContent').innerHTML=connected()?(tab==='poll'?drawPoll():drawLevel()):'<h3 class="ixQuestion">Sambungkan YouTube dulu</h3><p class="ixSub">Buka Koneksi, masukkan username kanal yang sedang live, lalu pilih Sambungkan.</p>';
    tick();rq();
  }
  function show(on){
    panel.hidden=!on;open.classList.toggle('on',on);open.setAttribute('aria-expanded',String(on));
    confirmEnd=false;error('');
    if(on){cmpOpen(false);fltOpen(false);draw();if(connected()&&tab==='levels')request('level');}
    if(isLocked)post('/chat-focus',{on});
    rq();
  }
  async function request(action){
    if(busy)return;
    if(!dockProof)return error('Buka Chat Dock dari aplikasi desktop.');
    const session=displayedSession,local=['start','level','stop'].includes(action);
    if(!local && (!session||session!==sender()?.session)){draw();return error('Akun berubah. Periksa kembali tujuan.');}
    if(action==='create'&&(!question.trim()||options.some(v=>!v.trim())))return error('Lengkapi pertanyaan dan semua pilihan.');
    const gen=generation;
    busy=true;error('');panel.setAttribute('aria-busy','true');$('ixContent').inert=true;
    try{
      const payload=local?{action,goal}:{action,session,id:poll?.id};
      if(action==='create')Object.assign(payload,{question,options});
      const res=await fetch('/youtube/interaction',{method:'POST',redirect:'error',headers:{...controlHeaders,'X-CSL-Dock':dockProof},body:JSON.stringify(payload)});
      if(!res.ok)throw Error('Periksa izin pengirim dan versi aplikasi.');
      const data=await res.json();
      if(gen!==generation)return;
      if(data.error)throw Error(data.error+(local?'':' Periksa polling aktif lewat Perbarui.'));
      if(local)setRound(data.round);
      else{
        poll=data.poll;confirmEnd=false;updated=hhmm(Date.now());
        if(action==='create'){question='';options=['',''];}
        if(!poll)error('Tidak ada polling aktif di YouTube.');
      }
      draw();
    }catch(e){if(gen===generation)error(e.message);}
    finally{busy=false;panel.removeAttribute('aria-busy');$('ixContent').inert=false;rq();}
  }
  open.onclick=()=>show(panel.hidden);
  mini.onclick=()=>{tab='levels';show(true);};
  panel.oninput=e=>{
    if(e.target.id==='ixQ'){question=e.target.value;$('ixLen').textContent=question.length+'/100';}
    else if(e.target.dataset.index!=null)options[Number(e.target.dataset.index)]=e.target.value;
    error('');
  };
  panel.onclick=e=>{
    const b=e.target.closest('button');if(!b)return;
    const act=b.dataset.act;
    if(act==='hide')return show(false);
    if(busy)return;
    error('');confirmEnd=act==='ask';
    if(act==='poll'||act==='levels'){tab=act;if(act==='levels'&&connected())request('level');}
    if(act==='goal')goal=Number(b.dataset.n);
    if(act==='add'&&options.length<4)options.push('');
    if(act==='remove')options.splice(Number(b.dataset.index),1);
    if(act==='new')poll=null;
    if(['create','refresh','close','start','stop'].includes(act)){
      if(e.isTrusted)request(act);
      return;
    }
    draw();
    if(act==='add')panel.querySelector('[data-index="'+(options.length-1)+'"]').focus();
  };
  document.addEventListener('keydown',e=>{if(!panel.hidden&&e.key==='Escape')show(false);});
  document.addEventListener('pointerdown',e=>{
    if(!panel.hidden && !panel.contains(e.target)&&!open.contains(e.target)&&!mini.contains(e.target))show(false);
  });
  window.addEventListener('cslLevel',e=>setRound(e.detail));
  let lastSession,lastConnected;
  window.addEventListener('cslInteractionSync',()=>{
    const online=!!(dockProof&&S.global?.sendOn&&currentDestinations().includes('youtube'));
    const session=online?sender()?.session:null;
    open.hidden=!online;
    if(!online&&!panel.hidden)show(false);
    if(lastSession===session&&online===lastConnected)return;
    lastSession=session;lastConnected=online;generation++;poll=null;confirmEnd=false;
    if(!online){setRound(null);question='';options=['',''];}
    if(!panel.hidden){error('');draw();}
    if(online&&!busy&&dockProof&&!panel.hidden)request('level');
  });
  new ResizeObserver(rq).observe(panel);
}
