import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker from './worker.mjs';

const id='test-client.apps.googleusercontent.com';
const env={CSL_GOOGLE_CLIENT_ID:id,CSL_GOOGLE_DESKTOP_SECRET:'private-test-fixture'};
const params={code:'4/fake-+code',client_id:id,grant_type:'authorization_code',
  redirect_uri:'http://127.0.0.1:3000/official/callback/youtube',code_verifier:'a'.repeat(43)};
const scope='https://www.googleapis.com/auth/youtube.force-ssl';
const origin='https://csl-test.demo.workers.dev';
const call=(form=params,headers={},path='/token')=>worker.fetch(new Request(origin+path,{
  method:'POST',headers,body:new URLSearchParams(form)
}),env);

test('health returns just public metadata',async()=>{
  const request=new Request(origin+'/health');
  assert.equal((await worker.fetch(request,{})).status,503);
  assert.deepEqual(await (await worker.fetch(request,env)).json(),{version:2,client_id:id});
});

test('reject invalid input before contacting Google',async t=>{
  const upstream=t.mock.method(globalThis,'fetch',async()=>{throw Error('unexpected request')});
  for (const change of [{client_id:'other'},{grant_type:'refresh_token'},{client_secret:'x'},
      {scope:'other'},{code_verifier:'x'},{code:'a'.repeat(8300)},...['https://example.com/','http://127.0.0.1:0/official/callback/youtube',
      params.redirect_uri+'?next=abc',params.redirect_uri.replace('3000','70000')].map(redirect_uri=>({redirect_uri}))]) {
    assert.equal((await call({...params,...change})).status,400);
  }
  const dup=new URLSearchParams(params);
  dup.append('code','duplicate');
  assert.equal((await call(dup)).status,400);
  for (const name of ['Origin','Authorization','Cookie'])assert.equal((await call(params,{[name]:'untrusted'})).status,400);
  assert.equal((await call(params,{},'/token?extra=1')).status,404);
  assert.equal(upstream.mock.calls.length,0);
});

test('fixed upstream, PKCE, no refresh token or secret in output',async t=>{
  const token={access_token:'simulated',expires_in:3600,token_type:'Bearer',scope};
  t.mock.method(globalThis,'fetch',async (url,init)=>{
    assert.equal(url,'https://oauth2.googleapis.com/token');
    assert.equal(init.redirect,'manual');
    assert.deepEqual(Object.fromEntries(new URLSearchParams(init.body)),{...params,client_secret:env.CSL_GOOGLE_DESKTOP_SECRET});
    return Response.json({...token,refresh_token:'discard',other:'discard'});
  });
  const r=await call();
  assert.equal(r.headers.get('cache-control'),'no-store');
  assert.deepEqual(await r.json(),token);
});

test('no provider descriptions or unexpected permissions forwarded',async t=>{
  let result=Response.json({error:'invalid_grant',error_description:'private'},{status:400});
  t.mock.method(globalThis,'fetch',async()=>result);
  assert.deepEqual(await (await call()).json(),{error:'invalid_grant'});
  result=Response.json({scope:scope+' unexpected',access_token:'discard'});
  assert.equal((await call()).status,403);
  result=new Response('private',{status:500});
  assert.deepEqual(await (await call()).json(),{error:'exchange_failed'});
});

test('configured rate limiter blocks calls before token exchange',async t=>{
  const upstream=t.mock.method(globalThis,'fetch',async()=>{throw Error('unexpected request')});
  const r=await worker.fetch(new Request(origin+'/token',{method:'POST',body:new URLSearchParams(params)}),
    {...env,LOGIN_LIMITER:{limit:async()=>({success:false})}});
  assert.equal(r.status,429);
  assert.equal(upstream.mock.calls.length,0);
});

test('session and refresh accept only their dedicated grants',async t=>{
  const grant={client_id:id,grant_type:'refresh_token',refresh_token:'fixture-only'};
  const mock=t.mock.method(globalThis,'fetch',async(url,init)=>{
    const sent=Object.fromEntries(new URLSearchParams(init.body));
    assert.equal(url,'https://oauth2.googleapis.com/token');
    assert.equal(sent.client_secret,env.CSL_GOOGLE_DESKTOP_SECRET);
    if(sent.grant_type==='refresh_token')assert.deepEqual(sent,{...grant,client_secret:env.CSL_GOOGLE_DESKTOP_SECRET});
    return Response.json({access_token:'test',token_type:'Bearer',expires_in:3600,scope,refresh_token:'fixture-only',other:'discard'});
  });
  for(const [form,path] of [[grant,'/token'],[params,'/refresh'],[grant,'/session'],[{...grant,extra:'no'},'/refresh']])
    assert.equal((await call(form,{},path)).status,400);
  assert.equal(mock.mock.calls.length,0);
  for(const [form,path] of [[params,'/session'],[grant,'/refresh']]){
    const r=await call(form,{},path);
    assert.equal(r.headers.get('cache-control'),'no-store');
    const data=await r.json();
    assert.equal(data.refresh_token,'fixture-only');assert.equal(data.other,undefined);
  }
});

test('reject upstream redirects without forwarding the grant or reading a token',async t=>{
  let status;
  const upstream=t.mock.method(globalThis,'fetch',async (url,init)=>{
    assert.equal(url,'https://oauth2.googleapis.com/token');
    assert.equal(init.redirect,'manual');
    return Response.json({scope,access_token:'discard',token_type:'Bearer',expires_in:3600},
      {status,headers:{Location:'https://example.invalid/'}})
  });
  const refresh={client_id:id,grant_type:'refresh_token',refresh_token:'fixture-only'};
  for(status of [301,302,303,307,308]){
    for(const path of ['/token','/session','/refresh']){
      const response=await call(path==='/refresh'?refresh:params,{},path);
      assert.equal(response.status,502);
      assert.deepEqual(await response.json(),{error:'upstream_redirect'});
    }
  }
  assert.equal(upstream.mock.calls.length,15);
});
