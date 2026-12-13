// Cloudflare Worker, ES module. No database, analytics or application logging.
// Secrets are configured in the Worker dashboard, never in this file.
const scope = 'https://www.googleapis.com/auth/youtube.force-ssl';
const tokenEndpoint = 'https://oauth2.googleapis.com/token';
const fields = ['client_id', 'code', 'grant_type', 'redirect_uri', 'code_verifier'];
const respond = (status, body) => Response.json(body, {
  status, headers: {'Cache-Control':'no-store', Pragma:'no-cache',
    'Referrer-Policy':'no-referrer','X-Content-Type-Options':'nosniff'}
});
const error = (status, reason='invalid_request') => respond(status,{error:reason});

async function parse(request) {
  const reader = request.body?.getReader();
  if (!reader) return null;
  const bytes = new Uint8Array(8192);
  let offset = 0;
  for (;;) {
    const {done,value} = await reader.read();
    if (done) break;
    if (value.length > bytes.length-offset) { await reader.cancel(); return null; }
    bytes.set(value,offset);
    offset += value.length;
  }
  const form = new URLSearchParams(new TextDecoder().decode(bytes.subarray(0,offset)));
  if ([...form].length !== fields.length || !fields.every(k=>form.getAll(k).length===1)) return null;
  return Object.fromEntries(form);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.protocol !== 'https:' || url.search || !['/token','/health'].includes(url.pathname))
      return error(404);
    const id = env.CSL_GOOGLE_CLIENT_ID;
    const secret = env.CSL_GOOGLE_DESKTOP_SECRET;
    if (!id || !/^[a-z0-9-]+\.apps\.googleusercontent\.com$/.test(id)
        || !secret || !/^\S{16,256}$/.test(secret)) return error(503,'not_configured');
    // Public ID only. This check deliberately does not attempt a real login.
    if (url.pathname === '/health')
      return request.method==='GET' ? respond(200,{version:1,client_id:id}) : error(405);
    if (request.method !== 'POST') return error(405);
    if (request.headers.has('Origin') || request.headers.has('Cookie') || request.headers.has('Authorization')
        || request.headers.get('Content-Type')?.split(';')[0].trim().toLowerCase() !== 'application/x-www-form-urlencoded')
      return error(400);
    if (env.LOGIN_LIMITER) {
      try {
        const key=request.headers.get('CF-Connecting-IP') || 'unknown';
        if (!(await env.LOGIN_LIMITER.limit({key})).success) return error(429,'rate_limited');
      } catch { return error(503,'rate_limit_unavailable'); }
    }
    let b;
    try { b=await parse(request); } catch { return error(400); }
    if (!b || b.client_id!==id || b.grant_type!=='authorization_code'
        || !/^[A-Za-z0-9_-]{43}$/.test(b.code_verifier) || !/^[!-~]{8,4096}$/.test(b.code))
      return error(400);
    const port = /^http:\/\/127\.0\.0\.1:([1-9][0-9]{3,4})\/official\/callback\/youtube$/.exec(b.redirect_uri)?.[1];
    if (!port || +port<1024 || +port>65535) return error(400,'redirect_uri_mismatch');
    // Never accept an upstream URL, extra scopes, a refresh grant or credentials from the caller.
    try {
      const response=await fetch(tokenEndpoint,{
        method:'POST', redirect:'error', signal:AbortSignal.timeout(10000),
        headers:{'Content-Type':'application/x-www-form-urlencoded'},
        body:new URLSearchParams({...b,client_secret:secret}).toString()
      });
      const data=await response.json();
      if (!response.ok) {
        const known=['invalid_request','invalid_client','invalid_grant','unauthorized_client','invalid_scope','redirect_uri_mismatch'];
        return error(response.status===429?429:400,known.includes(data.error)?data.error:'exchange_failed');
      }
      if (data.scope!==scope) return error(403,'invalid_scope');
      if (data.token_type!=='Bearer' || typeof data.access_token!=='string' || !data.access_token ||
          !Number.isSafeInteger(data.expires_in) || data.expires_in<1) return error(502,'invalid_response');
      return respond(200,{access_token:data.access_token,token_type:'Bearer',expires_in:data.expires_in,scope});
    } catch { return error(502,'exchange_failed'); }
  }
};
