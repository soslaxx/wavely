// Report only completion of the interactive VK ID challenge in this dialog.
// A URL query parameter named "key" is NOT verification.
(() => {
  const trusted = url => url.protocol === 'https:' &&
    /(^|\.)(vk\.com|vk\.ru|vkid\.ru)$/.test(url.hostname);
  if (!trusted(location)) return;
  let completed = false;
  function finish(data) {
    const value = data?.response?.success_token ?? data?.success_token;
    if (completed || typeof value !== 'string' || value.length < 16) return;
    completed = true;
    setTimeout(() => window.ipc.postMessage(value), 450);
  }
  window.addEventListener('message', event => {
    try {
      if (trusted(new URL(event.origin))) {
        finish(typeof event.data === 'string' ? JSON.parse(event.data) : event.data);
      }
    } catch {}
  });
  // Some standalone VK pages only return completion to their own check
  // request. Leave the widget's request, UI and response unchanged.
  function check(url) {
    try {
      const u = new URL(url);
      return trusted(u) && u.pathname.toLowerCase() === '/method/captchanotrobot.check';
    } catch { return false; }
  }
  const fetch = window.fetch;
  window.fetch = function (...args) {
    const pending = fetch.apply(this, args);
    pending.then(response => {
      if (check(response.url)) return response.clone().json().then(finish);
    }).catch(() => {});
    return pending;
  };
  const send = XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.send = function (...args) {
    this.addEventListener('load', () => {
      if (!check(this.responseURL)) return;
      try {
        finish(this.responseType === 'json' ? this.response : JSON.parse(this.responseText));
      } catch {}
    }, { once: true });
    return send.apply(this, args);
  };
})();
