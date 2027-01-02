// O controle do Steam Deck: o direcional anda pelos itens da tela, A escolhe, B volta, L1 e R1 trocam de seção.
// Com o teclado funciona igual no Linux, porque no Modo Desktop a Steam entrega o direcional como setas.
(function (root) {
  const BUTTONS = { 0: 'a', 1: 'b', 4: 'l1', 5: 'r1', 12: 'up', 13: 'down', 14: 'left', 15: 'right' };
  const DIRS = ['up', 'down', 'left', 'right'];
  const DEAD = 0.5;

  // what is pressed now, in every pad together
  const pressed = pads => {
    const on = new Set();
    for (const p of pads) {
      if (!p?.connected) continue;
      p.buttons.forEach((b, i) => { if (b.pressed && BUTTONS[i]) on.add(BUTTONS[i]); });
      const [x = 0, y = 0] = p.axes;
      if (Math.max(Math.abs(x), Math.abs(y)) > DEAD) on.add(Math.abs(x) > Math.abs(y) ? (x < 0 ? 'left' : 'right') : (y < 0 ? 'up' : 'down'));
    }
    return on;
  };

  // held directions repeat, the other buttons count once per press
  const WAIT = 400, EACH = 110;
  const repeater = () => {
    const due = new Map();
    return (on, now) => {
      const out = [];
      for (const k of due.keys()) if (!on.has(k)) due.delete(k);
      for (const k of on) {
        if (!due.has(k)) { due.set(k, now + WAIT); out.push(k); } else if (DIRS.includes(k) && now >= due.get(k)) { due.set(k, now + EACH); out.push(k); }
      }
      return out;
    };
  };

  // The item to go to from `cur`, or -1. Sideways only inside the same row, so that it never jumps to another line.
  const next = (rects, cur, dir) => {
    const side = dir === 'left' || dir === 'right', back = dir === 'up' || dir === 'left';
    const [lo, hi, a, b] = side ? ['left', 'right', 'top', 'bottom'] : ['top', 'bottom', 'left', 'right'];
    let best = -1, least = Infinity;
    rects.forEach((r, i) => {
      const gap = back ? cur[lo] - r[hi] : r[lo] - cur[hi];
      const slack = Math.min(r[hi] - r[lo], cur[hi] - cur[lo]) / 2;
      if (gap < -slack - 0.5) return;
      if (back ? r[lo] >= cur[lo] : r[hi] <= cur[hi]) return;
      const off = Math.max(0, r[a] - cur[b], cur[a] - r[b]);
      if (side && off > 0) return;
      const score = Math.max(0, gap) + off * 2 + Math.abs(r[a] + r[b] - cur[a] - cur[b]) / 20;
      if (score < least) { least = score; best = i; }
    });
    return best;
  };

  const ITEMS = 'a[href],button,input,select,textarea';
  const TYPED = 'textarea,input:not([type=checkbox]):not([type=radio]):not([type=file])';

  function start(win, touch) {
    const doc = win.document, $ = q => doc.querySelector(q), nav = $('nav');
    let last = null, from = null;

    const box = el => { const r = el.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom }; };
    const dialog = () => $('#esc[open]') || doc.activeElement?.closest?.('dialog[open]') || [...doc.querySelectorAll('dialog[open]')].pop();
    const items = area => [...area.querySelectorAll(ITEMS)].filter(x => !x.disabled && x.tabIndex >= 0 && x.getClientRects().length && (area !== doc.body || !x.closest('nav,dialog')));
    const top = () => nav.getBoundingClientRect().bottom;
    const glide = y => win.scrollBy({ top: y, behavior: 'instant' });

    const focus = el => {
      el.focus({ preventScroll: true });
      const r = box(el), d = el.closest('dialog');
      if (d) el.scrollIntoView({ block: 'nearest' });
      else if (!nav.contains(el)) {
        const up = top() + 70, down = win.innerHeight - 110;
        if (r.top < up) glide(r.top - up); else if (r.bottom > down) glide(Math.min(r.bottom - down, r.top - up));
      }
      last = box(el);
    };

    const go = dir => {
      const el = doc.activeElement, area = dialog(), here = el && el !== doc.body && el.getClientRects().length && (!area || area.contains(el));
      if (area) {
        const all = items(area).filter(x => x !== el), i = next(all.map(box), here ? box(el) : { left: 0, right: win.innerWidth, top: -1, bottom: -1 }, dir);
        if (i >= 0) focus(all[i]); else if (!here && all[0]) focus(all[0]); else if (!area.contains(el) || dir === 'up' || dir === 'down') area.scrollBy(0, dir === 'up' ? -120 : 120);
        return;
      }
      const side = dir === 'left' || dir === 'right';
      if (here && nav.contains(el)) {
        if (side) { const all = items(nav).filter(x => x !== el), i = next(all.map(box), box(el), dir); if (i >= 0) focus(all[i]); return; }
        if (dir === 'up') return;
      }
      const h = win.innerHeight, edge = top();
      // out of sight, or redrawn: goes on from where the person is looking
      let cur = here && !nav.contains(el) ? box(el) : nav.contains(el) ? null : last;
      if (!cur || cur.bottom <= edge || cur.top >= h) cur = { left: 0, right: win.innerWidth, top: dir === 'up' ? h : edge - 1, bottom: dir === 'up' ? h : edge - 1 };
      const all = items(doc.body).filter(x => x !== el), rects = all.map(box), i = next(rects, cur, dir);
      if (side) { if (i >= 0) focus(all[i]); return; }
      const far = i < 0 || (dir === 'down' ? rects[i].bottom > h + h * 0.35 : rects[i].top < edge - h * 0.35);
      if (!far) { focus(all[i]); return; }
      const was = win.scrollY;
      glide((dir === 'down' ? 1 : -1) * (h - edge) * 0.5);
      if (win.scrollY === was) { if (i >= 0) focus(all[i]); else if (dir === 'up') focus(items(nav)[0]); return; }
      // text being read: the mark stays behind, and the next press starts at the edge of the screen
      if (here) el.blur();
      last = null;
    };

    const section = step => {
      if (dialog()) return;
      const links = items(nav).filter(a => a.hash && $(a.hash)), y = top() + 60;
      let at = -1;
      links.forEach((a, k) => { if ($(a.hash).getBoundingClientRect().top <= y) at = k; });
      const to = links[Math.max(0, Math.min(links.length - 1, at + step))], place = to && $(to.hash);
      if (!place) return;
      glide(place.getBoundingClientRect().top - top());
      doc.activeElement?.blur?.();
      last = null;
      const first = items(doc.body).find(x => place.contains(x));
      if (first && box(first).bottom < win.innerHeight - 60) { first.focus({ preventScroll: true }); last = box(first); }
    };

    // The list of a <select> belongs to the system and doesn't hear the pad: this one is the app's own
    const esc = doc.createElement('dialog');
    esc.id = 'esc'; esc.setAttribute('aria-labelledby', 'esct'); esc.innerHTML = '<h3 id="esct"></h3><div></div>';
    doc.body.append(esc);
    esc.addEventListener('close', () => { esc.lastChild.textContent = ''; const el = from; from = null; if (el?.isConnected) focus(el); });
    const list = el => {
      from = el;
      const name = el.getAttribute('aria-label') || [...(el.labels?.[0]?.childNodes || [])].filter(n => n.nodeType === 3).map(n => n.data.trim()).join(' ');
      esc.firstChild.textContent = name || 'Escolha';
      for (const [k, o] of [...el.options].entries()) {
        if (o.hidden || o.disabled) continue;
        const b = doc.createElement('button');
        b.type = 'button'; b.className = 'btn'; b.textContent = o.textContent;
        if (k === el.selectedIndex) b.setAttribute('aria-current', 'true');
        b.onclick = () => {
          const same = el.selectedIndex === k;
          last = el.isConnected ? box(el) : last;
          el.selectedIndex = k;
          esc.close();
          if (!same) for (const t of ['input', 'change']) el.dispatchEvent(new win.Event(t, { bubbles: true }));
        };
        esc.lastChild.append(b);
      }
      esc.showModal();
      const now = esc.querySelector('[aria-current]') || esc.querySelector('button');
      if (now) { now.focus(); now.scrollIntoView({ block: 'center' }); }
    };

    const act = k => {
      touch();
      const el = doc.activeElement;
      if (DIRS.includes(k)) go(k);
      else if (k === 'l1' || k === 'r1') section(k === 'l1' ? -1 : 1);
      else if (k === 'b') {
        const d = dialog();
        if (d) { if (d.dispatchEvent(new win.Event('cancel', { cancelable: true }))) d.close(); } else if (!nav.contains(el)) focus(items(nav)[0]);
      } else if (k === 'a') {
        if (!el || el === doc.body) go('down');
        else if (el.tagName === 'SELECT') list(el);
        else if (!el.matches(TYPED)) { last = box(el); el.click(); }
      }
    };

    // ----- pad
    const each = repeater();
    let timer = 0, busy = 0;
    const pads = () => [...(win.navigator.getGamepads?.() || [])].filter(p => p?.connected);
    const tick = () => {
      const all = pads(), now = win.performance.now();
      if (!all.length) { timer = 0; doc.documentElement.classList.remove('pad'); return; }
      if (doc.hasFocus()) {
        const on = pressed(all), y = all.map(p => p.axes[3] || 0).find(v => Math.abs(v) > 0.2) || 0;
        if (on.size || y) { busy = now; if (!doc.documentElement.classList.contains('pad')) doc.documentElement.classList.add('pad'); }
        for (const k of each(on, now)) act(k);
        if (y) { touch(); (dialog() || win).scrollBy({ top: y * 22, behavior: 'instant' }); }
      } else each(new Set(), now);
      timer = win.setTimeout(tick, now - busy < 3000 ? 16 : 60);
    };
    const wake = () => { if (!timer) timer = win.setTimeout(tick, 0); };
    win.addEventListener('gamepadconnected', wake);
    if (pads().length) wake();

    // ----- the desktop layout of the Steam Deck: arrows, Enter
    const KEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a' };
    if (doc.documentElement.classList.contains('linux')) doc.addEventListener('keydown', e => {
      const k = KEYS[e.key], el = doc.activeElement;
      if (!k || e.defaultPrevented || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey || e.isComposing) return;
      if (k === 'a' ? el?.tagName !== 'SELECT' : el?.matches?.(TYPED) && (el.tagName === 'TEXTAREA' || k === 'left' || k === 'right')) return;
      e.preventDefault();
      act(k);
    });
  }

  root.Controle = { pressed, repeater, next, start };
})(typeof window === 'undefined' ? globalThis : window);
