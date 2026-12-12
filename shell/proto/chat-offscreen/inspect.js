if (window.parent !== window && location.ancestorOrigins[0] === 'chrome-extension://' + chrome.runtime.id) {
  const selector = location.hostname === 'www.youtube.com'
    ? 'yt-live-chat-text-input-field-renderer #input[contenteditable="true"]'
    : '[data-e2e="comment-input"] [contenteditable="true"],[data-e2e="comment-input"][contenteditable="true"],[data-e2e="comment-input"] textarea';
  function report(ready) {
    clearTimeout(timeout);
    observer.disconnect();
    parent.postMessage({type:'csl-probe', ready}, location.ancestorOrigins[0]);
  }
  function check() {
    const input = document.querySelector(selector);
    if (input && !input.disabled && input.getAttribute('aria-disabled') !== 'true' && !input.closest('[hidden]')) report(true);
  }
  const observer = new MutationObserver(check);
  const timeout = setTimeout(() => report(false), 7500);
  observer.observe(document, {childList:true, subtree:true, attributes:true, attributeFilter:['contenteditable','disabled']});
  check();
}

