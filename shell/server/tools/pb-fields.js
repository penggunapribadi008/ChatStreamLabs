// Mengurai kode hasil-generate tiktok-live-proto (v3.js) menjadi daftar field per pesan: {nomor, nama, jenis}.
// Dipakai gen-tt-schema.js (membuat tabel Rust) dan untuk memeriksa nama field. Jalankan: node shell/server/tools/pb-fields.js Nama1 Nama2 ...
const fs=require('fs'),path=require('path');
const src=fs.readFileSync(path.join(__dirname,'../../../node_modules/tiktok-live-proto/dist/node/v3.js'),'utf8');
function fieldsOf(name){
  const start=src.indexOf('\nconst '+name+' = {\n');if(start<0)return null;
  const di=src.indexOf('\tdecode(input, length) {',start);const end=src.indexOf('\n\tfromJSON',di)>0?Math.min(src.indexOf('\n\tfromJSON',di),src.indexOf('\n};',di)):src.indexOf('\n};',di);
  const body=src.slice(di,end<0?di+20000:end);
  const out=[];const re=/case (\d+):([\s\S]*?)(?=\n\t\t\t\tcase \d+:|\n\t\t\t\}\n\t\t\tif \(\(tag & 7\))/g;let m;
  while((m=re.exec(body))){
    const num=+m[1],t=m[2];
    let g;
    if((g=/message\.(\w+)\.push\((\w+)\.decode\(/.exec(t)))out.push({num,name:g[1],kind:'repmsg',type:g[2]});
    else if((g=/message\.(\w+)\.push\(reader\.string\(\)\)/.exec(t)))out.push({num,name:g[1],kind:'repstr'});
    else if((g=/message\.(\w+)\.push\(reader\.(\w+)\(\)(\.toString\(\))?\)/.exec(t)))out.push({num,name:g[1],kind:'repnum'});
    else if((g=/const entry\d+ = (\w+)\.decode\(/.exec(t))){const n=/message\.(\w+)\[entry\d+\.key\]/.exec(t);out.push({num,name:n?n[1]:'?',kind:'map',type:g[1]});}
    else if((g=/message\.(\w+) = (\w+)\.decode\(reader, reader\.uint32\(\)\)/.exec(t)))out.push({num,name:g[1],kind:'msg',type:g[2]});
    else if((g=/message\.(\w+) = reader\.(string)\(\)/.exec(t)))out.push({num,name:g[1],kind:'str'});
    else if((g=/message\.(\w+) = reader\.bytes\(\)/.exec(t)))out.push({num,name:g[1],kind:'bytes'});
    else if((g=/message\.(\w+) = reader\.bool\(\)/.exec(t)))out.push({num,name:g[1],kind:'bool'});
    else if((g=/message\.(\w+) = reader\.(u?int(?:32|64))\(\)(\.toString\(\))?/.exec(t)))out.push({num,name:g[1],kind:g[3]?'i64str':'int',wire:g[2]});
    else if((g=/message\.(\w+) = reader\.(double|float|fixed64|sfixed64|fixed32|sfixed32)\(\)/.exec(t)))out.push({num,name:g[1],kind:'other',wire:g[2]});
    else if((g=/message\.(\w+) = (.*)/.exec(t)))out.push({num,name:g[1],kind:'?',type:g[2].slice(0,60)});
  }
  return out;
}
module.exports={fieldsOf,src};
if(require.main===module)for(const n of process.argv.slice(2)){const f=fieldsOf(n);console.log('\n== '+n+(f?'':' (TIDAK ADA)'));if(f)for(const x of f)console.log('  '+x.num+'\t'+x.name+'\t'+x.kind+(x.type?'('+x.type+')':'')+(x.wire?' '+x.wire:''));}
