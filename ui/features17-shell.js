(() => {
  'use strict';
  const input = document.querySelector('#address');
  const box = document.querySelector('#address-form');
  if (!input || !box || !window.orbit) return;
  let typed = '', ticket = 0, completing = false;
  const hint = document.createElement('span');
  hint.id = 'address-hint'; hint.setAttribute('translate', 'no'); hint.hidden = true;
  input.after(hint);

  function clear() { hint.hidden = true; hint.textContent = ''; }
  function apply(result, query, mine) {
    if (mine !== ticket || document.activeElement !== input || input.value !== query) return;
    if (!result || !result.completion) { clear(); return; }
    let completion = result.completion;
    const lower = query.toLowerCase();
    if (lower.startsWith('www.') && !completion.toLowerCase().startsWith('www.')) completion = 'www.' + completion;
    if (!completion.toLowerCase().startsWith(lower) || completion.length <= query.length) { clear(); return; }
    completing = true;
    input.value = query + completion.slice(query.length);
    input.setSelectionRange(query.length, input.value.length, 'forward');
    completing = false;
    const title = (result.title || '').trim();
    hint.textContent = title ? '— ' + title : '';
    hint.hidden = !title;
  }
  input.addEventListener('input', event => {
    if (completing) return;
    typed = input.value;
    clear();
    const deleting = event.inputType?.startsWith('delete');
    if (deleting || input.type === 'password' || !typed || /\s/.test(typed) || input.selectionStart !== typed.length) return;
    const mine = ++ticket, query = typed;
    window.orbit.action('suggest', query).then(result => apply(result, query, mine)).catch(() => {});
  });
  input.addEventListener('keydown', event => {
    const selected = input.selectionStart !== input.selectionEnd && input.selectionEnd === input.value.length;
    if ((event.key === 'Delete' || event.key === 'Backspace') && selected) { clear(); }
    if (event.key === 'Escape' && selected) { event.stopImmediatePropagation(); event.preventDefault(); ticket++; input.value = typed; clear(); }
    if ((event.key === 'ArrowRight' || event.key === 'End' || event.key === 'Tab') && selected && !event.shiftKey) {
      if (event.key === 'Tab') event.preventDefault();
      input.setSelectionRange(input.value.length, input.value.length); clear();
    }
  }, true);
  input.addEventListener('blur', () => { ticket++; clear(); });
  box.addEventListener('submit', () => { ticket++; clear(); }, true);
})();
