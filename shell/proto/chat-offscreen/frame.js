chrome.runtime.onMessage.addListener((request, sender, reply) => {
  if (request.type !== 'load' || sender.id !== chrome.runtime.id) return;
  const frame = document.createElement('iframe');
  frame.allow = "autoplay 'none'; camera 'none'; microphone 'none'";
  frame.width = 800;
  frame.height = 600;
  const origin = new URL(request.url).origin;
  const finish = result => {
    clearTimeout(timeout);
    window.removeEventListener('message', receive);
    reply(result);
  };
  function receive(event) {
    if (event.origin !== origin || event.source !== frame.contentWindow || event.data?.type !== 'csl-probe') return;
    finish({ready: event.data.ready === true, message: event.data.ready === true
      ? 'Kolom chat ditemukan. Izin mengirim belum diuji.'
      : 'Halaman dimuat, kolom chat belum tersedia.'});
  }
  window.addEventListener('message', receive);
  const timeout = setTimeout(() => finish({ready:false, message:'Frame tidak merespons dalam 10 detik.'}), 10000);
  frame.src = request.url;
  document.body.replaceChildren(frame);

  return true;
});
