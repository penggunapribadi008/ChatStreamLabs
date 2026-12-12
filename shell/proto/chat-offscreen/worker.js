let busy = false;
let idle;
async function probe({platform, target}) {
  let url;
  if (platform === 'youtube' && /^[\w-]{11}$/.test(target)) {
    url = 'https://www.youtube.com/live_chat?v=' + target + '&embed_domain=' + chrome.runtime.id;
  } else if (platform === 'tiktok' && /^@?[\w.]{1,24}$/.test(target)) {
    url = 'https://www.tiktok.com/@' + target.replace(/^@/, '') + '/live';
  } else {
    return {message: 'Periksa ID video atau username.'};
  }
  if (busy) return {message: 'Tunggu pemeriksaan sebelumnya.'};
  busy = true;
  clearTimeout(idle);
  try {
    if (!await chrome.offscreen.hasDocument()) {
      await chrome.offscreen.createDocument({
        url: 'frame.html', reasons: ['DOM_SCRAPING'],
        justification: 'Periksa apakah kolom chat live tersedia tanpa membuka tab.'
      });
    }
    return await chrome.runtime.sendMessage({type: 'load', url, platform});
  } finally {
    busy = false;
    idle = setTimeout(async () => {
      if (await chrome.offscreen.hasDocument() && !busy) await chrome.offscreen.closeDocument();
    }, 15000);
  }
}
chrome.runtime.onMessage.addListener((request, sender, reply) => {
  if (sender.url !== chrome.runtime.getURL('probe.html') || request.type !== 'probe') return;
  probe(request).then(reply, error => reply({message: error.message}));
  return true;
});
