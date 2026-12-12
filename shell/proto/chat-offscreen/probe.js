document.querySelector('form').onsubmit = async event => {
  event.preventDefault();
  const output = document.querySelector('output');
  const button = document.querySelector('button');
  button.disabled = true;
  output.textContent = 'Memeriksa…';
  try {
    const result = await chrome.runtime.sendMessage({
      type: 'probe',
      platform: document.querySelector('#platform').value,
      target: document.querySelector('#target').value.trim()
    });
    output.textContent = result.message;
  } catch {
    output.textContent = 'Ekstensi terputus. Coba lagi.';
  } finally {
    button.disabled = false;
  }
};
