// The launcher's screens. Everything is built from DOM nodes and text (no HTML strings), from the parts in ui.css.
'use strict';
(function () {
  // The browser prints an empty value (null, undefined, false) given to append/prepend/replaceChildren as the word
  // "null". Pages often pass `cond ? thing : null`, so every such call drops the empty values, the way h() does.
  for (const proto of [Element.prototype, DocumentFragment.prototype]) {
    for (const name of ['append', 'prepend', 'replaceChildren']) {
      const native = proto[name];
      proto[name] = function (...kids) {
        return native.apply(
          this,
          kids.flat(Infinity).filter((k) => k != null && k !== false),
        );
      };
    }
  }
  function h(tag, attrs, ...kids) {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (k === 'class') el.className = v;
      else if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2), v);
      else if (k === 'style' && typeof v === 'string')
        el.style.cssText = v; // set through the page, so the app's strict content rules allow it
      else if (k === 'value') el.value = v;
      else if (v === true) el.setAttribute(k, '');
      else if (v !== false && v != null) el.setAttribute(k, String(v));
    }
    for (const kid of kids.flat(Infinity))
      if (kid != null && kid !== false) el.append(kid.nodeType ? kid : document.createTextNode(String(kid)));
    return el;
  }
  const SVG = 'http://www.w3.org/2000/svg';
  const ICONS = {
    home: 'M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z',
    server: 'M4 19V9m5 10V5m5 14v-7m5 7V8',
    tickets:
      'M4 8a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v2a2 2 0 0 0 0 4v2a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-2a2 2 0 0 0 0-4zM10 8v8',
    cases: 'M12 3 4 6v5c0 5 3.4 8.4 8 10 4.6-1.6 8-5 8-10V6zM9 12l2 2 4-4',
    shop: 'M4 7h16l-1.5 11a2 2 0 0 1-2 1.700H7.500a2 2 0 0 1-2-1.700zM8 7a4 4 0 0 1 8 0',
    economy:
      'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 9.5C9 8.4 10.3 8 12 8s3 .5 3 1.5S13.700 11 12 11s-3 .6-3 1.700S10.300 14.500 12 14.500s3-.4 3-1.500M12 6.500V8M12 14.500V16',
    automod: 'M12 3l8 3v5c0 5-3.5 8.5-8 10-4.5-1.5-8-5-8-10V6zM8 12l3 3 5-6',
    arcade:
      'M6 8h12a3 3 0 0 1 3 3v3a3 3 0 0 1-5.500 1.700L15 15H9l-.5.700A3 3 0 0 1 3 14v-3a3 3 0 0 1 3-3zM8 10.500v3M6.500 12h3M16 11.500h.01M18 13h.01',
    fishing: 'M12 3v11a3.500 3.500 0 1 1-3.500-3.500M6 10.500h3',
    updates: 'M12 4v11M7.500 10.500L12 15l4.500-4.500M5 19h14',
    whatsnew: 'M12 3l2.600 5.500 6 .8-4.400 4.200 1.100 6L12 16.600 6.700 19.500l1.100-6L3.400 9.300l6-.8z',
    leavers: 'M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3',
    inactive: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2',
    music: 'M9 18V5l12-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM21 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
    activity: 'M3 12h4l3-8 4 16 3-8h4',
    lists: 'M8 6h13M8 12h13M8 18h13M3.500 6h.01M3.500 12h.01M3.500 18h.01',
    permissions: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v10H5zM12 15v2',
    commands: 'M4 6l6 6-6 6M12 18h8',
    setup:
      'M14.700 6.300a1 1 0 0 0 0 1.400l1.600 1.600a1 1 0 0 0 1.400 0l3.770-3.770a6 6 0 0 1-7.940 7.940l-6.910 6.910a2.120 2.120 0 0 1-3-3l6.910-6.910a6 6 0 0 1 7.940-7.940z',
    images: 'M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15.500 9.500h.01',
    rolemenus:
      'M20.600 13.400 13.400 20.600a2 2 0 0 1-2.800 0L3 13V3h10l7.600 7.600a2 2 0 0 1 0 2.800zM7.500 7.500h.01',
    checkup: 'M3 12h4l2-5 4 10 2-5h6',
    access: 'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM2 21v-1a6 6 0 0 1 12 0v1M16 3.5a4 4 0 0 1 0 7M18 14a5 5 0 0 1 4 5v2',
    support: 'M14.7 6.3a4 4 0 0 0-5.4 5.2L3 17.8V21h3.2l6.3-6.3a4 4 0 0 0 5.2-5.4l-2.6 2.6-2.4-.6-.6-2.4z',
    switch: 'M7 7h11l-3-3M17 17H6l3 3',
    servers: 'M4 4h16v6H4zM4 14h16v6H4zM7 7h.01M7 17h.01',
    bot: 'M12 3v3M6 6h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2zM9 12h.01M15 12h.01M9 16h6',
    help: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .8-1 1.5V14M12 17h.01',
    more: 'M5 12h.01M12 12h.01M19 12h.01',
    panels: 'M4 4h16v16H4zM4 10h16M10 10v10',
    build: 'M14 4h6v6h-6zM4 14h6v6H4zM10 17h4a3 3 0 0 0 3-3v-4',
    autoroles: 'M15 19v-1a5 5 0 0 0-10 0v1M10 10a3.500 3.500 0 1 0 0-7 3.500 3.500 0 0 0 0 7zM19 8v6M16 11h6',
    alerts: 'M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.300 21a1.940 1.940 0 0 0 3.400 0',
  };
  function icon(name) {
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('stroke', 'currentColor');
    svg.setAttribute('stroke-width', '1.8');
    svg.setAttribute('stroke-linecap', 'round');
    svg.setAttribute('stroke-linejoin', 'round');
    svg.setAttribute('aria-hidden', 'true');
    // a page with no icon of its own gets none (an empty path printed an error for each one)
    if (ICONS[name]) {
      const p = document.createElementNS(SVG, 'path');
      p.setAttribute('d', ICONS[name]);
      svg.append(p);
    }
    return svg;
  }
  const app = document.getElementById('app');
  const call = (name, args) => window.GB.call(name, args);
  const S = {
    names: {},
    o: null,
    page: 'home',
    guild: null,
    open: null,
    topic: 'start',
    find: '',
    step: 0,
    timer: null,
  };

  // Small helpers
  function toast(text, bad) {
    const t = h('div', { class: bad ? 'toast bad' : 'toast' }, text);
    document.getElementById('toasts').append(t);
    setTimeout(() => t.remove(), bad ? 7000 : 3500);
    pupSays(bad ? 'Uh oh.' : String(text).length < 40 ? text : 'Woof! Done.');
  }
  /** The corner mascot says something in a speech bubble. */
  let pupTimer;
  function pupSays(text) {
    const bubble = document.querySelector('.pup-bubble'),
      dog = document.querySelector('.pup-corner .dog');
    if (!bubble || !dog) return;
    bubble.textContent = text;
    bubble.classList.add('show');
    dog.classList.remove('bark');
    void dog.offsetWidth;
    dog.classList.add('bark');
    clearTimeout(pupTimer);
    pupTimer = setTimeout(() => bubble.classList.remove('show'), 2200);
  }
  /** Runs something slow from a button: the button waits, and a failure is shown as a sentence. */
  async function busy(btn, work) {
    const label = btn.textContent;
    btn.disabled = true;
    btn.textContent = 'Working…';
    try {
      return await work();
    } catch (e) {
      toast(e.message, true);
      return undefined;
    } finally {
      btn.disabled = false;
      btn.textContent = label;
    }
  }
  // The look: there is one, the Good Boy theme (a supporter's own colors go over it); and how much moves. Kept on this device.
  const LOOKS = [['goodboy', 'Good Boy']];
  const lookNow = () => document.documentElement.dataset.look || 'goodboy';
  const motionNow = () => (document.documentElement.dataset.motion === 'less' ? 'less' : 'full');
  function setLook(v) {
    if (!LOOKS.some(([id]) => id === v)) return;
    try {
      localStorage.setItem('gb-look', v);
    } catch {
      /* not kept */
    }
    document.documentElement.dataset.look = v;
    S.enter = true;
    draw();
  }
  function setMotion(v) {
    try {
      localStorage.setItem('gb-motion', v);
    } catch {
      /* not kept */
    }
    if (v === 'less') document.documentElement.dataset.motion = 'less';
    else delete document.documentElement.dataset.motion;
    draw();
  }
  // The Good Boy theme is dark; a supporter who wants a light page picks light colors of their own.
  function theme() {
    document.documentElement.dataset.theme = 'dark';
  }
  // Your own theme: a perk for paid supporters. Five colors and four style choices are picked; everything else is
  // worked out from them, and text is checked against what it sits on so every box, menu and switch stays readable.
  const OWN_VARS = [
    '--bg',
    '--panel',
    '--raised',
    '--field',
    '--line',
    '--ink',
    '--ink-2',
    '--ink-3',
    '--accent',
    '--accent-ink',
    '--accent-soft',
    '--accent-hi',
    '--line-2',
    '--hover',
    '--side',
    '--side-phone',
    '--navy',
    '--sky',
    '--sky-soft',
    '--glow',
    '--ring',
    '--good',
    '--warn',
    '--bad',
    '--text',
    '--r-lg',
    '--r',
    '--r-sm',
    '--r-xs',
    '--shadow-hard',
    '--shadow-hard-up',
    '--shadow-hard-down',
    'color-scheme',
  ];
  const OWN_ATTRS = ['data-own-backdrop', 'data-own-buttons'];
  const OWN_PRESETS = [
    [
      'Good Boy',
      {
        accent: '#ffd84a',
        accent2: '#8cc4ff',
        bg: '#13102e',
        panel: '#1d1947',
        ink: '#f7f3ea',
        backdrop: 'paws',
        corners: 'soft',
        font: 'standard',
        buttons: 'pop',
      },
    ],
    [
      'Bubblegum',
      {
        accent: '#ff7ad9',
        accent2: '#9b8cff',
        bg: '#1c1424',
        panel: '#2a1d36',
        ink: '#fff0fa',
        backdrop: 'dots',
        corners: 'round',
        font: 'rounded',
        buttons: 'pop',
      },
    ],
    [
      'Ocean',
      {
        accent: '#3ee0d0',
        accent2: '#4f9dff',
        bg: '#071a2b',
        panel: '#0e2a42',
        ink: '#e6f6ff',
        backdrop: 'glow',
        corners: 'soft',
        font: 'standard',
        buttons: 'flat',
      },
    ],
    [
      'Forest',
      {
        accent: '#7be495',
        accent2: '#e6c36a',
        bg: '#0d1a12',
        panel: '#15281c',
        ink: '#ecf7ee',
        backdrop: 'glow',
        corners: 'soft',
        font: 'standard',
        buttons: 'flat',
      },
    ],
    [
      'Sunset',
      {
        accent: '#ff9a4d',
        accent2: '#ff5e8a',
        bg: '#24111f',
        panel: '#35182c',
        ink: '#fff1e8',
        backdrop: 'glow',
        corners: 'round',
        font: 'rounded',
        buttons: 'pop',
      },
    ],
    [
      'Arcade',
      {
        accent: '#39ff88',
        accent2: '#ff3df2',
        bg: '#0a0614',
        panel: '#160d28',
        ink: '#f1ecff',
        backdrop: 'dots',
        corners: 'sharp',
        font: 'typewriter',
        buttons: 'pop',
      },
    ],
    [
      'Midnight',
      {
        accent: '#e8e8f0',
        accent2: '#8f9bff',
        bg: '#0b0b0f',
        panel: '#16161d',
        ink: '#f2f2f7',
        backdrop: 'plain',
        corners: 'soft',
        font: 'standard',
        buttons: 'flat',
      },
    ],
    [
      'Cherry Blossom',
      {
        accent: '#d63a72',
        accent2: '#8a5cf6',
        bg: '#fbeef3',
        panel: '#ffffff',
        ink: '#2b1a24',
        backdrop: 'paws',
        corners: 'round',
        font: 'rounded',
        buttons: 'flat',
      },
    ],
    [
      'Lemonade',
      {
        accent: '#ffcc00',
        accent2: '#2f80ed',
        bg: '#fff8dc',
        panel: '#ffffff',
        ink: '#1f1a05',
        backdrop: 'dots',
        corners: 'round',
        font: 'standard',
        buttons: 'pop',
      },
    ],
    [
      'Paper',
      {
        accent: '#2f6fed',
        accent2: '#e4407a',
        bg: '#f4f1ea',
        panel: '#fffdf8',
        ink: '#23201c',
        backdrop: 'plain',
        corners: 'sharp',
        font: 'typewriter',
        buttons: 'flat',
      },
    ],
  ];
  const OWN_DEFAULT = OWN_PRESETS[1][1];
  const OWN_CHOICES = {
    backdrop: [
      ['glow', 'Glow'],
      ['paws', 'Paw prints'],
      ['dots', 'Dots'],
      ['plain', 'Plain'],
    ],
    corners: [
      ['soft', 'Soft'],
      ['sharp', 'Sharp'],
      ['round', 'Round'],
    ],
    font: [
      ['standard', 'Standard'],
      ['rounded', 'Rounded'],
      ['typewriter', 'Typewriter'],
    ],
    buttons: [
      ['pop', 'Pop'],
      ['flat', 'Flat'],
    ],
  };
  const rgb = (hex) => {
    const n = parseInt(String(hex).slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  };
  const hex = (c) =>
    '#' +
    c
      .map((v) =>
        Math.round(Math.max(0, Math.min(255, v)))
          .toString(16)
          .padStart(2, '0'),
      )
      .join('');
  const mix = (a, b, t) => {
    const x = rgb(a),
      y = rgb(b);
    return hex(x.map((v, i) => v + (y[i] - v) * t));
  };
  const alpha = (a, t) => `rgba(${rgb(a).join(',')},${t})`;
  const light = (a) => {
    const [r, g, b] = rgb(a).map((v) => {
      v /= 255;
      return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const paid = () => !!(S.o && S.o.perks && S.o.perks.own_colours);
  const isHex = (v) => /^#[0-9a-f]{6}$/i.test(String(v || ''));
  const contrast = (a, b) => {
    const [x, y] = [light(a), light(b)].sort((p, q) => q - p);
    return (x + 0.05) / (y + 0.05);
  };
  /** `fg`, moved toward white or black just far enough to reach `min` contrast on `bg`. */
  function readable(fg, bg, min) {
    if (contrast(fg, bg) >= min) return fg;
    const toward = light(bg) < 0.4 ? '#ffffff' : '#000000';
    for (let t = 0.1; t <= 1.0001; t += 0.1) {
      const c = mix(fg, toward, t);
      if (contrast(c, bg) >= min) return c;
    }
    return toward;
  }
  /** The theme's colors filled in and made readable: the page, cards and boxes always carry legible text. */
  function themeColours(raw) {
    const c = Object.assign({}, OWN_DEFAULT, raw);
    for (const k of ['accent', 'accent2', 'bg', 'panel', 'ink']) if (!isHex(c[k])) c[k] = OWN_DEFAULT[k];
    const notes = [];
    const ink = readable(c.ink, c.panel, 7);
    if (ink !== c.ink) notes.push('text on cards');
    // the page behind the cards follows the text: if the text can't be read on it, it's shaded until it can
    let bg = c.bg;
    if (contrast(ink, bg) < 4.5) {
      const toward = light(ink) > 0.4 ? '#000000' : '#ffffff';
      for (let t = 0.1; t <= 1.0001 && contrast(ink, bg) < 4.5; t += 0.1) bg = mix(c.bg, toward, t);
      notes.push('the background');
    }
    return { ...c, ink, bg, notes };
  }
  function ownColours(preview) {
    const raw = preview || (S.o && S.o.prefs.colours),
      root = document.documentElement,
      st = root.style;
    const on = !!raw && (preview ? true : raw.on && paid());
    for (const k of OWN_VARS) st.removeProperty(k);
    for (const a of OWN_ATTRS) root.removeAttribute(a);
    root.toggleAttribute('data-own-colours', on);
    if (!on) return null;
    const c = themeColours(raw);
    const dark = light(c.panel) < 0.4;
    const pageDark = light(c.bg) < 0.4;
    const sky = readable(c.accent2, c.panel, 3);
    const R = { sharp: [6, 5, 4, 3], soft: [20, 16, 11, 7], round: [28, 22, 999, 12] }[c.corners] || [20, 16, 11, 7];
    const pop = c.buttons !== 'flat';
    const navy = pageDark ? mix(c.bg, '#000000', 0.55) : mix(c.ink, c.bg, 0.25);
    const set = {
      '--bg': c.bg,
      '--panel': c.panel,
      '--raised': mix(c.panel, c.ink, dark ? 0.07 : 0.04),
      // boxes, menus and switch tracks sit on cards, so they are a shade of the card, never of the page
      '--field': dark ? mix(c.panel, '#000000', 0.32) : mix(c.panel, c.ink, 0.045),
      '--line': alpha(c.ink, dark ? 0.13 : 0.14),
      '--line-2': alpha(c.ink, dark ? 0.24 : 0.26),
      '--ink': c.ink,
      '--ink-2': readable(mix(c.ink, c.panel, 0.28), c.panel, 4.5),
      '--ink-3': readable(mix(c.ink, c.panel, 0.45), c.panel, 3),
      '--accent': c.accent,
      '--accent-soft': alpha(c.accent, dark ? 0.16 : 0.14),
      '--accent-ink': contrast('#ffffff', c.accent) >= contrast('#0b0b12', c.accent) ? '#ffffff' : '#0b0b12',
      '--accent-hi': mix(c.accent, dark ? '#ffffff' : '#000000', 0.15),
      '--hover': alpha(c.ink, 0.07),
      '--side': mix(c.bg, c.panel, 0.35),
      '--side-phone': mix(c.panel, c.ink, 0.03),
      '--navy': navy,
      '--sky': sky,
      '--sky-soft': alpha(sky, 0.16),
      '--glow': alpha(c.accent2, pageDark ? 0.24 : 0.18),
      '--ring': `0 0 0 3px ${alpha(sky, 0.3)}`,
      '--good': readable(dark ? '#62f0b4' : '#137a52', c.panel, 4.5),
      '--warn': readable(dark ? '#ffb057' : '#a85800', c.panel, 4.5),
      '--bad': readable(dark ? '#ff6b7d' : '#c2263d', c.panel, 4.5),
      '--text': {
        rounded: "'Nunito', 'Varela Round', ui-rounded, 'SF Pro Rounded', 'Segoe UI', system-ui, sans-serif",
        typewriter: "ui-monospace, 'Cascadia Mono', 'SF Mono', Consolas, 'Courier New', monospace",
      }[c.font],
      '--r-lg': `${R[0]}px`,
      '--r': `${R[1]}px`,
      '--r-sm': `${R[2] === 999 ? 14 : R[2]}px`,
      '--r-xs': `${R[3]}px`,
      '--shadow-hard': pop ? `3px 3px 0 ${navy}` : 'none',
      '--shadow-hard-up': pop ? `5px 5px 0 ${navy}` : `0 6px 18px ${alpha('#000000', pageDark ? 0.3 : 0.08)}`,
      '--shadow-hard-down': pop ? `1px 1px 0 ${navy}` : 'none',
      'color-scheme': dark ? 'dark' : 'light',
    };
    for (const [k, v] of Object.entries(set)) if (v) st.setProperty(k, v);
    root.setAttribute('data-own-backdrop', c.backdrop);
    root.setAttribute('data-own-buttons', pop ? 'pop' : 'flat');
    return c;
  }
  async function setColours(patch, msg) {
    try {
      await call('prefs_set', { patch: { colours: patch } });
      await refresh();
      draw();
      if (msg) toast(msg);
    } catch (e) {
      toast(e.message, true);
    }
  }
  /** A small picture of the app in a theme: a side menu, a card with text, a box, a switch and a button. */
  function themeMini(p) {
    const c = themeColours(p);
    const dark = light(c.panel) < 0.4;
    const field = dark ? mix(c.panel, '#000000', 0.32) : mix(c.panel, c.ink, 0.045);
    const accInk = contrast('#ffffff', c.accent) >= contrast('#0b0b12', c.accent) ? '#ffffff' : '#0b0b12';
    return h(
      'span',
      {
        class: `tmini corners-${c.corners}`,
        style: `--b:${c.bg};--p:${c.panel};--i:${c.ink};--a:${c.accent};--a2:${c.accent2};--f:${field};--ai:${accInk}`,
        'aria-hidden': 'true',
      },
      h('i', { class: 'tm-side' }),
      h(
        'i',
        { class: 'tm-card' },
        h('b', {}),
        h('i', { class: 'tm-line' }),
        h('i', { class: 'tm-box' }),
        h('i', { class: 'tm-btn' }),
      ),
    );
  }
  function coloursCard() {
    const o = S.o,
      c = Object.assign({}, OWN_DEFAULT, o.prefs.colours || {});
    if (!paid()) {
      return h(
        'div',
        { class: 'card own-colours locked', id: 'own-colours' },
        h(
          'div',
          { class: 'row' },
          h(
            'div',
            { class: 'text' },
            h('h2', {}, 'Your own theme ', h('span', { class: 'tag' }, 'Supporter')),
            h(
              'p',
              { class: 'muted' },
              'Supporters pick a ready-made theme or build their own: colors, backdrop, corners, font and button style, on the app and the phone and web dashboard.',
            ),
          ),
          h(
            'button',
            {
              class: 'btn',
              type: 'button',
              onclick: (e) => busy(e.currentTarget, () => call('open', { what: 'supporter' })),
            },
            'Become a supporter',
          ),
        ),
        h(
          'div',
          { class: 'tgallery locked' },
          OWN_PRESETS.slice(0, 6).map(([n, p]) => h('span', { class: 'tpick' }, themeMini(p), h('span', {}, n))),
        ),
      );
    }
    const note = h('p', { class: 'muted small tnote', 'aria-live': 'polite' });
    const live = (patch) => {
      Object.assign(c, patch);
      const used = ownColours(c);
      note.textContent =
        used && used.notes.length ? `To keep things readable, Good Boy adjusted ${listed(used.notes)}.` : '';
    };
    const save = (patch) => setColours({ ...patch, on: true });
    const pick = (key, label) =>
      h(
        'label',
        { class: 'own-pick' },
        h('input', {
          type: 'color',
          value: c[key],
          oninput: (e) => live({ [key]: e.target.value }),
          onchange: (e) => save({ [key]: e.target.value }),
        }),
        h('span', {}, label),
      );
    const choice = (key, label) =>
      h(
        'div',
        { class: 'tchoice' },
        h('span', { class: 'muted small' }, label),
        h(
          'div',
          { class: 'seg', role: 'group', 'aria-label': label },
          OWN_CHOICES[key].map(([v, l]) =>
            h('button', { type: 'button', 'aria-pressed': String(c[key] === v), onclick: () => save({ [key]: v }) }, l),
          ),
        ),
      );
    const same = (p) => ['accent', 'accent2', 'bg', 'panel', 'ink'].every((k) => String(c[k]).toLowerCase() === p[k]);
    const on = !!(o.prefs.colours && o.prefs.colours.on);
    queueMicrotask(() => live({}));
    return h(
      'div',
      { class: 'card own-colours', id: 'own-colours' },
      h(
        'div',
        { class: 'row' },
        h(
          'div',
          { class: 'text' },
          h('h2', {}, 'Your own theme ', h('span', { class: 'tag' }, 'Supporter')),
          h(
            'p',
            { class: 'muted' },
            'Thanks for supporting Good Boy. Pick a theme, then make it yours. It shows on the app and the phone and web dashboard.',
          ),
        ),
        h('input', {
          type: 'checkbox',
          class: 'toggle',
          role: 'switch',
          'aria-label': 'Use my own theme',
          checked: on ? true : null,
          onchange: (e) =>
            setColours(
              { on: e.target.checked },
              e.target.checked ? 'Your theme is on.' : 'Back to the Good Boy theme.',
            ),
        }),
      ),
      h('h3', { class: 'tsub' }, 'Themes'),
      h(
        'div',
        { class: 'tgallery' },
        OWN_PRESETS.map(([n, p]) =>
          h(
            'button',
            {
              type: 'button',
              class: 'tpick',
              'aria-pressed': String(on && same(p)),
              onclick: () => setColours(Object.assign({ on: true }, p), `${n} theme on.`),
            },
            themeMini(p),
            h('span', {}, n),
          ),
        ),
      ),
      h('h3', { class: 'tsub' }, 'Colors'),
      h(
        'div',
        { class: 'own-picks' },
        pick('accent', 'Accent'),
        pick('accent2', 'Second color'),
        pick('bg', 'Background'),
        pick('panel', 'Cards'),
        pick('ink', 'Text'),
      ),
      note,
      h('h3', { class: 'tsub' }, 'Style'),
      h(
        'div',
        { class: 'tchoices' },
        choice('backdrop', 'Backdrop'),
        choice('corners', 'Corners'),
        choice('font', 'Font'),
        choice('buttons', 'Buttons'),
      ),
      h(
        'div',
        { class: 'btns' },
        h(
          'button',
          {
            class: 'btn quiet small',
            type: 'button',
            onclick: () => setColours({ reset: true }, 'Theme put back to the first one.'),
          },
          'Reset',
        ),
      ),
    );
  }
  function ago(ms) {
    const m = Math.max(0, Math.round((Date.now() - ms) / 60000));
    if (m < 1) return 'less than a minute';
    if (m < 60) return m === 1 ? '1 minute' : `${m} minutes`;
    const hr = Math.floor(m / 60);
    if (hr < 48) return hr === 1 ? '1 hour' : `${hr} hours`;
    return `${Math.floor(hr / 24)} days`;
  }
  const listed = (names) =>
    names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;
  const plural = (n, one, many) => `${n.toLocaleString()} ${n === 1 ? one : many}`;
  function stateLine(live) {
    if (live.phase === 'online') return ['on', `Online as ${live.name}`];
    if (live.phase === 'starting') return ['busy', 'Starting…'];
    if (live.phase === 'problem') return ['bad', 'Stopped: needs attention'];
    return ['', 'Stopped'];
  }
  async function refresh() {
    S.o = await call('overview');
    try {
      S.upd = await call('update_status');
    } catch {
      /* an older host */
    }
    // the app's bots (one app can run several); the web dashboard is always one bot's own
    if (!window.GB.web) {
      try {
        S.bots = await call('bots_view');
      } catch {
        S.bots = null;
      }
    }
    theme();
    ownColours();
    return S.o;
  }
  /** More than one bot runs in this app (the switcher and the move button only show then). */
  const manyBots = () => !window.GB.web && !!(S.bots && S.bots.bots.length > 1);
  const PHASE_DOT = { online: 'on', starting: 'busy', problem: 'bad', stopped: '' };
  async function showBot(id) {
    try {
      await call('bot_switch', { id });
      S.guild = null;
      S.open = null;
      S.step = 0;
      S.who = null;
      S.setup = null;
      S.enter = true;
      await refresh();
      draw();
    } catch (e) {
      toast(e.message, true);
    }
  }
  /** The bot switcher at the top of the sidebar. Only there when the app runs more than one bot. */
  /** The server switcher in the sidebar: chosen once, used by every page. On a phone each page shows its own. */
  function serverPicker() {
    if (window.GB.web && S.o && S.o.web && (S.o.web.support || S.o.web.staff_only)) return null;
    const list = S.serverList || [];
    const box = h('div', { class: 'srvpick' });
    const fill = (servers) => {
      S.serverList = servers;
      if (!servers.length) return box.replaceChildren();
      const g = servers.find((x) => x.id === S.guild) || servers[0];
      S.guild = g.id;
      box.replaceChildren(
        h('label', { for: 'srvpick', class: 'lbl small' }, 'Server'),
        servers.length > 1
          ? h(
              'select',
              {
                id: 'srvpick',
                onchange: (e) => {
                  S.guild = e.target.value;
                  draw();
                },
              },
              servers.map((x) => h('option', { value: x.id, selected: x.id === g.id }, x.name)),
            )
          : h('div', { id: 'srvpick', class: 'srvpick-one' }, g.name),
      );
    };
    if (list.length) fill(list);
    if (!S.serverAsked || Date.now() - S.serverAsked > 30000) {
      S.serverAsked = Date.now();
      call('servers')
        .then((servers) => {
          const changed =
            JSON.stringify(servers.map((x) => [x.id, x.name])) !== JSON.stringify(list.map((x) => [x.id, x.name]));
          if (changed) fill(servers);
        })
        .catch(() => {});
    }
    return box;
  }
  function botPicker() {
    if (!manyBots()) return null;
    const now = S.bots.bots.find((b) => b.showing) || S.bots.bots[0];
    return h(
      'div',
      { class: 'botpick' },
      h('label', { for: 'botpick', class: 'lbl small' }, 'Bot'),
      h(
        'div',
        { class: 'botpick-row' },
        h('span', { class: `dot ${PHASE_DOT[now.phase] || ''}`, 'aria-hidden': 'true' }),
        h(
          'select',
          { id: 'botpick', 'aria-label': 'Which bot', onchange: (e) => showBot(e.target.value) },
          S.bots.bots.map((b) =>
            h('option', { value: b.id, selected: b.showing }, b.set_up ? b.name : `${b.name} (not set up)`),
          ),
        ),
      ),
    );
  }
  /** A confirmation that sits where the button was, so nothing pops over the page. */
  function confirmInline(btn, question, yes, work) {
    const row = h(
      'div',
      { class: 'btns' },
      h('span', { class: 'small muted confirm-q' }, question),
      h(
        'button',
        {
          class: 'btn danger',
          type: 'button',
          onclick: async (e) => {
            await busy(e.target, work);
          },
        },
        yes,
      ),
      h('button', { class: 'btn quiet', type: 'button', onclick: () => row.replaceWith(btn) }, 'Cancel'),
    );
    btn.replaceWith(row);
    row.querySelector('.btn.quiet').focus();
  }

  // First run
  function wizard() {
    const o = S.o;
    const steps = ['What would you like?', 'Your data', 'Your bot', 'Ready'];
    const bar = h(
      'div',
      { class: 'steps', role: 'img', 'aria-label': `Step ${S.step + 1} of ${steps.length}` },
      steps.map((_, i) => h('i', { class: i <= S.step ? 'done' : '' })),
    );
    const next = (n) => {
      S.step = n;
      draw();
    };
    let body;
    if (S.step === 0) {
      const pick = (key, value) => async () => {
        try {
          await call('prefs_set', { patch: { [key]: value } });
          await refresh();
          draw();
        } catch (e) {
          toast(e.message, true);
        }
      };
      const choice = (key, value, title, sub, off) =>
        h(
          'button',
          {
            class: 'choice',
            type: 'button',
            disabled: !!off,
            'aria-pressed': String(o.prefs[key] === value),
            onclick: pick(key, value),
          },
          h('b', {}, title),
          h('span', {}, off || sub),
        );
      body = [
        h('img', { class: 'hello pup-logo', src: 'mascot.png', alt: '', width: 72, height: 72 }),
        h(
          'div',
          { class: 'head' },
          h('h1', {}, 'Welcome to Good Boy'),
          h('p', { class: 'muted' }, 'Pick what you want on this computer. You can add the rest later.'),
        ),
        h(
          'div',
          { class: 'choices' },
          choice('parts', 'bot', 'Discord bot', 'Levels, money and more for your servers'),
          choice('parts', 'clipper', 'Clipping software', '', 'Not in this build yet'),
          choice('parts', 'both', 'Both', '', 'Not in this build yet'),
        ),
        h(
          'div',
          { class: 'stack' },
          h('h3', {}, 'Where will the bot run?'),
          h(
            'div',
            { class: 'choices two' },
            choice('place', 'pc', 'This PC', 'Online while this app is open'),
            choice('place', 'host', 'A web host', 'Online all the time'),
          ),
        ),
        o.prefs.place === 'host'
          ? h(
              'p',
              { class: 'note' },
              'Setting up on a host is done with the small no-window version of Good Boy; the guide has the steps under "Running on a web host". You can finish setting up on this PC now and move later: your data is one folder.',
            )
          : null,
        h(
          'div',
          { class: 'row end' },
          h('button', { class: 'btn', type: 'button', onclick: () => next(1) }, 'Continue'),
        ),
      ];
    } else if (S.step === 1) {
      const done = (r) => {
        S.setup = r;
        next(2);
      };
      const go = (copy) => (e) =>
        busy(e.target, async () => {
          const r = await call('setup_data', { copy });
          await refresh();
          done(r);
        });
      if (o.data) {
        body = [
          h(
            'div',
            { class: 'head' },
            h('h1', {}, 'Your data is here'),
            h(
              'p',
              { class: 'muted' },
              `Good Boy already has data on this computer: ${plural(o.data.servers, 'server', 'servers')} and ${plural(o.data.records, 'saved record', 'saved records')}. It is kept as it is.`,
            ),
          ),
          h(
            'div',
            { class: 'row end' },
            h('button', { class: 'btn quiet', type: 'button', onclick: () => next(0) }, 'Back'),
            h('button', { class: 'btn', type: 'button', onclick: () => next(2) }, 'Continue'),
          ),
        ];
      } else if (o.old_data) {
        body = [
          h(
            'div',
            { class: 'head' },
            h('h1', {}, 'Good Boy version 3 was found'),
            h(
              'p',
              { class: 'muted' },
              `It has ${plural(o.old_data.servers || 0, 'server', 'servers')} and ${plural(o.old_data.records || 0, 'saved record', 'saved records')} (levels, coins, settings and more).`,
            ),
          ),
          h(
            'p',
            { class: 'note' },
            'Copying only reads the version 3 data. Nothing there is changed, and Good Boy version 3 keeps working as before.',
          ),
          h(
            'div',
            { class: 'row end' },
            h('button', { class: 'btn quiet', type: 'button', onclick: () => next(0) }, 'Back'),
            h('button', { class: 'btn quiet', type: 'button', onclick: go(false) }, 'Start fresh instead'),
            h('button', { class: 'btn', type: 'button', onclick: go(true) }, 'Copy my data across'),
          ),
        ];
      } else {
        body = [
          h(
            'div',
            { class: 'head' },
            h('h1', {}, 'A fresh start'),
            h(
              'p',
              { class: 'muted' },
              'No version 3 data was found on this computer, so Good Boy starts with a clean slate.',
            ),
          ),
          h('p', { class: 'small muted' }, `Your data will be kept in ${o.data_folder}`),
          h(
            'div',
            { class: 'row end' },
            h('button', { class: 'btn quiet', type: 'button', onclick: () => next(0) }, 'Back'),
            h('button', { class: 'btn', type: 'button', onclick: go(false) }, 'Continue'),
          ),
        ];
      }
    } else if (S.step === 2) {
      const copied =
        S.setup && S.setup.how === 'copied'
          ? h(
              'p',
              { class: 'msg good' },
              `Copied across: ${plural(S.setup.servers, 'server', 'servers')}, ${plural(S.setup.settings, 'setting', 'settings')} and ${plural(S.setup.records, 'saved record', 'saved records')}.`,
            )
          : null;
      const input = h('input', {
        type: 'password',
        id: 'wtoken',
        autocomplete: 'off',
        spellcheck: 'false',
        placeholder: 'Paste the token here',
      });
      const save = (e) =>
        busy(e.target, async () => {
          const who = await call('token_save', { token: input.value });
          input.value = '';
          S.who = who;
          await refresh();
          next(3);
        });
      body = [
        copied,
        h(
          'div',
          { class: 'head' },
          h('h1', {}, 'Connect your bot'),
          h(
            'p',
            { class: 'muted' },
            "Paste your bot's token. Good Boy checks it with Discord, then your computer keeps it safe.",
          ),
        ),
        h(
          'p',
          { class: 'note warn' },
          'Two programs cannot run the same bot at once. If Good Boy version 3 is running this bot, close it first, or this one cannot connect.',
        ),
        o.token_saved ? h('p', { class: 'msg good' }, 'A bot token is already saved on this computer.') : null,
        h(
          'div',
          { class: 'field' },
          h('label', { for: 'wtoken' }, 'Bot token'),
          input,
          h('span', { class: 'hint' }, `Kept in ${o.secret_store}. It is never shown again.`),
        ),
        h(
          'div',
          { class: 'row' },
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: () => call('open', { what: 'developers' }).catch((e) => toast(e.message, true)),
            },
            "Open Discord's developer page",
          ),
          h(
            'div',
            { class: 'btns' },
            h(
              'button',
              { class: 'btn quiet', type: 'button', onclick: () => next(3) },
              o.token_saved ? 'Keep the saved one' : 'Do this later',
            ),
            h('button', { class: 'btn', type: 'button', onclick: save }, 'Check and save'),
          ),
        ),
      ];
    } else {
      const finish = (start) => (e) =>
        busy(e.target, async () => {
          await call('prefs_set', { patch: { setup_done: true } });
          if (start) await call('bot_start');
          await refresh();
          S.page = 'home';
          draw();
          if (!S.o.prefs.toured) setTimeout(() => window.GBTour.offer(), 500);
        });
      body = [
        h(
          'div',
          { class: 'head' },
          h('h1', {}, "You're set up"),
          h(
            'p',
            { class: 'muted' },
            S.who
              ? `Discord recognized the token: it belongs to ${S.who.name}.`
              : o.token_saved
                ? 'Your bot token is saved.'
                : 'You can add the bot token any time in Settings.',
          ),
        ),
        h('p', { class: 'muted' }, 'The Help page has a guide for everything in this app.'),
        h(
          'div',
          { class: 'row end' },
          o.token_saved
            ? h('button', { class: 'btn quiet', type: 'button', onclick: finish(false) }, 'Finish without starting')
            : null,
          h(
            'button',
            { class: 'btn', type: 'button', onclick: finish(o.token_saved) },
            o.token_saved ? 'Start the bot' : 'Finish',
          ),
        ),
      ];
    }
    const others = manyBots() ? S.bots.bots.filter((b) => !b.showing && b.set_up) : [];
    const back = others.length
      ? h(
          'p',
          { class: 'small muted wiz-back' },
          'Setting up another bot. ',
          h(
            'button',
            { class: 'linkish', type: 'button', onclick: () => showBot(others[0].id) },
            `Back to ${others[0].name}`,
          ),
        )
      : null;
    app.replaceChildren(h('div', { class: 'wizard' }, h('div', { class: 'card' }, back, bar, body)));
  }

  // Pages
  // Home, like Good Boy version 3's: the numbers with two weeks of history, what needs you, your tools and what just happened
  const SVGNS = 'http://www.w3.org/2000/svg';
  function svgEl(tag, attrs) {
    const e = document.createElementNS(SVGNS, tag);
    for (const [k, v] of Object.entries(attrs || {})) e.setAttribute(k, String(v));
    return e;
  }
  /** A line with a soft fill and a dot at the newest point. `points`: numbers, null where nothing was counted. */
  function sparkline(points, label) {
    const W = 200,
      H = 40,
      P = 3;
    const vals = points.map((v, i) => [i, v]).filter(([, v]) => v != null);
    const svg = svgEl('svg', { viewBox: `0 0 ${W} ${H}`, class: 'spark', role: 'img', 'aria-label': label || '' });
    if (vals.length < 2) {
      svg.classList.add('empty');
      return svg;
    }
    const ys = vals.map(([, v]) => v);
    let lo = Math.min(...ys),
      hi = Math.max(...ys);
    if (hi === lo) {
      hi += 1;
      lo = Math.max(0, lo - 1);
    }
    const n = Math.max(1, points.length - 1);
    const xy = vals.map(([i, v]) => [P + (i / n) * (W - 2 * P), H - P - ((v - lo) / (hi - lo)) * (H - 2 * P)]);
    const line = xy.map(([x, y], i) => `${i ? 'L' : 'M'}${x.toFixed(1)},${y.toFixed(1)}`).join('');
    svg.append(
      svgEl('path', {
        d: `${line}L${xy[xy.length - 1][0].toFixed(1)},${H}L${xy[0][0].toFixed(1)},${H}Z`,
        class: 'spark-fill',
      }),
      svgEl('path', { d: line, class: 'spark-line' }),
    );
    const [ex, ey] = xy[xy.length - 1];
    svg.append(svgEl('circle', { cx: ex.toFixed(1), cy: ey.toFixed(1), r: 2.6, class: 'spark-dot' }));
    return svg;
  }
  /** Hourly points become one per day: messages add up, voice takes the day's peak, members the day's last count. */
  function daily(points, from, hourMs, how) {
    const out = new Map();
    points.forEach((v, i) => {
      const day = new Date(from + i * hourMs).toDateString();
      const was = out.get(day);
      if (v == null) {
        if (!out.has(day)) out.set(day, null);
        return;
      }
      out.set(day, how === 'sum' ? (was ?? 0) + v : how === 'max' ? Math.max(was ?? 0, v) : v);
    });
    return [...out.values()];
  }
  // Small charts the data pages share
  /** Bars, one per value. `bits`: [{ value, tip }]; `ends`: words under the left and right ends (and the middle). */
  function barChart(bits, label, ends, colour) {
    const top = Math.max(1, ...bits.map((b) => b.value || 0));
    return [
      h(
        'div',
        { class: 'modchart', style: `--n:${bits.length}`, role: 'img', 'aria-label': label },
        bits.map((b) =>
          h(
            'div',
            { class: 'modbar', title: b.tip },
            h(
              'div',
              { class: 'modstack', style: `height:${Math.round(((b.value || 0) / top) * 100)}%` },
              b.value ? h('i', { style: `flex:1;background:${b.colour || colour || 'var(--accent)'}` }) : null,
            ),
          ),
        ),
      ),
      ends
        ? h(
            'div',
            { class: 'modaxis muted small' },
            ends.map((e) => h('span', {}, e)),
          )
        : null,
    ];
  }
  /** How a whole splits into parts: a line per part with a bar, the count and its share. `rows`: [[label, count, color?]]. */
  function spread(rows, unit) {
    const all = rows.reduce((a, r) => a + (r[1] || 0), 0);
    if (!all) return h('p', { class: 'muted' }, 'Nothing yet.');
    const top = Math.max(...rows.map((r) => r[1] || 0));
    return h(
      'div',
      { class: 'spread' },
      rows.map(([label, count, colour]) =>
        h(
          'div',
          {
            class: 'spreadrow',
            title:
              `${label}: ${Number(count).toLocaleString()} ${unit || ''} (${Math.round((count / all) * 100)}%)`.replace(
                /\s+\(/,
                ' (',
              ),
          },
          h('span', {}, label),
          h(
            'span',
            { class: 'spreadbar' },
            count
              ? h('i', { style: `width:${Math.round((count / top) * 100)}%;${colour ? `background:${colour}` : ''}` })
              : null,
          ),
          h('b', {}, Number(count).toLocaleString()),
          h('span', { class: 'muted small' }, `${Math.round((count / all) * 100)}%`),
        ),
      ),
    );
  }
  /**
   * A details panel that slides in from the side when a number or chart is pressed: the number, a bigger chart, more
   * facts, buttons to the pages that hold the rest, and the settings that change it, right there.
   * `spec`: { title, value, under, chart, facts: [[label, value, under]], links: [[label, run]], guild, modules: [id] }
   */
  function details(spec) {
    document.querySelector('.drawer-wrap')?.remove();
    const back = document.activeElement;
    const close = () => {
      wrap.classList.add('closing');
      setTimeout(() => wrap.remove(), motionNow() === 'less' ? 0 : 220);
      document.removeEventListener('keydown', onKey, true);
      back?.focus?.();
    };
    const onKey = (e) => {
      if (e.key === 'Escape' && !e.target.closest?.('input,textarea,select')) {
        e.preventDefault();
        close();
      }
    };
    const body = h(
      'div',
      { class: 'drawer-body' },
      spec.value != null
        ? h(
            'div',
            { class: 'drawer-big' },
            h('b', {}, String(spec.value)),
            spec.under ? h('span', { class: 'muted' }, spec.under) : null,
          )
        : null,
      spec.chart ? h('div', { class: 'card drawer-chart' }, spec.chart) : null,
      spec.facts && spec.facts.length
        ? h(
            'div',
            { class: 'facts' },
            spec.facts.map(([l, v, u, t]) => fact(l, v, u, t)),
          )
        : null,
      spec.links && spec.links.length
        ? h(
            'div',
            { class: 'btns' },
            spec.links.map(([l, run]) =>
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    close();
                    run();
                  },
                },
                l,
              ),
            ),
          )
        : null,
    );
    const panel = h(
      'aside',
      { class: 'drawer', role: 'dialog', 'aria-modal': 'true', 'aria-label': spec.title },
      h(
        'div',
        { class: 'drawer-head' },
        h('h2', {}, spec.title),
        h(
          'button',
          { class: 'btn quiet small drawer-x', type: 'button', 'aria-label': 'Close', onclick: close },
          'Close',
        ),
      ),
      body,
    );
    const wrap = h(
      'div',
      {
        class: 'drawer-wrap',
        onclick: (e) => {
          if (e.target === wrap) close();
        },
      },
      panel,
    );
    document.body.append(wrap);
    document.addEventListener('keydown', onKey, true);
    panel.querySelector('.drawer-x').focus();
    // the settings that change this number, loaded after the panel shows
    if (spec.guild && spec.modules && spec.modules.length) {
      const slot = h('div', { class: 'stack' }, h('p', { class: 'muted small' }, 'Loading settings…'));
      body.append(h('h3', { class: 'section-title' }, 'Settings'), slot);
      Promise.all([
        call('servers'),
        ...spec.modules.map((id) => call('settings', { guild: spec.guild, module: id }).catch(() => null)),
      ]).then(([servers, ...all]) => {
        const g = (servers || []).find((x) => x.id === spec.guild) || { id: spec.guild, modules: [] };
        slot.replaceChildren(
          ...spec.modules
            .map((id, k) => {
              const m = (g.modules || []).find((x) => x.id === id),
                r = all[k];
              if (!m || !r) return null;
              const shown =
                spec.keys && spec.keys[id]
                  ? { ...r, settings: r.settings.filter((d) => spec.keys[id].includes(d.key)) }
                  : r;
              return h(
                'div',
                { class: 'card drawer-mod' },
                h(
                  'div',
                  { class: 'row' },
                  h(
                    'span',
                    { class: 'ticon', 'data-cat': String(MOD_CAT[id] ?? 9), 'aria-hidden': 'true' },
                    modIcon(id),
                  ),
                  h('h3', { class: 'grow' }, m.name),
                  modStatus(m),
                  moduleSwitch(g, m),
                ),
                shown.settings.length
                  ? grouped(spec.guild, id, shown)
                  : h('p', { class: 'muted small' }, 'Nothing to set here.'),
                h(
                  'button',
                  {
                    class: 'btn quiet small',
                    type: 'button',
                    onclick: () => {
                      close();
                      S.guild = spec.guild;
                      S.open = id;
                      S.modTab = null;
                      go('servers');
                    },
                  },
                  `All ${m.name} settings`,
                ),
              );
            })
            .filter(Boolean),
        );
        if (!slot.children.length)
          slot.replaceChildren(h('p', { class: 'muted small' }, 'This build has no settings for this.'));
        addHelps();
      });
    }
    return wrap;
  }
  /** Makes a number, fact or chart open its details panel when pressed (click, Enter or Space). */
  function pressable(el, spec) {
    el.classList.add('pressable');
    el.setAttribute('role', 'button');
    el.tabIndex = 0;
    el.setAttribute(
      'aria-label',
      `${typeof spec === 'function' ? el.textContent.trim().slice(0, 60) : spec.title}: show details and settings`,
    );
    const open = () => details(typeof spec === 'function' ? spec() : spec);
    el.addEventListener('click', (e) => {
      if (e.target.closest('button,a,input,select')) return;
      open();
    });
    el.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        open();
      }
    });
    return el;
  }
  /** One fact in a grid of facts: a small label, the number, and a line under it. */
  const fact = (label, value, under, tone) =>
    h(
      'div',
      { class: 'fact' },
      h('span', { class: 'muted small' }, label),
      h('b', { class: tone || '' }, value),
      under ? h('small', { class: 'muted small' }, under) : null,
    );
  const HOUR_WORD = (hr) => new Date(2000, 0, 1, hr).toLocaleTimeString([], { hour: 'numeric' });
  const DAY_WORD = (d) => new Date(2000, 0, 2 + d).toLocaleDateString([], { weekday: 'long' }); // 2 Jan 2000 was a Sunday
  /** Up or down against before, as words: "12% more than last week". */
  function versus(now, before, what = 'last week') {
    if (!before) return now ? `nothing to compare with ${what}` : null;
    const pc = Math.round(((now - before) / before) * 100);
    return pc === 0 ? `the same as ${what}` : `${Math.abs(pc)}% ${pc > 0 ? 'more' : 'less'} than ${what}`;
  }
  const median = (xs) => {
    const s = xs.filter((x) => x != null).sort((a, b) => a - b);
    return s.length ? s[Math.floor(s.length / 2)] : null;
  };
  const signed = (n) => `${n > 0 ? '+' : n < 0 ? '−' : ''}${Math.abs(n).toLocaleString()}`;
  /** The pulse's hours, read for patterns: when people talk (by hour of the day and day of the week) and the peaks. */
  function rhythm(p) {
    const byHour = Array.from({ length: 24 }, () => [0, 0]),
      byDay = Array.from({ length: 7 }, () => [0, 0]);
    let peakVoice = { n: 0, at: null },
      busiestHour = { n: 0, at: null };
    p.messages.forEach((v, i) => {
      if (v == null) return;
      const d = new Date(p.from + i * p.hourMs);
      byHour[d.getHours()][0] += v;
      byHour[d.getHours()][1]++;
      if (v > busiestHour.n) busiestHour = { n: v, at: d.getTime() };
    });
    // whole days only, so a half-counted today does not drag its weekday down
    const days = new Map();
    p.messages.forEach((v, i) => {
      if (v == null) return;
      const d = new Date(p.from + i * p.hourMs);
      const k = d.toDateString();
      const was = days.get(k) || { day: d.getDay(), n: 0, hours: 0 };
      was.n += v;
      was.hours++;
      days.set(k, was);
    });
    for (const d of days.values())
      if (d.hours >= 20) {
        byDay[d.day][0] += d.n;
        byDay[d.day][1]++;
      }
    p.voice.forEach((v, i) => {
      if (v != null && v > peakVoice.n) peakVoice = { n: v, at: p.from + i * p.hourMs };
    });
    const avg = ([sum, n]) => (n ? sum / n : null);
    return { hours: byHour.map(avg), days: byDay.map(avg), peakVoice, busiestHour };
  }
  function homeServer(side) {
    const greet = () => {
      const hr = new Date().getHours();
      return hr < 12 ? 'Good morning' : hr < 18 ? 'Good afternoon' : 'Good evening';
    };
    return withServer(
      greet(),
      'Your server at a glance',
      async (guild) => {
        const [p, servers, tk, cs] = await Promise.all([
          call('pulse', { guild }),
          call('servers'),
          call('tickets', { guild, limit: 100 }).catch(() => null),
          call('cases', { guild, limit: 5 }).catch(() => null),
        ]);
        const g = servers.find((x) => x.id === guild) || {};
        const on = (g.modules || []).filter((m) => m.on);
        const days = Math.max(1, Math.round(p.members.filter((v) => v != null).length / 24));
        const series = (key, how) => daily(p[key], p.from, p.hourMs, how);
        const today = series('messages', 'sum').slice(-1)[0];
        const members = p.now.members ?? [...p.members].reverse().find((v) => v != null);
        const card = (label, value, key, how, hint) => {
          const pts = key ? series(key, how) : [];
          const has = pts.filter((v) => v != null).length >= 2;
          return h(
            'div',
            { class: 'stat spark-card' },
            h('b', {}, value == null ? '—' : value.toLocaleString()),
            h('span', {}, label),
            key
              ? [
                  sparkline(pts, `${label}, last ${days} day${days === 1 ? '' : 's'}`),
                  h(
                    'small',
                    { class: 'hint' },
                    has
                      ? `last ${days >= 14 ? '14 days' : `${days} day${days === 1 ? '' : 's'}`}`
                      : 'collecting, check back in a few hours',
                  ),
                ]
              : h('small', { class: 'hint' }, hint),
          );
        };
        // what needs you
        const attn = [];
        if (S.o.live.phase !== 'online')
          attn.push({
            level: 'crit',
            title: S.o.live.phase === 'problem' ? 'The bot stopped with a problem' : 'The bot is not running',
            text: S.o.live.problem || 'Nothing works in Discord until it is started.',
            action: 'Check-up',
            run: () => go(window.GB.web ? 'home' : 'checkup'),
          });
        for (const m of g.modules || [])
          if (m.on && m.needs_setup)
            attn.push({
              level: 'warn',
              title: `${m.name} needs setting up`,
              text: 'A setting it cannot work without is empty.',
              action: 'Set up',
              run: () => {
                S.open = m.id;
                S.scrollOpen = true;
                go('servers');
              },
            });
        const open = (tk?.tickets || []).filter((t) => !t.closed_at);
        const waiting = open.filter((t) => !t.claimed_by);
        if (waiting.length)
          attn.push({
            level: 'crit',
            title: `${plural(waiting.length, 'ticket', 'tickets')} nobody has claimed`,
            text: `${open.length} open in total`,
            action: 'Open tickets',
            run: () => go('tickets'),
          });
        const list = h(
          'ul',
          { class: 'attn' },
          attn.length
            ? attn.map((x) =>
                h(
                  'li',
                  {},
                  h('i', { class: `bar ${x.level === 'crit' ? 'crit' : x.level === 'info' ? 'info' : ''}` }),
                  h('div', {}, h('b', {}, x.title), h('span', {}, x.text)),
                  h('button', { class: 'btn quiet', type: 'button', onclick: x.run }, x.action),
                ),
              )
            : h(
                'li',
                {},
                h('i', { class: 'bar ok' }),
                h('div', {}, h('b', {}, 'All good'), h('span', {}, 'Nothing needs you right now.')),
                h('span'),
              ),
        );
        // the tools, with a live word under each
        // what just happened, live
        const feed = h('div', { class: 'list feed', 'aria-live': 'polite' });
        let last = 0,
          shown = [];
        const row = (e) =>
          h(
            'div',
            { class: 'case' },
            h('span', { class: `dot ${ACT_DOT[e.kind] || ''}` }),
            h('div', { class: 'text' }, h('span', {}, e.text)),
            h(
              'span',
              { class: 'muted small' },
              new Date(e.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }),
            ),
          );
        const load = async () => {
          const r = await call('activity', { guild, sinceId: last });
          if (r.last_id < last) {
            shown = [];
            feed.replaceChildren();
          }
          last = r.last_id;
          for (const e of r.entries) {
            shown.push(e);
            feed.prepend(row(e));
          }
          while (shown.length > 12) {
            shown.shift();
            feed.lastElementChild?.remove();
          }
          empty.hidden = shown.length > 0;
        };
        const empty = h('p', { class: 'muted small' }, 'Nothing yet. Things show up here as they happen.');
        await load();
        whileShown(feed, 3000, load);
        const numbers = h(
          'div',
          { class: 'stats' },
          card('Members', members, 'members', 'last'),
          card('In voice now', p.now.voice, 'voice', 'max'),
          card('Messages today', today, 'messages', 'sum'),
          card('Modules on', null, null, null, 'turned on in this server'),
        );
        numbers.children[3].querySelector('b').textContent = `${on.length} / ${(g.modules || []).length}`;
        // the numbers follow the server: new ones every half minute
        whileShown(numbers, 30000, async () => {
          const q = await call('pulse', { guild });
          const live = [q.now.members, q.now.voice];
          const b = numbers.querySelectorAll('b');
          if (live[0] != null) b[0].textContent = live[0].toLocaleString();
          b[1].textContent = String(live[1]);
        });
        // the week in numbers, and when the server is busy
        const N = p.messages.length,
          WEEK = Math.min(N, 7 * 24);
        const add = (arr, a, b) => arr.slice(Math.max(0, a), b).reduce((t, v) => t + (v || 0), 0);
        const known = (arr, a, b) => arr.slice(Math.max(0, a), b).some((v) => v != null);
        const thisWeek = add(p.messages, N - WEEK, N),
          lastWeek = known(p.messages, N - 2 * WEEK, N - WEEK) ? add(p.messages, N - 2 * WEEK, N - WEEK) : 0;
        const firstMembers = p.members.slice(N - WEEK).find((v) => v != null);
        const grew = members != null && firstMembers != null ? members - firstMembers : null;
        const rh = rhythm(p);
        const bestHour = rh.hours.reduce((b, v, i) => (v != null && (b < 0 || v > rh.hours[b]) ? i : b), -1);
        const bestDay = rh.days.reduce((b, v, i) => (v != null && (b < 0 || v > rh.days[b]) ? i : b), -1);
        const perDay = series('messages', 'sum').filter((v) => v != null);
        const cst =
          cs && cs.stats
            ? Object.values(cs.stats.kinds).reduce((a, k) => [a[0] + (k.day || 0), a[1] + (k.week || 0)], [0, 0])
            : null;
        const oldest = open.reduce((o, t) => (!o || t.opened_at < o.opened_at ? t : o), null);
        const facts = h(
          'div',
          { class: 'card' },
          h(
            'div',
            { class: 'row' },
            h('h3', {}, 'This week'),
            h('span', { class: 'muted small' }, 'The last 7 days, next to the 7 before'),
          ),
          h(
            'div',
            { class: 'facts' },
            fact('Messages', thisWeek.toLocaleString(), versus(thisWeek, lastWeek)),
            fact(
              'A day, on average',
              perDay.length ? Math.round(perDay.reduce((a, b) => a + b, 0) / perDay.length).toLocaleString() : '—',
              perDay.length ? `best day ${Math.max(...perDay).toLocaleString()}` : 'collecting',
            ),
            fact(
              'Members',
              grew == null ? '—' : signed(grew),
              grew == null
                ? 'collecting'
                : grew === 0
                  ? 'no change this week'
                  : `${grew > 0 ? 'more' : 'fewer'} than 7 days ago`,
              grew > 0 ? 'good' : grew < 0 ? 'bad' : '',
            ),
            fact(
              'Most in voice',
              rh.peakVoice.n.toLocaleString(),
              rh.peakVoice.at
                ? `${new Date(rh.peakVoice.at).toLocaleDateString([], { weekday: 'short' })} around ${HOUR_WORD(new Date(rh.peakVoice.at).getHours())}`
                : 'nobody yet',
            ),
            fact(
              'Busiest hour',
              bestHour < 0 ? '—' : HOUR_WORD(bestHour),
              bestHour < 0 ? 'collecting' : `about ${Math.round(rh.hours[bestHour]).toLocaleString()} messages`,
            ),
            fact(
              'Busiest day',
              bestDay < 0 ? '—' : DAY_WORD(bestDay),
              bestDay < 0
                ? 'needs a whole day first'
                : `about ${Math.round(rh.days[bestDay]).toLocaleString()} messages`,
            ),
            fact(
              'Moderation',
              cst ? `${cst[0]} today` : '—',
              cst ? `${cst[1]} this week, ${cs.total.toLocaleString()} in all` : null,
            ),
            fact(
              'Tickets open',
              open.length.toLocaleString(),
              oldest ? `oldest waiting ${ago(oldest.opened_at)}` : 'none waiting',
              waiting.length ? 'bad' : '',
            ),
            fact(
              'Bot online for',
              p.uptime_seconds != null ? ago(Date.now() - p.uptime_seconds * 1000) : '—',
              S.o.live.servers != null ? `in ${plural(S.o.live.servers, 'server', 'servers')}` : null,
            ),
          ),
        );
        const dayBits = series('messages', 'sum').map((v, i, all) => {
          const d = new Date(Date.now() - (all.length - 1 - i) * 864e5);
          return {
            value: v || 0,
            tip: `${i === all.length - 1 ? 'Today' : d.toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' })}: ${v == null ? 'not counted' : `${v.toLocaleString()} messages`}`,
          };
        });
        const charts = h(
          'div',
          { class: 'two' },
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h('h3', {}, 'Messages each day'),
              h('span', { class: 'muted small' }, `${(thisWeek + lastWeek).toLocaleString()} in 14 days`),
            ),
            barChart(dayBits, 'Messages each day, last 14 days', [`${dayBits.length - 1} days ago`, 'Today']),
          ),
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h('h3', {}, 'When people talk'),
              h('span', { class: 'muted small' }, 'Messages an hour, on average'),
            ),
            barChart(
              rh.hours.map((v, i) => ({
                value: v || 0,
                tip: `${HOUR_WORD(i)}: ${v == null ? 'not counted yet' : `about ${Math.round(v).toLocaleString()} messages`}`,
                colour: i === bestHour ? 'var(--good)' : null,
              })),
              'Messages by hour of the day',
              [HOUR_WORD(0), HOUR_WORD(12), HOUR_WORD(23)],
            ),
          ),
        );
        // every number, fact and chart opens its details and the settings behind it
        const dayTip = (i, all) =>
          i === all.length - 1
            ? 'Today'
            : new Date(Date.now() - (all.length - 1 - i) * 864e5).toLocaleDateString([], {
                weekday: 'short',
                day: 'numeric',
                month: 'short',
              });
        const big = (key, how, label, unit, colour) => {
          const bits = series(key, how).map((v, i, all) => ({
            value: v || 0,
            tip: `${dayTip(i, all)}: ${v == null ? 'not counted' : `${v.toLocaleString()} ${unit}`}`,
          }));
          return [
            h('h3', {}, label),
            barChart(bits, label, [`${Math.max(0, bits.length - 1)} days ago`, 'Today'], colour),
          ];
        };
        const hoursChart = () => [
          h('h3', {}, 'Messages by hour of the day'),
          barChart(
            rh.hours.map((v, i) => ({
              value: v || 0,
              tip: `${HOUR_WORD(i)}: ${v == null ? 'not counted yet' : `about ${Math.round(v).toLocaleString()}`}`,
              colour: i === bestHour ? 'var(--good)' : null,
            })),
            'Messages by hour of the day',
            [HOUR_WORD(0), HOUR_WORD(12), HOUR_WORD(23)],
          ),
        ];
        const daysChart = () => [
          h('h3', {}, 'Messages by day of the week'),
          barChart(
            rh.days.map((v, i) => ({
              value: v || 0,
              tip: `${DAY_WORD(i)}: ${v == null ? 'needs a whole day' : `about ${Math.round(v).toLocaleString()}`}`,
              colour: i === bestDay ? 'var(--good)' : null,
            })),
            'Messages by day of the week',
            [DAY_WORD(0).slice(0, 3), DAY_WORD(6).slice(0, 3)],
          ),
        ];
        const avgDay = perDay.length ? Math.round(perDay.reduce((a, b) => a + b, 0) / perDay.length) : null;
        const SPEC = {
          members: () => ({
            title: 'Members',
            value: members == null ? '—' : members.toLocaleString(),
            under: 'in the server now',
            chart: big('members', 'last', 'Members each day', 'members'),
            guild,
            modules: ['member-management'],
            facts: [
              [
                'This week',
                grew == null ? '—' : signed(grew),
                grew == null ? 'collecting' : 'joined minus left',
                grew > 0 ? 'good' : grew < 0 ? 'bad' : '',
              ],
              [
                'Messages a member, this week',
                members ? (thisWeek / members).toFixed(1) : '—',
                'all messages divided by members',
              ],
            ],
            links: [
              ['Members page', () => go('server')],
              ['Who left', () => go('leavers')],
              ['Quiet members', () => go('inactive')],
            ],
          }),
          voice: () => ({
            title: 'Voice',
            value: String(p.now.voice ?? 0),
            under: 'in voice right now',
            chart: big('voice', 'max', 'Most in voice each day', 'at once', 'var(--sky, var(--accent))'),
            guild,
            modules: ['voice', 'tempvoice'],
            facts: [
              [
                'Most at once',
                rh.peakVoice.n.toLocaleString(),
                rh.peakVoice.at
                  ? new Date(rh.peakVoice.at).toLocaleString([], { weekday: 'short', hour: 'numeric' })
                  : 'nobody yet',
              ],
            ],
            links: [['Music player', () => go('music')]],
          }),
          messages: () => ({
            title: 'Messages',
            value: (today ?? 0).toLocaleString(),
            under: 'today so far',
            chart: big('messages', 'sum', 'Messages each day', 'messages'),
            guild,
            modules: ['community', 'deadchat'],
            facts: [
              ['This week', thisWeek.toLocaleString(), versus(thisWeek, lastWeek)],
              [
                'A day, on average',
                avgDay == null ? '—' : avgDay.toLocaleString(),
                perDay.length ? `best day ${Math.max(...perDay).toLocaleString()}` : 'collecting',
              ],
              ['Busiest hour', bestHour < 0 ? '—' : HOUR_WORD(bestHour)],
              ['Busiest day', bestDay < 0 ? '—' : DAY_WORD(bestDay)],
            ],
            links: [['Members page', () => go('server')]],
          }),
          rhythm: () => ({
            title: 'When people talk',
            value: bestHour < 0 ? null : HOUR_WORD(bestHour),
            under: bestHour < 0 ? null : 'is the busiest hour',
            chart: [...hoursChart(), ...daysChart()],
            guild,
            modules: ['deadchat'],
            facts: [
              [
                'Busiest day',
                bestDay < 0 ? '—' : DAY_WORD(bestDay),
                bestDay < 0
                  ? 'needs a whole day first'
                  : `about ${Math.round(rh.days[bestDay]).toLocaleString()} messages`,
              ],
            ],
          }),
          modules: () => ({
            title: 'Modules',
            value: `${on.length} of ${(g.modules || []).length}`,
            under: 'turned on',
            facts: (g.modules || [])
              .filter((m) => m.needs_setup)
              .map((m) => [m.name, 'Needs setup', 'a setting it needs is empty', 'bad']),
            links: [['Open modules', () => go('servers')]],
          }),
          moderation: () => ({
            title: 'Moderation',
            value: cst ? cst[0].toLocaleString() : '—',
            under: 'cases today',
            guild,
            modules: ['moderation'],
            keys: null,
            facts: cst
              ? [
                  ['This week', cst[1].toLocaleString()],
                  ['In all', cs.total.toLocaleString()],
                ]
              : [],
            links: [
              ['Moderation page', () => go('cases')],
              ['AutoMod', () => go('automod')],
            ],
          }),
          tickets: () => ({
            title: 'Tickets',
            value: open.length.toLocaleString(),
            under: 'open now',
            guild,
            modules: ['support'],
            facts: [
              ['Nobody has claimed', waiting.length.toLocaleString(), null, waiting.length ? 'bad' : ''],
              ['Oldest waiting', oldest ? ago(oldest.opened_at) : '—'],
            ],
            links: [
              ['Tickets page', () => go('tickets')],
              ['Ticket panel', () => go('panels')],
            ],
          }),
          uptime: () => ({
            title: 'The bot',
            value: p.uptime_seconds != null ? ago(Date.now() - p.uptime_seconds * 1000) : '—',
            under: 'online for',
            links: [
              ['Check-up', () => go(window.GB.web ? 'home' : 'checkup')],
              ['Logs', () => go('activity')],
              ['Settings', () => go('bot')],
            ],
          }),
        };
        [SPEC.members, SPEC.voice, SPEC.messages, SPEC.modules].forEach((sp, i) => pressable(numbers.children[i], sp));
        [
          SPEC.messages,
          SPEC.messages,
          SPEC.members,
          SPEC.voice,
          SPEC.rhythm,
          SPEC.rhythm,
          SPEC.moderation,
          SPEC.tickets,
          SPEC.uptime,
        ].forEach((sp, i) => {
          const el = facts.querySelector('.facts').children[i];
          if (el) pressable(el, sp);
        });
        pressable(charts.children[0], SPEC.messages);
        pressable(charts.children[1], SPEC.rhythm);
        return [
          numbers,
          h(
            'div',
            { class: 'home-grid' },
            h('div', { class: 'home-col' }, h('div', { class: 'card' }, h('h3', {}, 'Needs your attention'), list)),
            h(
              'div',
              { class: 'home-col' },
              h(
                'div',
                { class: 'card' },
                h(
                  'div',
                  { class: 'row' },
                  h('h3', {}, 'Recent activity'),
                  h('span', { class: 'live muted small' }, h('span', { class: 'dot on' }), 'Updates by itself'),
                ),
                empty,
                feed,
              ),
            ),
          ),
          facts,
          charts,
        ];
      },
      side,
    );
  }

  function pageHome() {
    const o = S.o,
      live = o.live;
    const [dot, line] = stateLine(live);
    const act = (name) => (e) =>
      busy(e.target, async () => {
        await call(name);
        await refresh();
        draw();
        clearTimeout(S.timer);
        S.timer = setTimeout(tick, 700);
      });
    const running = live.phase === 'online' || live.phase === 'starting';
    const sub =
      live.phase === 'online'
        ? `In ${plural(live.servers, 'server', 'servers')} · Online for ${ago(live.online_since_ms)}${live.start_took_ms != null ? ` · Started in ${(live.start_took_ms / 1000).toFixed(1)} s` : ''}`
        : live.phase === 'starting'
          ? 'Connecting to Discord.'
          : !o.token_saved
            ? "Add your bot's token to get going."
            : 'The bot is offline until you start it.';
    const upd =
      S.upd && S.upd.available
        ? h(
            'div',
            { class: 'updbar', role: 'status' },
            h(
              'span',
              {},
              `Good Boy ${S.upd.available.version} is ready.`,
              h('span', { class: 'rest' }, ' It installs in about a minute and keeps everything.'),
            ),
            h('button', { class: 'btn', type: 'button', onclick: () => go('updates') }, 'See update'),
          )
        : null;
    const controls = () =>
      h(
        'div',
        { class: 'btns' },
        window.GB.web && !(o.web && o.web.owner)
          ? null
          : !o.token_saved
            ? window.GB.web
              ? h('span', { class: 'muted small' }, 'Add the token in the Good Boy app on the computer.')
              : h('button', { class: 'btn', type: 'button', onclick: () => go('bot') }, 'Add token')
            : running
              ? [
                  h(
                    'button',
                    {
                      class: 'btn quiet',
                      type: 'button',
                      title:
                        "Posts a heads-up in each server's announcements channel (Bot news): the bot restarts in 5 minutes",
                      onclick: (e) =>
                        busy(e.target, async () => {
                          const n = await call('announce_restart', { minutes: 5 });
                          toast(
                            n
                              ? `Told ${n} server${n === 1 ? '' : 's'} the bot restarts in 5 minutes.`
                              : 'No server has an announcements channel set (Bot news), so nobody was told.',
                          );
                        }),
                    },
                    'Warn servers',
                  ),
                  h('button', { class: 'btn quiet', type: 'button', onclick: act('bot_restart') }, 'Restart'),
                  h('button', { class: 'btn quiet', type: 'button', onclick: act('bot_stop') }, 'Stop'),
                ]
              : h('button', { class: 'btn', type: 'button', onclick: act('bot_start') }, 'Start'),
      );
    const online = live.phase === 'online' && o.data && S.o.web !== null;
    const pill = online
      ? h('div', { class: 'botstate' }, h('span', { class: `dot ${dot}` }), h('b', {}, line), controls())
      : null;
    return [
      upd,
      online && !live.notice
        ? null
        : h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h(
                'div',
                { class: 'text' },
                h('h2', { class: 'status' }, h('span', { class: `dot ${dot}` }), line),
                h('p', { class: 'muted' }, sub),
              ),
              controls(),
            ),
            live.problem ? h('p', { class: live.phase === 'problem' ? 'msg bad' : 'msg' }, live.problem) : null,
            live.notice && live.phase === 'online' ? h('p', { class: 'note warn' }, live.notice) : null,
            live.phase === 'problem'
              ? h(
                  'div',
                  { class: 'btns' },
                  h('button', { class: 'btn quiet', type: 'button', onclick: () => go('bot') }, 'Open Settings'),
                  h(
                    'button',
                    {
                      class: 'btn quiet',
                      type: 'button',
                      onclick: () => {
                        S.topic = 'trouble';
                        go('help');
                      },
                    },
                    'See what to try',
                  ),
                )
              : null,
          ),
      o.data && S.o.web !== null ? homeServer(pill) : null,
    ];
  }

  // The server's own numbers and moderation cases
  const CASE_WORDS = {
    warn: 'Warning',
    timeout: 'Timeout',
    untimeout: 'Timeout ended',
    unwarn: 'Warning removed',
    kick: 'Kick',
    ban: 'Ban',
    unban: 'Unban',
    purge: 'Bulk delete',
    automod: 'AutoMod',
  };
  const CASE_DOT = { warn: 'warn', timeout: 'warn', kick: 'bad', ban: 'bad', automod: 'info' };
  // people are shown by name, never by number: names are asked for once and kept
  const who = (id, tag) => tag || S.names[id] || 'Unknown member';
  async function learn(guild, ids) {
    const need = [...new Set(ids.filter(Boolean).map(String))].filter((i) => !(i in S.names));
    if (!need.length) return;
    try {
      Object.assign(S.names, await call('members_lookup', { guild, ids: need.slice(0, 400) }));
    } catch {
      /* names are a nicety */
    }
  }
  /** Picks a member by typing part of their name. Gives { el, id(), name(), clear() }; the number never shows. */
  function memberPicker(guild, label = 'Member') {
    let chosen = null,
      timer = 0;
    const input = h('input', {
      type: 'search',
      placeholder: 'Start typing a name',
      autocomplete: 'off',
      'aria-label': label,
    });
    const menu = h('div', { class: 'pickmenu', role: 'listbox', hidden: true });
    const chip = h('div', { class: 'pickchip', hidden: true });
    const face = (m) =>
      m.avatar
        ? h('img', { src: m.avatar, alt: '', width: 24, height: 24, referrerpolicy: 'no-referrer' })
        : h('span', { class: 'pickdot' }, (m.name || '?').slice(0, 1).toUpperCase());
    const choose = (m) => {
      chosen = m;
      S.names[m.id] = m.name;
      input.hidden = true;
      menu.hidden = true;
      chip.hidden = false;
      chip.replaceChildren(
        face(m),
        h('b', {}, m.name),
        h('button', { class: 'btn quiet', type: 'button', onclick: clear }, 'Change'),
      );
    };
    const clear = () => {
      chosen = null;
      input.hidden = false;
      input.value = '';
      chip.hidden = true;
      input.focus();
    };
    const show = (list) => {
      menu.replaceChildren(
        ...(list.length
          ? list.map((m) =>
              h(
                'button',
                {
                  type: 'button',
                  class: 'pickrow',
                  role: 'option',
                  onmousedown: (e) => {
                    e.preventDefault();
                    choose(m);
                  },
                },
                face(m),
                h('span', {}, m.name),
              ),
            )
          : [
              h(
                'p',
                { class: 'muted small pickempty' },
                'Nobody by that name yet. Names fill in as members chat, or after a scan on the Inactive page.',
              ),
            ]),
      );
      menu.hidden = false;
    };
    const search = async () => {
      try {
        show(await call('members_search', { guild, q: input.value }));
      } catch (e) {
        toast(e.message, true);
      }
    };
    input.addEventListener('input', () => {
      clearTimeout(timer);
      timer = setTimeout(search, 180);
    });
    input.addEventListener('focus', search);
    input.addEventListener('blur', () =>
      setTimeout(() => {
        menu.hidden = true;
      }, 150),
    );
    return {
      el: h('div', { class: 'picker' }, input, menu, chip),
      id: () => (chosen ? chosen.id : null),
      name: () => (chosen ? chosen.name : null),
      clear,
      choose,
    };
  }
  const when = (ms) => new Date(ms).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' });
  /** The server picker both data pages share. Calls `then(guildId)` once a server is chosen. */
  /** Members, quiet members and who left are one page with three tabs (they were three menus that repeated each other). */
  const MEMBER_TABS = [
    ['server', 'Overview'],
    ['people', 'Member list'],
    ['inactive', 'Quiet members'],
    ['leavers', 'Who left'],
  ];
  const NAV_AS = { inactive: 'server', leavers: 'server', people: 'server' };
  function memberTabs() {
    return h(
      'div',
      { class: 'seg modtabs member-tabs', role: 'tablist', 'aria-label': 'Members' },
      MEMBER_TABS.map(([id, label]) =>
        h(
          'button',
          {
            type: 'button',
            role: 'tab',
            'aria-selected': String(S.page === id),
            onclick: () => {
              if (S.page !== id) go(id);
            },
          },
          label,
        ),
      ),
    );
  }
  function withServer(title, sub, then, side) {
    const head = (line) =>
      side
        ? h('div', { class: 'head homehead' }, h('div', {}, h('h1', {}, title), h('p', { class: 'muted' }, line)), side)
        : h('div', { class: 'head' }, h('h1', {}, title), h('p', { class: 'muted' }, line));
    const body = h('div', { class: 'stack big' }, head(sub), h('p', { class: 'muted' }, 'Loading…'));
    (async () => {
      let servers;
      try {
        servers = await call('servers');
      } catch (e) {
        body.replaceChildren(h('p', { class: 'msg bad' }, e.message));
        return;
      }
      if (!servers.length) {
        body.replaceChildren(
          h('div', { class: 'head' }, h('h1', {}, title)),
          h(
            'div',
            { class: 'card empty' },
            h('h2', {}, 'No servers yet'),
            h(
              'p',
              { class: 'muted' },
              'Invite the bot to a server and start it. Your server shows up here a moment later.',
            ),
          ),
        );
        return;
      }
      const g = servers.find((x) => x.id === S.guild) || servers[0];
      S.guild = g.id;
      const picker =
        servers.length > 1
          ? h(
              'div',
              { class: 'field slim page-guild' },
              h('label', { for: 'dguild' }, 'Server'),
              h(
                'select',
                {
                  id: 'dguild',
                  onchange: (e) => {
                    S.guild = e.target.value;
                    draw();
                  },
                },
                servers.map((x) => h('option', { value: x.id, selected: x.id === g.id }, x.name)),
              ),
            )
          : null;
      const inner = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
      // with a single server there is no picker (an empty one printed the word "null" on every page)
      body.replaceChildren(
        ...[
          head(g.name + ' · ' + sub),
          picker,
          MEMBER_TABS.some(([id]) => id === S.page) ? memberTabs() : null,
          inner,
        ].filter(Boolean),
      );
      try {
        inner.replaceChildren(...(await then(g.id)).filter(Boolean));
      } catch (e) {
        inner.replaceChildren(h('p', { class: 'msg bad' }, e.message));
      }
    })();
    return [body];
  }
  function board(title, rows, line) {
    return h(
      'div',
      { class: 'card' },
      h('h3', {}, title),
      rows.length
        ? h(
            'div',
            { class: 'list' },
            rows.map((r, i) => h('div', {}, h('span', {}, `${i + 1}. `, r.name || who(r.user)), h('b', {}, line(r)))),
          )
        : h('p', { class: 'muted' }, 'Nobody yet.'),
    );
  }
  function pageServer() {
    return withServer('Members', 'How the server is doing', async (guild) => {
      const [d, p, lv] = await Promise.all([
        call('dashboard', { guild }),
        call('pulse', { guild }).catch(() => null),
        call('leavers', { guild, days: 30, q: '' }).catch(() => null),
      ]);
      await learn(guild, [
        ...d.boards.xp.map((r) => r.user),
        ...d.boards.coins.map((r) => r.user),
        ...d.recent_cases.flatMap((c) => [c.targetId, c.modId]),
      ]);
      const n = (v) => (v == null ? '-' : Number(v).toLocaleString());
      const L = d.levels || { members: d.ranked, bands: [] },
        M = d.supply || {};
      const pc = (a, b) => (b ? `${Math.round((a / b) * 100)}% of members` : null);
      // growth: the members count at the end of each day, and how it moved
      const growth = p ? daily(p.members, p.from, p.hourMs, 'last') : [];
      const known = growth.filter((v) => v != null);
      const moved = known.length >= 2 ? known.at(-1) - known[0] : null;
      const left = lv ? lv.leavers : [];
      const leftBy = (how) => left.filter((x) => x.how === how).length;
      const weekLeft = left.filter((x) => Date.now() - x.left_at < 7 * 864e5).length;
      const flagged = left.filter((x) => (x.flags || []).length).length;
      const growBits = growth.map((v, i, all) => ({
        value: v == null ? 0 : v - Math.min(...known) + 1,
        tip: `${i === all.length - 1 ? 'Today' : new Date(Date.now() - (all.length - 1 - i) * 864e5).toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' })}: ${v == null ? 'not counted' : `${v.toLocaleString()} members`}`,
      }));
      const top = d.boards.xp[0];
      return [
        h(
          'div',
          { class: 'stats' },
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(d.members)),
            h('span', {}, 'Members'),
            h(
              'small',
              { class: 'hint' },
              moved == null ? 'counting growth' : `${signed(moved)} in ${known.length} days`,
            ),
          ),
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(d.ranked)),
            h('span', {}, 'Have XP'),
            h('small', { class: 'hint' }, pc(d.ranked, d.members) || ' '),
          ),
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(L.avg_level)),
            h('span', {}, 'Average level'),
            h('small', { class: 'hint' }, `half are level ${n(L.median_level)} or under`),
          ),
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(L.total_xp)),
            h('span', {}, 'XP earned in all'),
            h('small', { class: 'hint' }, top ? `top: ${who(top.user, top.name)}, level ${top.level}` : 'nobody yet'),
          ),
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(d.wallets)),
            h('span', {}, 'With a wallet'),
            h('small', { class: 'hint' }, M.holders != null ? `${n(M.holders)} have coins` : ' '),
          ),
          h(
            'div',
            { class: 'stat' },
            h('b', {}, n(left.length)),
            h('span', {}, 'Left in 30 days'),
            h('small', { class: 'hint' }, `${weekLeft} this week`),
          ),
        ),
        h(
          'div',
          { class: 'two' },
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h('h3', {}, 'Members each day'),
              h('span', { class: 'muted small' }, moved == null ? '' : `${signed(moved)} in ${known.length} days`),
            ),
            known.length >= 2
              ? barChart(growBits, 'Members each day', [`${growth.length - 1} days ago`, 'Today'], 'var(--good)')
              : h('p', { class: 'muted' }, 'Counting. This fills in over the next day or two.'),
          ),
          h(
            'div',
            { class: 'card' },
            h('h3', {}, 'Where members are on levels'),
            spread(
              (L.bands || []).map((b) => [`Level ${b.label}`, b.count]),
              'members',
            ),
            h(
              'p',
              { class: 'muted small' },
              `${n(d.members && d.ranked != null ? Math.max(0, d.members - d.ranked) : null)} members have not earned any XP yet.`,
            ),
          ),
        ),
        h(
          'div',
          { class: 'two' },
          board('Top levels', d.boards.xp, (r) => `Level ${r.level} · ${n(r.xp)} XP`),
          board('Richest', d.boards.coins, (r) => `${n(r.coins)} coins`),
        ),
        lv
          ? h(
              'div',
              { class: 'card' },
              h(
                'div',
                { class: 'row' },
                h('h3', {}, 'Who left, last 30 days'),
                h('button', { class: 'btn quiet', type: 'button', onclick: () => go('leavers') }, 'See everyone'),
              ),
              h(
                'div',
                { class: 'facts' },
                fact('Left by themselves', n(leftBy('left'))),
                fact('Kicked', n(leftBy('kicked'))),
                fact('Banned', n(leftBy('banned'))),
                fact('Stood out', n(flagged), 'left soon after joining, had warnings or similar', flagged ? 'bad' : ''),
                fact('Came back', n(left.filter((x) => x.returned_at).length)),
              ),
            )
          : null,
        h(
          'div',
          { class: 'card' },
          h(
            'div',
            { class: 'row' },
            h('h3', {}, 'Latest cases'),
            h('button', { class: 'btn quiet', type: 'button', onclick: () => go('cases') }, 'See all'),
          ),
          d.recent_cases.length
            ? h('div', { class: 'list' }, d.recent_cases.map(caseRow))
            : h('p', { class: 'muted' }, 'No cases yet. Nothing to worry about.'),
        ),
      ];
    });
  }

  /** Warn, time out, kick or ban from the launcher. Asks again before a kick or ban. */
  function actionForm(guild, after) {
    const f = (label, el, hint) =>
      h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('p', { class: 'muted small' }, hint) : null);
    const kind = h(
      'select',
      { 'aria-label': 'What to do' },
      [
        ['warn', 'Warn'],
        ['timeout', 'Time out'],
        ['kick', 'Kick'],
        ['ban', 'Ban'],
      ].map(([v, l]) => h('option', { value: v }, l)),
    );
    const pick = memberPicker(guild);
    const reason = h('textarea', { rows: 2, maxlength: 500, placeholder: 'The member and the mod log are told this' });
    const length = h('input', { type: 'text', placeholder: 'For example: 10m, 2h, 7d' });
    const lengthRow = f('How long', length, 'Timeouts: up to 28 days. Bans: leave empty to ban for good.');
    const sync = () => {
      lengthRow.hidden = !['timeout', 'ban'].includes(kind.value);
    };
    kind.addEventListener('change', sync);
    sync();
    const go = h('button', { class: 'btn', type: 'button' }, 'Do it');
    go.addEventListener('click', () => {
      const bad = ['kick', 'ban'].includes(kind.value);
      if (bad && go.dataset.sure !== '1') {
        go.dataset.sure = '1';
        go.textContent = `Press again to ${kind.value}`;
        setTimeout(() => {
          go.dataset.sure = '';
          go.textContent = 'Do it';
        }, 5000);
        return;
      }
      go.dataset.sure = '';
      if (!pick.id()) {
        toast('Pick a member first.', true);
        return;
      }
      busy(go, async () => {
        const said = await call('staff_action', {
          guild,
          kind: kind.value,
          user: pick.id(),
          name: pick.name(),
          reason: reason.value,
          duration: length.value.trim() || null,
        });
        toast(said);
        reason.value = '';
        pick.clear();
        after();
      });
    });
    const card = h(
      'div',
      { class: 'card' },
      h('h3', {}, 'Take an action'),
      h(
        'p',
        { class: 'muted small' },
        'The bot must be running. This is recorded as a case and logged like the command.',
      ),
      h('div', { class: 'grid2' }, f('What to do', kind), f('Member', pick.el)),
      f('Reason', reason),
      lengthRow,
      h('div', { class: 'btns' }, go),
    );
    /** Fills the form from the moderation log: what to do and to whom. */
    card.fill = (what, id, name) => {
      if (what) kind.value = what;
      sync();
      if (id) pick.choose({ id, name: name || who(id) });
      reason.focus();
    };
    return card;
  }
  // The moderation log: numbers, a month at a glance, who acts and who gets acted on, and every case in full
  const KIND_COLOUR = {
    warn: 'var(--warn)',
    timeout: '#f08a4b',
    kick: 'var(--bad)',
    ban: '#c43a5a',
    automod: 'var(--accent)',
    unwarn: 'var(--good)',
    untimeout: 'var(--good)',
    unban: 'var(--good)',
    purge: 'var(--ink-3)',
  };
  const PERIODS = [
    ['day', 'Last 24 hours', 864e5],
    ['week', 'Last 7 days', 7 * 864e5],
    ['month', 'Last 30 days', 30 * 864e5],
    ['all', 'All time', Infinity],
  ];
  const agoText = (ms) => {
    const m = Math.round((Date.now() - ms) / 6e4);
    if (m < 1) return 'just now';
    if (m < 60) return `${m} min ago`;
    const hr = Math.round(m / 60);
    if (hr < 48) return `${hr} h ago`;
    const d = Math.round(hr / 24);
    return d < 60 ? `${d} days ago` : new Date(ms).toLocaleDateString();
  };
  const lengthWords = (ms) => {
    if (!ms) return null;
    const m = Math.round(ms / 6e4);
    if (m < 60) return `${m} min`;
    const hr = m / 60;
    if (hr < 48) return `${Math.round(hr * 10) / 10} h`;
    return `${Math.round(hr / 24)} days`;
  };
  const kindCount = (n, k) => {
    if (k === 'automod') return `${n} AutoMod action${n === 1 ? '' : 's'}`;
    const w = (CASE_WORDS[k] || k).toLowerCase();
    return `${n} ${n === 1 ? w : `${w}s`}`;
  };
  const byWho = (c) => (c.modId ? who(c.modId) : 'AutoMod');
  function kindPill(type) {
    return h(
      'span',
      { class: 'pill kind', style: `--k:${KIND_COLOUR[type] || 'var(--ink-3)'}` },
      CASE_WORDS[type] || type,
    );
  }
  function caseRow(c) {
    return h(
      'div',
      { class: 'case', 'data-case': c.id, 'data-member': c.targetId || '' },
      h('span', { class: `dot ${CASE_DOT[c.type] || 'info'}` }),
      h(
        'div',
        { class: 'text' },
        h('b', {}, `#${c.id} · ${CASE_WORDS[c.type] || c.type}`, ' · ', who(c.targetId, c.targetTag)),
        h(
          'p',
          { class: 'muted small' },
          c.reason || 'No reason given.',
          ' · By ',
          byWho(c),
          c.durationMs ? ` · ${lengthWords(c.durationMs)}` : '',
        ),
      ),
      h('span', { class: 'muted small', title: c.at ? when(c.at) : '' }, c.at ? agoText(c.at) : ''),
    );
  }
  /** Thirty days of cases as bars, one per day, colored by kind. */
  function caseChart(days) {
    const rows = days.slice().reverse();
    const top = Math.max(1, ...rows.map((d) => Object.values(d.counts).reduce((a, b) => a + b, 0)));
    const kinds = [...new Set(rows.flatMap((d) => Object.keys(d.counts)))];
    return h(
      'div',
      { class: 'card' },
      h(
        'div',
        { class: 'row' },
        h('h3', {}, 'The last 30 days'),
        h('span', { class: 'muted small' }, `Busiest day: ${top} case${top === 1 ? '' : 's'}`),
      ),
      h(
        'div',
        { class: 'modchart', role: 'img', 'aria-label': 'Cases per day for the last 30 days' },
        rows.map((d) => {
          const total = Object.values(d.counts).reduce((a, b) => a + b, 0);
          const day = new Date(Date.now() - d.ago * 864e5);
          const tip = `${d.ago === 0 ? 'Today' : d.ago === 1 ? 'Yesterday' : day.toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' })}: ${
            total
              ? Object.entries(d.counts)
                  .map(([k, n]) => kindCount(n, k))
                  .join(', ')
              : 'nothing'
          }`;
          return h(
            'div',
            { class: 'modbar', title: tip },
            h(
              'div',
              { class: 'modstack', style: `height:${Math.round((total / top) * 100)}%` },
              Object.entries(d.counts).map(([k, n]) =>
                h('i', { style: `flex:${n};background:${KIND_COLOUR[k] || 'var(--ink-3)'}` }),
              ),
            ),
          );
        }),
      ),
      h('div', { class: 'modaxis muted small' }, h('span', {}, '30 days ago'), h('span', {}, 'Today')),
      kinds.length
        ? h(
            'div',
            { class: 'modlegend' },
            kinds.map((k) =>
              h('span', {}, h('i', { style: `background:${KIND_COLOUR[k] || 'var(--ink-3)'}` }), CASE_WORDS[k] || k),
            ),
          )
        : h('p', { class: 'muted small' }, 'Nothing in the last 30 days.'),
    );
  }
  function pageCases() {
    S.caseType = S.caseType || 'all';
    S.caseFind = S.caseFind || '';
    S.caseMax = S.caseMax || 200;
    S.casePeriod = S.casePeriod || 'all';
    S.caseMod = S.caseMod || 'all';
    return withServer('Moderation', 'Every warning, timeout, kick and ban, who did it and why', async (guild) => {
      const r = await call('cases', { guild, limit: S.caseMax });
      const st = r.stats || { kinds: {}, days: [], mods: [], members: [], people: 0 };
      await learn(guild, [
        ...r.cases.flatMap((c) => [c.targetId, c.modId]),
        ...st.mods.map((m) => m.id).filter((x) => x !== 'auto'),
        ...st.members.map((m) => m.id),
      ]);
      const n = (v) => Number(v || 0).toLocaleString();
      const sum = (per, kinds) =>
        Object.entries(st.kinds)
          .filter(([k]) => !kinds || kinds.includes(k))
          .reduce((a, [, v]) => a + (v[per] || 0), 0);
      const form = actionForm(guild, () => draw());
      const formBox = h(
        'details',
        { class: 'card fold' },
        h(
          'summary',
          {},
          h('h3', {}, 'Take an action'),
          h('span', { class: 'muted small' }, 'Warn, time out, kick or ban someone'),
        ),
        form,
      );
      const act = (what, id, name) => {
        formBox.open = true;
        form.fill(what, id, name);
        formBox.scrollIntoView({ behavior: 'smooth', block: 'start' });
      };
      const onlyMember = (id) => {
        S.caseFind = who(id);
        S.casePeriod = 'all';
        S.caseType = 'all';
        S.caseMod = 'all';
        findBox.value = S.caseFind;
        periodSel.value = 'all';
        kindSel.value = 'all';
        modSel.value = 'all';
        paint();
        logCard.scrollIntoView({ behavior: 'smooth', block: 'start' });
      };

      // the numbers
      const tiles = h(
        'div',
        { class: 'stats' },
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n(sum('day'))),
          h('span', {}, 'Cases today'),
          h('small', { class: 'hint' }, `${n(sum('week'))} this week`),
        ),
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n(sum('month'))),
          h('span', {}, 'Last 30 days'),
          h('small', { class: 'hint' }, `${n(r.total)} in all`),
        ),
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n(sum('month', ['warn']))),
          h('span', {}, 'Warnings (30 days)'),
          h('small', { class: 'hint' }, `${n(sum('all', ['warn']))} ever`),
        ),
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n(sum('month', ['timeout']))),
          h('span', {}, 'Timeouts (30 days)'),
          h('small', { class: 'hint' }, `${n(sum('all', ['timeout']))} ever`),
        ),
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n(sum('month', ['kick', 'ban']))),
          h('span', {}, 'Kicks and bans (30 days)'),
          h('small', { class: 'hint' }, `${n(sum('all', ['kick']))} kicks, ${n(sum('all', ['ban']))} bans ever`),
        ),
        h(
          'div',
          { class: 'stat' },
          h('b', {}, n((st.mods.find((m) => m.id === 'auto') || {}).count)),
          h('span', {}, 'By AutoMod (ever)'),
          h('small', { class: 'hint' }, `${n(st.people)} member${st.people === 1 ? ' has' : 's have'} a case`),
        ),
      );

      // who acts, and who gets acted on
      const modsCard = h(
        'div',
        { class: 'card' },
        h('h3', {}, 'Who moderates'),
        st.mods.length
          ? h(
              'div',
              { class: 'list ranks' },
              st.mods.map((m, i) =>
                h(
                  'button',
                  {
                    type: 'button',
                    class: 'rankrow',
                    title: 'Show only their cases',
                    onclick: () => {
                      S.caseMod = m.id;
                      modSel.value = m.id;
                      paint();
                      logCard.scrollIntoView({ behavior: 'smooth', block: 'start' });
                    },
                  },
                  h('span', { class: 'muted' }, `${i + 1}.`),
                  h(
                    'span',
                    { class: 'grow' },
                    m.id === 'auto' ? 'AutoMod' : who(m.id),
                    h(
                      'small',
                      { class: 'muted' },
                      Object.entries(m.kinds)
                        .sort((a, b) => b[1] - a[1])
                        .map(([k, c]) => kindCount(c, k))
                        .join(' · '),
                    ),
                  ),
                  h('b', {}, n(m.count)),
                  h('small', { class: 'muted' }, agoText(m.last)),
                ),
              ),
            )
          : h('p', { class: 'muted' }, 'Nobody has moderated yet.'),
      );
      const membersCard = h(
        'div',
        { class: 'card' },
        h('h3', {}, 'Members with the most cases'),
        st.members.length
          ? h(
              'div',
              { class: 'list ranks' },
              st.members.map((m, i) =>
                h(
                  'button',
                  {
                    type: 'button',
                    class: 'rankrow',
                    'data-member': m.id,
                    title: 'Show their whole history',
                    onclick: () => onlyMember(m.id),
                  },
                  h('span', { class: 'muted' }, `${i + 1}.`),
                  h(
                    'span',
                    { class: 'grow' },
                    m.name || who(m.id),
                    h(
                      'small',
                      { class: 'muted' },
                      m.warnings
                        ? `${m.warnings} warning${m.warnings === 1 ? '' : 's'} standing`
                        : 'no warnings standing',
                    ),
                  ),
                  h('b', {}, n(m.count)),
                  h('small', { class: 'muted' }, agoText(m.last)),
                ),
              ),
            )
          : h('p', { class: 'muted' }, 'Nobody yet.'),
      );

      // the log itself
      const body = h('div', { class: 'modlog' });
      const count = h('span', { class: 'muted small' });
      const findBox = h('input', {
        type: 'search',
        placeholder: 'Search member, reason, moderator or #number',
        'aria-label': 'Search the log',
        value: S.caseFind,
        oninput: (e) => {
          S.caseFind = e.target.value;
          paint();
        },
      });
      const types = ['all', ...new Set([...Object.keys(st.kinds), ...r.cases.map((c) => c.type)])];
      const kindSel = h(
        'select',
        {
          'aria-label': 'Kind of case',
          onchange: (e) => {
            S.caseType = e.target.value;
            paint();
          },
        },
        types.map((t) =>
          h('option', { value: t, selected: t === S.caseType }, t === 'all' ? 'Every kind' : CASE_WORDS[t] || t),
        ),
      );
      const mods = [...new Set(r.cases.map((c) => c.modId || 'auto'))];
      const modSel = h(
        'select',
        {
          'aria-label': 'Moderator',
          onchange: (e) => {
            S.caseMod = e.target.value;
            paint();
          },
        },
        [
          h('option', { value: 'all' }, 'Every moderator'),
          ...mods.map((m) => h('option', { value: m, selected: m === S.caseMod }, m === 'auto' ? 'AutoMod' : who(m))),
        ],
      );
      const periodSel = h(
        'select',
        {
          'aria-label': 'When',
          onchange: (e) => {
            S.casePeriod = e.target.value;
            paint();
          },
        },
        PERIODS.map(([v, l]) => h('option', { value: v, selected: v === S.casePeriod }, l)),
      );
      let shown = [];
      const exportCsv = () => {
        const q = (v) => `"${String(v == null ? '' : v).replace(/"/g, '""')}"`;
        const lines = [
          [
            'Case',
            'When',
            'Kind',
            'Member',
            'Member ID',
            'Reason',
            'Moderator',
            'Moderator ID',
            'Length',
            'Notes',
            'Message sent to them',
          ]
            .map(q)
            .join(','),
        ].concat(
          shown.map((c) =>
            [
              c.id,
              c.at ? new Date(c.at).toISOString() : '',
              CASE_WORDS[c.type] || c.type,
              who(c.targetId, c.targetTag),
              c.targetId,
              c.reason,
              byWho(c),
              c.modId || '',
              lengthWords(c.durationMs) || '',
              c.notes || '',
              String(c.told || '').replace(/\*\*/g, ''),
            ]
              .map(q)
              .join(','),
          ),
        );
        const url = URL.createObjectURL(new Blob([lines.join('\r\n')], { type: 'text/csv;charset=utf-8' }));
        const a = h('a', { href: url, download: `moderation-log-${new Date().toISOString().slice(0, 10)}.csv` });
        document.body.append(a);
        a.click();
        a.remove();
        setTimeout(() => URL.revokeObjectURL(url), 5000);
        toast(`Saved ${shown.length} case${shown.length === 1 ? '' : 's'}.`);
      };
      const plainTold = (t) => String(t || '').replace(/\*\*/g, '');
      const historyOf = (id) => r.cases.filter((c) => c.targetId === id);
      const detail = (c) => {
        const past = historyOf(c.targetId);
        const fact = (label, value) =>
          value == null || value === ''
            ? null
            : h('div', {}, h('span', { class: 'muted small' }, label), h('b', {}, value));
        return h(
          'div',
          { class: 'casedetail' },
          h('p', { class: 'casereason' }, c.reason || 'No reason given.'),
          c.told
            ? h(
                'div',
                { class: 'card' },
                h(
                  'span',
                  { class: 'muted small' },
                  c.dm === false
                    ? 'Not sent (DMs to members were off). They would have been told:'
                    : 'Exact message sent to them (DM)',
                ),
                h('p', {}, plainTold(c.told)),
              )
            : null,
          h(
            'div',
            { class: 'facts' },
            fact('When', c.at ? when(c.at) : null),
            fact('Member', who(c.targetId, c.targetTag)),
            fact('By', byWho(c)),
            fact('Length', lengthWords(c.durationMs)),
            fact('Notes', c.notes),
            fact(
              'Their record',
              `${past.length} case${past.length === 1 ? '' : 's'}: ${Object.entries(
                past.reduce((a, x) => {
                  a[x.type] = (a[x.type] || 0) + 1;
                  return a;
                }, {}),
              )
                .map(([k, v]) => kindCount(v, k))
                .join(', ')}`,
            ),
            fact('First case', past.length ? when(past[past.length - 1].at) : null),
          ),
          h(
            'div',
            { class: 'btns' },
            h(
              'button',
              { class: 'btn quiet small', type: 'button', onclick: () => onlyMember(c.targetId) },
              'All their cases',
            ),
            h(
              'button',
              {
                class: 'btn quiet small',
                type: 'button',
                onclick: () => act('warn', c.targetId, who(c.targetId, c.targetTag)),
              },
              'Warn',
            ),
            h(
              'button',
              {
                class: 'btn quiet small',
                type: 'button',
                onclick: () => act('timeout', c.targetId, who(c.targetId, c.targetTag)),
              },
              'Time out',
            ),
            h(
              'button',
              {
                class: 'btn quiet small',
                type: 'button',
                onclick: () => act('kick', c.targetId, who(c.targetId, c.targetTag)),
              },
              'Kick',
            ),
            h(
              'button',
              {
                class: 'btn quiet small danger',
                type: 'button',
                onclick: () => act('ban', c.targetId, who(c.targetId, c.targetTag)),
              },
              'Ban',
            ),
            h(
              'button',
              {
                class: 'btn quiet small',
                type: 'button',
                onclick: () => window.BGLMenu.copy(c.targetId, 'Member ID copied.'),
              },
              'Copy member ID',
            ),
          ),
        );
      };
      const open = new Set();
      function paint() {
        const q = S.caseFind.trim().toLowerCase().replace(/^#/, '');
        const since = Date.now() - PERIODS.find((p) => p[0] === S.casePeriod)[2];
        shown = r.cases.filter(
          (c) =>
            (S.caseType === 'all' || c.type === S.caseType) &&
            (S.caseMod === 'all' || (c.modId || 'auto') === S.caseMod) &&
            (!c.at || c.at >= since) &&
            (!q ||
              String(c.id) === q ||
              `${who(c.targetId, c.targetTag)} ${c.targetId} ${c.reason || ''} ${byWho(c)} ${CASE_WORDS[c.type] || c.type} ${c.notes || ''} ${c.told || ''}`
                .toLowerCase()
                .includes(q)),
        );
        count.textContent = `${shown.length} of ${r.cases.length} shown${r.total > r.cases.length ? ` (${r.total} in all)` : ''}`;
        if (!shown.length) {
          body.replaceChildren(
            h(
              'p',
              { class: 'muted' },
              r.cases.length ? 'No case matches that.' : 'No cases yet. Nothing to worry about.',
            ),
          );
          return;
        }
        body.replaceChildren(
          h(
            'div',
            { class: 'logrow loghead', 'aria-hidden': 'true' },
            ['When', '#', 'What', 'Member', 'Reason', 'By'].map((x) => h('span', {}, x)),
          ),
          ...shown.map((c) => {
            const row = h(
              'div',
              {
                class: 'logrow' + (open.has(c.id) ? ' open' : ''),
                role: 'button',
                tabindex: '0',
                'aria-expanded': String(open.has(c.id)),
                'data-case': c.id,
                'data-member': c.targetId || '',
                onclick: () => {
                  if (open.has(c.id)) open.delete(c.id);
                  else open.add(c.id);
                  paint();
                },
                onkeydown: (e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    e.preventDefault();
                    e.currentTarget.click();
                  }
                },
              },
              h('span', { class: 'lwhen', title: c.at ? when(c.at) : '' }, c.at ? agoText(c.at) : '-'),
              h('span', { class: 'muted' }, `#${c.id}`),
              h('span', {}, kindPill(c.type)),
              h('b', { class: 'lwho' }, who(c.targetId, c.targetTag)),
              h(
                'span',
                { class: 'lwhy' },
                c.reason || h('i', { class: 'muted' }, 'No reason given'),
                c.durationMs ? h('span', { class: 'muted' }, ` · ${lengthWords(c.durationMs)}`) : null,
              ),
              h('span', { class: 'muted lby' }, byWho(c)),
            );
            return open.has(c.id) ? [row, detail(c)] : row;
          }),
        );
      }
      paint();
      // the right-click menu (menu.js) asks here what can be done with a case or a member
      S.caseMenu = (el) => {
        const c = el.dataset.case ? r.cases.find((x) => String(x.id) === el.dataset.case) : null;
        const id = el.dataset.member || (c && c.targetId);
        if (!id) return [];
        const name = who(id, c && c.targetTag);
        return [
          { heading: c ? `Case #${c.id} · ${name}` : name },
          { label: 'All their cases', icon: 'list', run: () => onlyMember(id) },
          { label: 'Warn…', icon: 'help', run: () => act('warn', id, name) },
          { label: 'Time out…', icon: 'stop', run: () => act('timeout', id, name) },
          { label: 'Kick…', icon: 'back', run: () => act('kick', id, name) },
          { label: 'Ban…', icon: 'lock', danger: true, run: () => act('ban', id, name) },
          { label: 'Copy member ID', icon: 'copy', run: () => window.BGLMenu.copy(id, 'Member ID copied.') },
          ...(c
            ? [
                {
                  label: 'Copy case',
                  icon: 'copy',
                  run: () =>
                    window.BGLMenu.copy(
                      `Case #${c.id} · ${CASE_WORDS[c.type] || c.type} · ${name} · ${c.reason || 'No reason given'} · By ${byWho(c)}${c.at ? ` · ${when(c.at)}` : ''}`,
                      'Case copied.',
                    ),
                },
              ]
            : []),
        ];
      };
      const logCard = h(
        'div',
        { class: 'card' },
        h('div', { class: 'row' }, h('h3', {}, 'Moderation log'), count),
        h(
          'div',
          { class: 'tools wrap' },
          findBox,
          kindSel,
          modSel,
          periodSel,
          h('button', { class: 'btn quiet', type: 'button', onclick: exportCsv }, 'Save as spreadsheet'),
        ),
        h(
          'p',
          { class: 'muted small' },
          'Click a case for everything about it, or right-click it to act on the member.',
        ),
        body,
        r.total > r.cases.length
          ? h(
              'div',
              { class: 'btns' },
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    S.caseMax = Math.min(500, S.caseMax + 200);
                    draw();
                  },
                },
                `Load more (${r.cases.length} of ${r.total})`,
              ),
            )
          : null,
      );
      return [
        tiles,
        caseChart(st.days.length ? st.days : Array.from({ length: 30 }, (_, ago) => ({ ago, counts: {} }))),
        h('div', { class: 'two' }, modsCard, membersCard),
        logCard,
        formBox,
      ];
    });
  }

  const CLOSED = { staff: 'Closed by staff', opener: 'Closed by the member', idle: 'Closed for being quiet' };
  const span = (ms) => {
    const m = Math.round(ms / 60000);
    return m < 1 ? 'under a minute' : m < 60 ? `${m} min` : `${Math.round(m / 60)} h`;
  };
  /** Saves a ticket's transcript as a file: the styled page (the same one Good Boy version 3 made), or plain text. */
  async function saveTranscript(guild, t, html) {
    const r = await call('ticket_transcript', { guild, number: t.number, html });
    const url = URL.createObjectURL(
      new Blob([r.content], { type: html ? 'text/html;charset=utf-8' : 'text/plain;charset=utf-8' }),
    );
    const a = h('a', { href: url, download: r.file });
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 5000);
  }
  const SEV_COLOUR = { urgent: 'var(--bad)', high: '#f08a4b', normal: 'var(--accent)', low: 'var(--good)' };
  /** Everything worth knowing about a server's tickets, worked out from the newest 500: the numbers, how quickly
   * staff answer and close, what they are about, how they end, who handles them and who opens them. */
  function ticketNumbers(r) {
    const T = r.tickets,
      now = Date.now(),
      DAY = 864e5;
    const n = (v) => Number(v || 0).toLocaleString();
    const inside = (t, from, to) => t >= now - from && t < now - to;
    const open = T.filter((t) => t.open),
      closed = T.filter((t) => !t.open && t.closed_at);
    const opened7 = T.filter((t) => inside(t.opened_at, 7 * DAY, 0)).length,
      opened14 = T.filter((t) => inside(t.opened_at, 14 * DAY, 7 * DAY)).length;
    const closed7 = closed.filter((t) => inside(t.closed_at, 7 * DAY, 0)).length;
    const reply = median(T.map((t) => t.first_response_ms)),
      toClose = median(closed.map((t) => t.closed_at - t.opened_at));
    const unanswered = open.filter((t) => t.first_response_ms == null).length;
    const answered = T.filter((t) => t.first_response_ms != null);
    const fast = answered.filter((t) => t.first_response_ms <= 15 * 6e4).length;
    const long = (ms) =>
      ms == null
        ? '—'
        : ms < 36e5
          ? span(ms)
          : ms < 2 * DAY
            ? `${Math.round(ms / 36e5)} h`
            : `${Math.round(ms / DAY)} days`;
    const tiles = h(
      'div',
      { class: 'stats' },
      h(
        'div',
        { class: 'stat' },
        h('b', {}, n(r.open)),
        h('span', {}, 'Open now'),
        h('small', { class: 'hint' }, `${n(open.filter((t) => !t.claimed_by).length)} not claimed`),
      ),
      h(
        'div',
        { class: 'stat' },
        h('b', {}, n(opened7)),
        h('span', {}, 'Opened this week'),
        h('small', { class: 'hint' }, versus(opened7, opened14) || ' '),
      ),
      h(
        'div',
        { class: 'stat' },
        h('b', {}, n(closed7)),
        h('span', {}, 'Closed this week'),
        h('small', { class: 'hint' }, `${n(r.total)} tickets in all`),
      ),
      h(
        'div',
        { class: 'stat' },
        h('b', {}, long(reply)),
        h('span', {}, 'Typical first reply'),
        h(
          'small',
          { class: 'hint' },
          answered.length ? `${Math.round((fast / answered.length) * 100)}% answered within 15 min` : 'no replies yet',
        ),
      ),
      h(
        'div',
        { class: 'stat' },
        h('b', {}, long(toClose)),
        h('span', {}, 'Typical time to close'),
        h('small', { class: 'hint' }, `from ${n(closed.length)} closed`),
      ),
      h(
        'div',
        { class: 'stat' },
        h('b', { class: unanswered ? 'bad' : '' }, n(unanswered)),
        h('span', {}, 'Open with no reply'),
        h('small', { class: 'hint' }, unanswered ? 'someone is waiting' : 'everyone has an answer'),
      ),
    );
    // 30 days: opened each day
    const bits = Array.from({ length: 30 }, (_, i) => {
      const ago = 29 - i;
      const start = new Date(now - ago * DAY);
      start.setHours(0, 0, 0, 0);
      const end = start.getTime() + DAY;
      const o = T.filter((t) => t.opened_at >= start.getTime() && t.opened_at < end).length;
      const c = closed.filter((t) => t.closed_at >= start.getTime() && t.closed_at < end).length;
      return {
        value: o,
        tip: `${ago === 0 ? 'Today' : ago === 1 ? 'Yesterday' : start.toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' })}: ${o} opened, ${c} closed`,
      };
    });
    const count = (key) => {
      const m = new Map();
      for (const t of T) {
        const k = key(t);
        if (k) m.set(k, (m.get(k) || 0) + 1);
      }
      return [...m.entries()].sort((a, b) => b[1] - a[1]);
    };
    const cats = count((t) => t.category_label || t.category);
    const sevs = ['urgent', 'high', 'normal', 'low']
      .map((id) => {
        const one = T.find((t) => t.severity.id === id);
        return [
          one ? one.severity.label.replace(/^\S+\s/, '') : id,
          T.filter((t) => t.severity.id === id).length,
          SEV_COLOUR[id],
        ];
      })
      .filter((x) => x[1]);
    const ends = count((t) => (t.open ? null : CLOSED[t.kind] || 'Closed'));
    // staff: who claims, who closes, and how fast the tickets they had were first answered
    const staff = new Map();
    const one = (p) => {
      const k = p.name || p.id;
      if (!staff.has(k)) staff.set(k, { name: k, claimed: 0, closed: 0, open: 0, replies: [] });
      return staff.get(k);
    };
    for (const t of T) {
      if (t.claimed_by) {
        const s = one(t.claimed_by);
        s.claimed++;
        if (t.open) s.open++;
        if (t.first_response_ms != null) s.replies.push(t.first_response_ms);
      }
      if (t.closed_by) one(t.closed_by).closed++;
    }
    const staffRows = [...staff.values()].sort((a, b) => b.claimed + b.closed - (a.claimed + a.closed)).slice(0, 10);
    const openers = count((t) => (t.opener && t.opener.name) || null).slice(0, 8);
    const busy = Array.from({ length: 24 }, (_, hr) => T.filter((t) => new Date(t.opened_at).getHours() === hr).length);
    const peak = busy.indexOf(Math.max(...busy));
    const table = staffRows.length
      ? h(
          'div',
          { class: 'stafftable' },
          h(
            'div',
            { class: 'staffrow head muted small' },
            h('span', {}, 'Staff'),
            h('span', {}, 'Claimed'),
            h('span', {}, 'Closed'),
            h('span', {}, 'Has open'),
            h('span', {}, 'Typical first reply'),
          ),
          staffRows.map((s) =>
            h(
              'div',
              { class: 'staffrow' },
              h('b', {}, s.name),
              h('span', {}, n(s.claimed)),
              h('span', {}, n(s.closed)),
              h('span', {}, n(s.open)),
              h('span', {}, long(median(s.replies))),
            ),
          ),
        )
      : h('p', { class: 'muted' }, 'Nobody has claimed or closed a ticket yet.');
    return [
      tiles,
      h(
        'div',
        { class: 'card' },
        h(
          'div',
          { class: 'row' },
          h('h3', {}, 'Opened each day'),
          h('span', { class: 'muted small' }, `${n(bits.reduce((a, b) => a + b.value, 0))} in 30 days`),
        ),
        barChart(bits, 'Tickets opened each day, last 30 days', ['30 days ago', 'Today']),
      ),
      h(
        'div',
        { class: 'two' },
        h('div', { class: 'card' }, h('h3', {}, 'What they are about'), spread(cats, 'tickets')),
        h('div', { class: 'card' }, h('h3', {}, 'How urgent'), spread(sevs, 'tickets')),
      ),
      h(
        'div',
        { class: 'two' },
        h(
          'div',
          { class: 'card' },
          h('h3', {}, 'Staff'),
          table,
          h('h3', {}, 'How they ended'),
          spread(ends, 'tickets'),
        ),
        h(
          'div',
          { class: 'card' },
          h('h3', {}, 'Who opens the most'),
          openers.length
            ? h(
                'div',
                { class: 'list' },
                openers.map(([name, c], i) =>
                  h('div', {}, h('span', {}, `${i + 1}. ${name}`), h('b', {}, plural(c, 'ticket', 'tickets'))),
                ),
              )
            : h('p', { class: 'muted' }, 'Nobody yet.'),
          h('h3', {}, 'When tickets come in'),
          barChart(
            busy.map((v, hr) => ({
              value: v,
              tip: `${HOUR_WORD(hr)}: ${plural(v, 'ticket', 'tickets')}`,
              colour: hr === peak && v ? 'var(--good)' : null,
            })),
            'Tickets by hour of the day',
            [HOUR_WORD(0), HOUR_WORD(12), HOUR_WORD(23)],
          ),
          T.length ? h('p', { class: 'muted small' }, `Most come in around ${HOUR_WORD(peak)}.`) : null,
        ),
      ),
      T.length < r.total
        ? h('p', { class: 'muted small' }, `Worked out from the newest ${n(T.length)} of ${n(r.total)} tickets.`)
        : null,
    ];
  }
  function pageTickets() {
    S.tkShow = S.tkShow || 'all';
    return withServer(
      'Tickets',
      'Who opened each ticket, who it is about, how urgent it is, and which moderator has it',
      async (guild) => {
        let r = await call('tickets', { guild, limit: 200, find: S.tkFind || undefined });
        const slot = h('div', { class: 'stack' });
        const list = h('div', { class: 'list' });
        const SEV = { urgent: 'pill bad', high: 'pill warn', normal: 'pill', low: 'pill good' };
        const name = (p) => (p && p.name) || null;
        const sevPill = (t) =>
          h(
            'span',
            { class: SEV[t.severity.id] || 'pill', title: 'How urgent' },
            t.severity.label.replace(/^\S+\s/, ''),
          );
        const status = (t) =>
          [
            t.open ? 'Open' : CLOSED[t.kind] || 'Closed',
            t.open
              ? t.claimed_by
                ? `claimed by ${name(t.claimed_by)}`
                : 'not claimed'
              : t.closed_by
                ? `closed by ${name(t.closed_by)}`
                : null,
            t.first_response_ms != null ? `first reply after ${span(t.first_response_ms)}` : 'no reply yet',
          ]
            .filter(Boolean)
            .join(' · ');
        const reload = async () => {
          r = await call('tickets', { guild, limit: 200, find: S.tkFind || undefined });
          paint();
        };
        const act = (t, what, text) => call('ticket_action', { guild, number: t.number, what, text: text || '' });
        // one ticket: everything about it, the conversation, and a box to answer from here
        const detail = async (n) => {
          const box = h('div', { class: 'stack' });
          const draw = async () => {
            let v;
            try {
              v = await call('ticket_view', { guild, number: n });
            } catch (e) {
              box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
              return;
            }
            const t = v.ticket;
            const mine = h('textarea', {
              rows: 3,
              maxlength: 1500,
              placeholder: t.open
                ? 'Write to them. It is sent in the ticket under your name and they are pinged.'
                : 'This ticket is closed.',
              disabled: t.open ? null : true,
            });
            const send = h('button', { class: 'btn', type: 'button', disabled: t.open ? null : true }, 'Send');
            send.addEventListener('click', () =>
              busy(send, async () => {
                await act(t, 'reply', mine.value);
                mine.value = '';
                toast('Sent.');
                await draw();
              }),
            );
            const chat = h(
              'div',
              { class: 'chat' },
              v.messages.length
                ? v.messages.map((m) =>
                    h(
                      'div',
                      { class: 'msgrow' + (m.bot ? ' bot' : '') + (m.deleted ? ' gone' : '') },
                      h(
                        'div',
                        { class: 'msghead' },
                        h('b', {}, m.author.name || 'Someone'),
                        m.bot ? h('span', { class: 'pill' }, 'bot') : null,
                        h('span', { class: 'muted small' }, when(m.at)),
                        m.deleted ? h('span', { class: 'muted small' }, 'deleted') : null,
                      ),
                      h('div', { class: 'msgtext' }, m.text || (m.files.length ? '' : '…')),
                      m.files.length ? h('div', { class: 'muted small' }, `Files: ${m.files.join(', ')}`) : null,
                    ),
                  )
                : [
                    h(
                      'p',
                      { class: 'muted' },
                      'Nothing has been said in this ticket yet (or the bot was not running to keep it).',
                    ),
                  ],
            );
            box.replaceChildren(
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: async () => {
                    slot.replaceChildren();
                    await reload();
                  },
                },
                '‹ All tickets',
              ),
              h(
                'div',
                { class: 'card' },
                h(
                  'div',
                  { class: 'row' },
                  h('h2', {}, `#${t.number} · ${t.category_label || t.category}`),
                  h(
                    'div',
                    { class: 'btns' },
                    sevPill(t),
                    h('span', { class: 'pill' }, t.open ? 'Open' : CLOSED[t.kind] || 'Closed'),
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: (e) => busy(e.currentTarget, () => saveTranscript(guild, t, true)),
                      },
                      'Save transcript',
                    ),
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: (e) => busy(e.currentTarget, () => saveTranscript(guild, t, false)),
                      },
                      'As text',
                    ),
                  ),
                ),
                h(
                  'div',
                  { class: 'facts' },
                  h('div', {}, h('span', { class: 'muted small' }, 'Opened by'), h('b', {}, name(t.opener) || '—')),
                  h(
                    'div',
                    {},
                    h('span', { class: 'muted small' }, 'About'),
                    h('b', {}, name(t.about) || 'Nobody in particular'),
                  ),
                  h('div', {}, h('span', { class: 'muted small' }, 'How urgent'), h('b', {}, t.severity.label)),
                  h(
                    'div',
                    {},
                    h('span', { class: 'muted small' }, t.open ? 'Moderator' : 'Handled by'),
                    h('b', {}, name(t.claimed_by) || (t.open ? 'Nobody yet' : name(t.closed_by) || '—')),
                  ),
                  h('div', {}, h('span', { class: 'muted small' }, 'Opened'), h('b', {}, when(t.opened_at))),
                ),
                t.open
                  ? h(
                      'div',
                      { class: 'btns' },
                      h(
                        'button',
                        {
                          class: 'btn quiet',
                          type: 'button',
                          onclick: (e) =>
                            busy(e.currentTarget, async () => {
                              toast(await act(t, 'claim'));
                              await draw();
                            }),
                        },
                        t.claimed_by ? 'Release it' : 'Claim it',
                      ),
                      h('button', { class: 'btn quiet', type: 'button', onclick: () => closeAsk(t, draw) }, 'Close'),
                    )
                  : t.resolution
                    ? h('p', { class: 'note' }, `How it ended: ${t.resolution}`)
                    : null,
              ),
              h(
                'div',
                { class: 'card' },
                h('h3', {}, 'The conversation'),
                chat,
                h('div', { class: 'field' }, h('label', {}, 'Your reply'), mine),
                h('div', { class: 'btns' }, send),
              ),
            );
            const el = chat;
            el.scrollTop = el.scrollHeight;
          };
          slot.replaceChildren(box);
          await draw();
          whileShown(box, 5000, async () => {
            if (box.querySelector('input:focus, textarea:focus, select:focus')) return;
            await draw();
          });
        };
        // closing asks how it ended (kept in the staff log)
        const closeAsk = (t, then) => {
          const input = h('textarea', {
            rows: 2,
            maxlength: 1500,
            placeholder: 'How it was resolved (kept in the staff log)',
          });
          const go = h('button', { class: 'btn', type: 'button' }, 'Close the ticket');
          go.addEventListener('click', () =>
            busy(go, async () => {
              toast(await act(t, 'close', input.value));
              (then || reload)();
            }),
          );
          const card = h(
            'div',
            { class: 'card' },
            h('h3', {}, `Close ticket #${t.number}`),
            input,
            h(
              'div',
              { class: 'btns' },
              go,
              h('button', { class: 'btn quiet', type: 'button', onclick: () => card.remove() }, 'Cancel'),
            ),
          );
          (slot.firstChild || slot).append(card);
          if (!slot.firstChild) slot.replaceChildren(card);
          input.focus();
        };
        const paint = () => {
          const shown = r.tickets.filter((t) => S.tkShow === 'all' || (S.tkShow === 'open') === t.open);
          list.replaceChildren(
            ...(shown.length
              ? shown.map((t) =>
                  h(
                    'div',
                    { class: 'case tk' },
                    h('span', { class: `dot ${t.open ? 'on' : ''}` }),
                    h(
                      'div',
                      { class: 'text' },
                      h(
                        'div',
                        { class: 'tkhead' },
                        h('b', {}, `#${t.number} · ${t.category_label || t.category}`),
                        sevPill(t),
                      ),
                      h(
                        'p',
                        { class: 'small' },
                        h('span', { class: 'muted' }, 'Opened by '),
                        name(t.opener) || '—',
                        t.about ? [h('span', { class: 'muted' }, ' · About '), h('b', {}, name(t.about))] : null,
                      ),
                      h('p', { class: 'muted small' }, status(t)),
                    ),
                    h(
                      'div',
                      { class: 'tkside' },
                      h('span', { class: 'muted small' }, when(t.opened_at)),
                      h(
                        'div',
                        { class: 'btns' },
                        h('button', { class: 'btn quiet', type: 'button', onclick: () => detail(t.number) }, 'Open'),
                        t.open
                          ? h(
                              'button',
                              {
                                class: 'btn quiet',
                                type: 'button',
                                onclick: (e) =>
                                  busy(e.currentTarget, async () => {
                                    toast(await act(t, 'claim'));
                                    await reload();
                                  }),
                              },
                              t.claimed_by ? 'Release' : 'Claim',
                            )
                          : null,
                        t.open
                          ? h('button', { class: 'btn quiet', type: 'button', onclick: () => closeAsk(t) }, 'Close')
                          : null,
                      ),
                    ),
                  ),
                )
              : [h('p', { class: 'muted' }, S.tkFind ? 'No ticket matches that.' : 'No tickets here.')]),
          );
        };
        // search what was said in every ticket (the archive), and the ticket number, the people and the category
        const find = h('input', {
          type: 'search',
          placeholder: 'Search every ticket: words anyone said, a number, a name',
          'aria-label': 'Search tickets',
          value: S.tkFind || '',
          oninput: (e) => {
            S.tkFind = e.target.value.trim();
            clearTimeout(S.tkT);
            S.tkT = setTimeout(() => reload().catch((er) => toast(er.message || String(er), true)), 300);
          },
        });
        const seg = h(
          'div',
          { class: 'segs', role: 'group', 'aria-label': 'Show' },
          [
            ['all', 'All'],
            ['open', 'Open'],
            ['closed', 'Closed'],
          ].map(([k, l]) =>
            h(
              'button',
              {
                class: 'seg',
                type: 'button',
                'aria-pressed': String(S.tkShow === k),
                onclick: (e) => {
                  S.tkShow = k;
                  for (const b of e.currentTarget.parentNode.children)
                    b.setAttribute('aria-pressed', String(b === e.currentTarget));
                  paint();
                },
              },
              l,
            ),
          ),
        );
        paint();
        return [
          ...ticketNumbers(
            S.tkFind
              ? await call('tickets', { guild, limit: 500 })
              : r.total > r.tickets.length
                ? await call('tickets', { guild, limit: 500 })
                : r,
          ),
          slot,
          h(
            'div',
            { class: 'card' },
            h('div', { class: 'tools' }, find, seg),
            list,
            r.total > r.tickets.length
              ? h('p', { class: 'muted small' }, `Showing the newest ${r.tickets.length} of ${r.total}.`)
              : null,
          ),
        ];
      },
    );
  }

  // What the bot has just seen, kept up to date while the page is open
  const ACT_KINDS = [
    ['all', 'Everything'],
    ['command', 'Commands'],
    ['mod', 'Moderation'],
    ['member', 'Joins and leaves'],
    ['ticket', 'Tickets'],
    ['level', 'Level-ups'],
    ['giveaway', 'Giveaways'],
    ['error', 'Problems'],
    ['music', 'Music'],
  ];
  const ACT_DOT = {
    mod: 'warn',
    member: 'on',
    ticket: 'info',
    level: 'on',
    giveaway: 'info',
    music: 'info',
    error: 'warn',
  };
  const ACT_KEPT = 200;
  /** Asks again every few seconds for as long as `el` is on the screen; leaving the page (or redrawing it) ends it. */
  function whileShown(el, every, work) {
    const again = async () => {
      if (!el.isConnected) return;
      try {
        await work();
      } catch {
        /* the next try may work */
      }
      if (el.isConnected) setTimeout(again, every);
    };
    setTimeout(again, every);
  }
  /** Arcade and Fishing, as in version 3: the games module's settings, split into the two pages. */
  // Arcade and Fishing had pages of their own that only repeated a few Games settings; those live on the Games module page.
  function pageActivity() {
    S.actKind = S.actKind || 'all';
    return withServer('Logs', 'What the bot has just seen', async (guild) => {
      const list = h('div', { class: 'list feed', 'aria-live': 'polite' });
      const empty = h('p', { class: 'muted' });
      const count = h('p', { class: 'muted small' });
      let all = [],
        last = 0;
      const row = (e) =>
        h(
          'div',
          { class: 'case', 'data-kind': e.kind, hidden: S.actKind !== 'all' && S.actKind !== e.kind },
          h('span', { class: `dot ${ACT_DOT[e.kind] || ''}` }),
          h('div', { class: 'text' }, h('span', {}, e.text)),
          h(
            'span',
            { class: 'muted small' },
            new Date(e.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' }),
          ),
        );
      // like Good Boy version 3's module health: what went wrong lately, from the same feed
      const health = h('div', { class: 'health' });
      const checkHealth = () => {
        const recent = all.filter((e) => e.kind === 'error' && Date.now() - e.at < 10 * 60 * 1000);
        const last = all.filter((e) => e.kind === 'error').pop();
        health.className = `health ${recent.length ? 'bad' : 'good'}`;
        health.replaceChildren(
          h(
            'b',
            {},
            recent.length
              ? `${recent.length} problem${recent.length === 1 ? '' : 's'} in the last 10 minutes`
              : 'No problems in the last 10 minutes',
          ),
          last
            ? h(
                'span',
                { class: 'muted small' },
                ` · Last: ${last.text} (${new Date(last.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })})`,
              )
            : null,
        );
      };
      const sum = () => {
        checkHealth();
        const shown = all.filter((e) => S.actKind === 'all' || e.kind === S.actKind).length;
        empty.hidden = shown > 0;
        empty.textContent = all.length
          ? 'Nothing of that kind yet.'
          : S.o.live.phase === 'online'
            ? 'Nothing yet. Things show up here as they happen.'
            : 'Nothing yet. Start the bot and things show up here as they happen.';
        count.textContent = all.length
          ? `Showing the newest ${shown.toLocaleString()}. This list is kept only while Good Boy is open, and never holds what anyone wrote.`
          : '';
      };
      // only what is new is asked for and added, newest on top; the oldest rows are dropped past the limit
      const load = async () => {
        const r = await call('activity', { guild, sinceId: last });
        if (r.last_id < last) {
          all = [];
          list.replaceChildren();
        }
        last = r.last_id;
        for (const e of r.entries) {
          all.push(e);
          list.prepend(row(e));
        }
        while (all.length > ACT_KEPT) {
          all.shift();
          list.lastElementChild?.remove();
        }
        sum();
      };
      const kind = h(
        'select',
        {
          'aria-label': 'Kind of activity',
          onchange: (e) => {
            S.actKind = e.target.value;
            for (const el of list.children) el.hidden = S.actKind !== 'all' && el.dataset.kind !== S.actKind;
            sum();
          },
        },
        ACT_KINDS.map(([k, l]) => h('option', { value: k, selected: k === S.actKind }, l)),
      );
      await load();
      whileShown(list, 3000, load);
      return [
        h(
          'div',
          { class: 'card' },
          health,
          h(
            'div',
            { class: 'tools' },
            kind,
            h('span', { class: 'live muted small' }, h('span', { class: 'dot on' }), 'Updates by itself'),
          ),
          empty,
          list,
          count,
        ),
      ];
    });
  }

  // Music: the page from Good Boy 3.1 (a library on the left, the player bar along the bottom)
  function pageMusic() {
    return withServer('Music', 'Play songs, keep playlists and control the player', async (guild) => {
      const root = h('div', { class: 'gbm-wrap' });
      // the page asks the way Good Boy version 3's dashboard did; each request goes to the program by name
      const api = async (path, body) => {
        const m = /\/modules\/music\/(actions|views)\/([a-z]+)(?:\?(.*))?$/.exec(path);
        if (!m) throw new Error('The music page asked for something unknown.');
        const args = m[1] === 'views' ? Object.fromEntries(new URLSearchParams(m[3] || '')) : body || {};
        return call('music_api', { guild, kind: m[1] === 'views' ? 'view' : 'action', name: m[2], args });
      };
      queueMicrotask(() =>
        window.GBMusic.mount(root, {
          gid: guild,
          admin: true,
          api,
          toast,
          openSettings: () => {
            S.open = 'music';
            go('servers');
          },
        }),
      );
      // live: ask again every few seconds so the bar and queue follow what happens in Discord
      whileShown(root, 4000, async () => {
        if (root.querySelector('input:focus, textarea:focus')) return;
        window.GBMusic.refresh();
      });
      return [root];
    });
  }

  // Inactive members: find the quiet ones, keep the ones that matter, remove the rest in one go
  const WHY = { never: 'Never sent a message', quiet: 'Gone quiet', unverified: 'Never got past verification' };
  function pageInactive() {
    S.inShow = S.inShow || 'all';
    S.inFind = S.inFind || '';
    S.inPick = S.inPick || new Set();
    return withServer('Members', 'Find who has gone quiet and clean up in a few clicks', async (guild) => {
      const box = h('div', { class: 'stack big' });
      const [first, pulse] = await Promise.all([
        call('inactive_view', { guild }),
        call('pulse', { guild }).catch(() => null),
      ]);
      let v = first;
      const everyone = pulse ? (pulse.now.members ?? [...pulse.members].reverse().find((x) => x != null)) : null;
      await learn(
        guild,
        v.keeps.map((k) => k.id),
      );
      const reload = async () => {
        v = await call('inactive_view', { guild });
        await learn(
          guild,
          v.keeps.map((k) => k.id),
        );
        paint();
      };
      const rule = (label, value) => h('span', { class: 'chip' }, h('b', {}, value), ' ', label);
      const days = h('input', {
        type: 'number',
        min: 7,
        max: 365,
        value: S.inDays || v.rules.days || 30,
        'aria-label': 'Days without activity',
      });
      const scan = h('button', { class: 'btn', type: 'button' }, v.snapshot ? 'Scan again' : 'Scan the server');
      scan.addEventListener('click', () =>
        busy(scan, async () => {
          S.inDays = Number(days.value) || null;
          S.inPick = new Set();
          const before = v.snapshot ? v.snapshot.at : 0;
          await call('inactive_scan', { guild, days: S.inDays });
          // the member list comes from Discord, so the answer arrives a moment later
          for (let i = 0; i < 40; i++) {
            await new Promise((r) => setTimeout(r, 1500));
            await reload();
            if (v.snapshot && v.snapshot.at !== before) break;
          }
          toast(
            v.snapshot && v.snapshot.at !== before
              ? 'Scan finished.'
              : 'Discord is taking a while. Press the button again in a minute.',
            !(v.snapshot && v.snapshot.at !== before),
          );
        }),
      );
      const rows = () => {
        const snap = v.snapshot;
        if (!snap) return [];
        const q = S.inFind.toLowerCase();
        return snap.rows.filter(
          (r) =>
            (S.inShow === 'all' ||
              (S.inShow === 'never' && r.why === 'never') ||
              (S.inShow === 'once' && r.why === 'quiet') ||
              (S.inShow === 'unverified' && r.why === 'unverified')) &&
            (!q || `${r.name} ${r.id}`.toLowerCase().includes(q)),
        );
      };
      const csv = (list) =>
        [
          'id,name,why,last_active,total_messages,joined,can_kick',
          ...list.map((r) =>
            [
              r.id,
              `"${String(r.name).replace(/"/g, '""')}"`,
              r.why,
              r.last || '',
              r.total,
              r.joined ? new Date(r.joined).toISOString().slice(0, 10) : '',
              r.kickable,
            ].join(','),
          ),
        ].join('\n');
      function paint() {
        const snap = v.snapshot,
          list = rows();
        const picked = list.filter((r) => S.inPick.has(r.id) && r.kickable);
        const t = snap ? snap.tiers : null;
        const tile = (n, l, show) => {
          const el = h('div', { class: 'stat' }, h('b', {}, Number(n).toLocaleString()), h('span', {}, l));
          if (show) {
            el.classList.add('pressable');
            el.setAttribute('role', 'button');
            el.tabIndex = 0;
            el.title = 'Show them in the list';
            const pick = () => {
              S.inShow = show;
              paint();
              box
                .querySelector('.inlist')
                ?.scrollIntoView({ behavior: motionNow() === 'less' ? 'auto' : 'smooth', block: 'start' });
            };
            el.onclick = pick;
            el.onkeydown = (e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                pick();
              }
            };
          }
          return el;
        };
        // how long each listed member has been quiet, from their last activity
        const quietFor = (r) =>
          r.why === 'never' || !r.last ? null : Math.floor((Date.now() - Date.parse(r.last)) / 864e5);
        const bands = snap
          ? [
              ['Never spoke', snap.rows.filter((r) => r.why === 'never').length, 'var(--bad, #ff6b7d)'],
              ['Unverified', snap.rows.filter((r) => r.why === 'unverified').length, 'var(--warn, #f3b94a)'],
              ...[
                [0, 59, `Under 60 days`],
                [60, 89, '60 to 89 days'],
                [90, 179, '90 to 179 days'],
                [180, 1e9, '180 days or more'],
              ].map(([a, b, l]) => [
                l,
                snap.rows.filter(
                  (r) => r.why === 'quiet' && quietFor(r) != null && quietFor(r) >= a && quietFor(r) <= b,
                ).length,
              ]),
            ]
          : [];
        const kickable = snap ? snap.rows.filter((r) => r.kickable).length : 0;
        const talkers = snap ? snap.rows.filter((r) => r.total > 0) : [];
        const insight = snap
          ? h(
              'div',
              { class: 'two' },
              h(
                'div',
                { class: 'card' },
                h('h3', {}, 'How long they have been quiet'),
                spread(
                  bands.filter((b) => b[1] > 0),
                  'members',
                ),
              ),
              h(
                'div',
                { class: 'card' },
                h('h3', {}, 'The bigger picture'),
                h(
                  'div',
                  { class: 'facts' },
                  fact(
                    'Share of the server',
                    everyone ? `${Math.round((snap.rows.length / everyone) * 100)}%` : '—',
                    everyone ? `${snap.rows.length.toLocaleString()} of ${everyone.toLocaleString()} members` : null,
                  ),
                  fact(
                    'The bot can remove',
                    kickable.toLocaleString(),
                    kickable < snap.rows.length
                      ? `${(snap.rows.length - kickable).toLocaleString()} have a role above the bot`
                      : 'all of them',
                  ),
                  fact(
                    'Used to talk',
                    talkers.length.toLocaleString(),
                    talkers.length
                      ? `${talkers.reduce((a, r) => a + r.total, 0).toLocaleString()} messages between them`
                      : 'nobody listed ever spoke',
                  ),
                  fact('Kept on purpose', v.keeps.length.toLocaleString(), 'never listed'),
                  fact(
                    'Removed so far',
                    v.log.reduce((a, e) => a + e.count, 0).toLocaleString(),
                    v.log.length ? `last ${when(v.log[0].at)}` : 'nobody yet',
                  ),
                ),
              ),
            )
          : null;
        const tabs = h(
          'div',
          { class: 'segs', role: 'group', 'aria-label': 'Show' },
          [
            ['all', 'Everyone'],
            ['never', 'Never spoke'],
            ['once', 'Went quiet'],
            ['unverified', 'Unverified'],
          ].map(([k, l]) =>
            h(
              'button',
              {
                class: 'seg',
                type: 'button',
                'aria-pressed': String(S.inShow === k),
                onclick: () => {
                  S.inShow = k;
                  paint();
                },
              },
              l,
            ),
          ),
        );
        const kick = h(
          'button',
          { class: 'btn danger', type: 'button', disabled: picked.length === 0 },
          picked.length ? `Remove ${picked.length} selected` : 'Remove selected',
        );
        kick.addEventListener('click', () => {
          if (kick.dataset.sure !== '1') {
            kick.dataset.sure = '1';
            kick.textContent = `Press again to remove ${picked.length}`;
            setTimeout(() => {
              kick.dataset.sure = '';
              kick.textContent = picked.length ? `Remove ${picked.length} selected` : 'Remove selected';
            }, 5000);
            return;
          }
          busy(kick, async () => {
            const n = await call('inactive_kick', { guild, ids: picked.map((r) => r.id), days: snap.days });
            toast(`Removing ${n} members. They can rejoin with an invite.`);
            S.inPick = new Set();
            setTimeout(reload, 4000);
          });
        });
        box.replaceChildren(
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h(
                'div',
                { class: 'text' },
                h('h3', {}, 'Rules in force'),
                h(
                  'p',
                  { class: 'muted small' },
                  'Staff, bots, kept members and people who joined recently are never listed.',
                ),
              ),
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    S.open = 'stats';
                    go('servers');
                  },
                },
                'Change the rules',
              ),
            ),
            h(
              'div',
              { class: 'chips' },
              rule('days quiet', v.rules.days),
              v.rules.ghostDays ? rule('days for people who never spoke', v.rules.ghostDays) : null,
              v.rules.protectMessages
                ? rule(`messages protect a veteran (wait ${v.rules.days * 2} days)`, v.rules.protectMessages)
                : null,
              v.rules.unverifiedDays ? rule('days behind the verification gate', v.rules.unverifiedDays) : null,
              rule('we-miss-you message', v.rules.warn ? 'on' : 'off'),
              rule('removal by itself', v.rules.auto === 'kick' ? `on, up to ${v.rules.autoMax}` : 'off'),
            ),
          ),
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'tools' },
              h('label', { class: 'muted' }, 'Quiet for '),
              days,
              h('span', { class: 'muted' }, 'days'),
              scan,
            ),
            snap
              ? h(
                  'p',
                  { class: 'muted small' },
                  `Last scan ${when(snap.at)} · Looking back ${snap.days} days${snap.short ? ` · ⚠ activity has only been tracked for ${snap.covered} days, so "never spoke" may just mean before tracking began` : ''}`,
                )
              : h(
                  'p',
                  { class: 'muted' },
                  'Nothing scanned yet. The bot must be running, because the member list comes from Discord.',
                ),
          ),
          t
            ? h(
                'div',
                { class: 'stats' },
                tile(t.all, 'Listed', 'all'),
                tile(t.d60, 'Quiet 60+ days'),
                tile(t.d90, 'Quiet 90+ days'),
                tile(t.never, 'Never sent a message', 'never'),
                t.unverified ? tile(t.unverified, 'Still unverified', 'unverified') : null,
              )
            : null,
          insight,
          snap
            ? h(
                'div',
                { class: 'card inlist' },
                h(
                  'div',
                  { class: 'tools' },
                  h('input', {
                    type: 'search',
                    placeholder: 'Search by name or ID',
                    'aria-label': 'Search',
                    value: S.inFind,
                    oninput: (e) => {
                      S.inFind = e.target.value;
                      clearTimeout(S.inT);
                      S.inT = setTimeout(paint, 200);
                    },
                  }),
                  tabs,
                ),
                h(
                  'div',
                  { class: 'btns' },
                  h(
                    'button',
                    {
                      class: 'btn quiet',
                      type: 'button',
                      onclick: () => {
                        for (const r of list) if (r.kickable) S.inPick.add(r.id);
                        paint();
                      },
                    },
                    `Select all ${list.filter((r) => r.kickable).length}`,
                  ),
                  h(
                    'button',
                    {
                      class: 'btn quiet',
                      type: 'button',
                      onclick: () => {
                        S.inPick = new Set();
                        paint();
                      },
                    },
                    'Clear',
                  ),
                  h(
                    'button',
                    {
                      class: 'btn quiet',
                      type: 'button',
                      onclick: async () => {
                        try {
                          await navigator.clipboard.writeText(csv(list));
                          toast('Copied. Paste it into a spreadsheet.');
                        } catch {
                          toast('Copying is not allowed here.', true);
                        }
                      },
                    },
                    'Copy as spreadsheet',
                  ),
                  h('span', { class: 'grow' }),
                  kick,
                ),
                list.length
                  ? h(
                      'div',
                      { class: 'list' },
                      list.slice(0, 300).map((r) =>
                        h(
                          'div',
                          { class: 'case' },
                          h('input', {
                            type: 'checkbox',
                            'aria-label': `Select ${r.name}`,
                            checked: S.inPick.has(r.id),
                            disabled: !r.kickable,
                            onchange: (e) => {
                              if (e.target.checked) S.inPick.add(r.id);
                              else S.inPick.delete(r.id);
                              paint();
                            },
                          }),
                          h(
                            'div',
                            { class: 'text' },
                            h('b', {}, r.name || `Member ${String(r.id).slice(-4)}`),
                            h(
                              'p',
                              { class: 'muted small' },
                              [
                                WHY[r.why],
                                r.last ? `last active ${r.last}` : 'no activity on record',
                                r.total ? `${r.total.toLocaleString()} messages` : null,
                                r.joined ? `joined ${new Date(r.joined).toLocaleDateString()}` : null,
                                r.kickable ? null : "can't be removed by the bot",
                              ]
                                .filter(Boolean)
                                .join(' · '),
                            ),
                          ),
                          h(
                            'button',
                            {
                              class: 'btn quiet',
                              type: 'button',
                              onclick: (e) =>
                                busy(e.currentTarget, async () => {
                                  await call('inactive_keep', { guild, user: r.id, keep: true });
                                  toast(`${r.name} will never be listed.`);
                                  snap.rows = snap.rows.filter((x) => x.id !== r.id);
                                  await reload();
                                }),
                            },
                            'Keep',
                          ),
                        ),
                      ),
                    )
                  : h('p', { class: 'muted' }, 'Nobody matches. Nothing to clean up.'),
                list.length > 300
                  ? h(
                      'p',
                      { class: 'muted small' },
                      `Showing the first 300 of ${list.length.toLocaleString()}. Use the search or the filters to narrow it down.`,
                    )
                  : null,
              )
            : null,
          (() => {
            const pick = memberPicker(guild);
            const add = h('button', { class: 'btn', type: 'button' }, 'Keep them');
            add.addEventListener('click', () =>
              busy(add, async () => {
                if (!pick.id()) throw new Error('Pick a member first.');
                const name = pick.name();
                await call('inactive_keep', { guild, user: pick.id(), keep: true });
                toast(`${name} will never be listed.`);
                pick.clear();
                await reload();
              }),
            );
            return h(
              'div',
              { class: 'card' },
              h('h3', {}, v.keeps.length ? `Kept members (${v.keeps.length})` : 'Kept members'),
              h('p', { class: 'muted small' }, 'These are never listed as inactive.'),
              h('div', { class: 'tools' }, pick.el, add),
              v.keeps.length
                ? h(
                    'div',
                    { class: 'list' },
                    v.keeps.map((k) =>
                      h(
                        'div',
                        {},
                        h('span', {}, who(k.id)),
                        h(
                          'button',
                          {
                            class: 'btn quiet',
                            type: 'button',
                            onclick: (e) =>
                              busy(e.currentTarget, async () => {
                                await call('inactive_keep', { guild, user: k.id, keep: false });
                                await reload();
                              }),
                          },
                          'Stop keeping',
                        ),
                      ),
                    ),
                  )
                : null,
            );
          })(),
          v.log.length
            ? h(
                'div',
                { class: 'card' },
                h('h3', {}, 'Who was removed'),
                h(
                  'div',
                  { class: 'list' },
                  v.log.map((e) =>
                    h(
                      'div',
                      { class: 'case' },
                      h(
                        'div',
                        { class: 'text' },
                        h(
                          'b',
                          {},
                          `${e.count} member${e.count === 1 ? '' : 's'} · ${{ automatic: 'by itself', launcher: 'from the launcher', command: 'by command' }[e.how] || 'removed'}`,
                        ),
                        h(
                          'p',
                          { class: 'muted small' },
                          (e.members || [])
                            .slice(0, 12)
                            .map((m) => m.name || m.id)
                            .join(', ') + ((e.members || []).length > 12 ? '…' : ''),
                        ),
                      ),
                      h('span', { class: 'muted small' }, when(e.at)),
                    ),
                  ),
                ),
              )
            : null,
        );
      }
      paint();
      return [box];
    });
  }

  // AutoMod: every rule on one page (spam, scam links, words, links, mentions, repeats, capitals, emoji)
  /** AutoMod, one card per rule in plain words: what it does, a switch, what happens, and the numbers to fine-tune. */
  const AUTOMOD_RULES = [
    {
      id: 'scams',
      title: 'Scam and phishing links',
      icon: '🎣',
      about: 'Removes links that look like scams: fake giveaways, fake Discord and Steam pages, stolen-account links.',
      on: 'automodScams',
      action: 'scamsAction',
      tune: [],
    },
    {
      id: 'spam',
      title: 'Spam',
      icon: '💬',
      about: 'Stops someone flooding the chat with a lot of messages in a few seconds.',
      on: 'automodSpam',
      action: 'spamAction',
      tune: [
        ['spamMaxMessages', 'Allow this many messages…'],
        ['spamWindowSeconds', '…within this many seconds'],
      ],
    },
    {
      id: 'words',
      title: 'Banned words',
      icon: '🚫',
      about:
        'Removes messages with words or phrases you list. Type a word and press Enter; paste a whole list and it is split up for you.',
      on: 'automodWords',
      action: 'wordsAction',
      tune: [['bannedWords', 'Words and phrases to remove']],
      open: true,
    },
    {
      id: 'links',
      title: 'Links and invites',
      icon: '🔗',
      about: 'Removes links and Discord invites, except to the websites you allow.',
      on: 'automodLinks',
      action: 'linksAction',
      tune: [
        ['allowedDomains', 'Websites people may link to'],
        ['ownInvites', "Let this server's own invites through"],
        ['allowedInvites', 'Invites always allowed (partner servers)'],
      ],
    },
    {
      id: 'invites',
      title: 'Server invites only',
      icon: '✉️',
      about:
        "Removes invites to other Discord servers (self-promo). Other links are fine. Your own server's invites still work.",
      on: 'automodInvites',
      action: 'invitesAction',
      tune: [
        ['ownInvites', "Let this server's own invites through"],
        ['allowedInvites', 'Invites always allowed (partner servers)'],
      ],
    },
    {
      id: 'mentions',
      title: 'Mass mentions',
      icon: '📣',
      about: 'Removes messages that ping a lot of people at once.',
      on: null,
      action: 'mentionsAction',
      tune: [['maxMentions', 'Most people one message may mention (0 turns this rule off)']],
    },
    {
      id: 'repeat',
      title: 'Repeated messages',
      icon: '🔁',
      about: 'Stops someone sending the same message again and again.',
      on: 'automodRepeat',
      action: 'repeatAction',
      tune: [
        ['repeatMax', 'Allow the same message this many times…'],
        ['repeatWindowSeconds', '…within this many seconds'],
      ],
    },
    {
      id: 'caps',
      title: 'SHOUTING (capital letters)',
      icon: '🔠',
      about: 'Removes messages that are mostly capital letters.',
      on: 'automodCaps',
      action: 'capsAction',
      tune: [
        ['capsPercent', 'Remove when this much of the message is capitals (%)'],
        ['capsMinLetters', 'Ignore short messages (fewer letters than this)'],
      ],
    },
    {
      id: 'emoji',
      title: 'Too many emoji',
      icon: '😀',
      about: 'Removes messages stuffed with emoji.',
      on: 'automodEmoji',
      action: 'emojiAction',
      tune: [['emojiMax', 'Most emoji allowed in one message']],
    },
  ];
  function pageAutomod() {
    return withServer('AutoMod', 'Rules that act on messages by themselves', async (guild) => {
      const r = await call('settings', { guild, module: 'moderation' });
      const by = Object.fromEntries(r.settings.map((d) => [d.key, d]));
      const servers = await call('servers');
      const m = (servers.find((x) => x.id === guild) || { modules: [] }).modules.find((x) => x.id === 'moderation');
      const row = (key, label) => (by[key] ? settingRow(guild, 'moderation', { ...by[key], label }, r) : null);
      const active = (rule) => (rule.on ? !!(by[rule.on] || {}).value : Number((by.maxMentions || {}).value) > 0);
      const stat = h('div', { class: 'stats' });
      const tally = () => {
        const n = AUTOMOD_RULES.filter(active).length;
        stat.replaceChildren(
          h(
            'div',
            { class: 'stat' },
            h('b', {}, `${n} of ${AUTOMOD_RULES.length}`),
            h('span', {}, 'Rules switched on'),
          ),
        );
      };
      tally();
      const card = (rule) => {
        const sw = rule.on ? row(rule.on, 'Switch this rule on') : null;
        if (sw) sw.querySelector('input').addEventListener('change', () => setTimeout(tally, 400));
        return h(
          'div',
          { class: 'card rule' },
          h(
            'div',
            { class: 'rulehead' },
            h('span', { class: 'ruleicon', 'aria-hidden': 'true' }, rule.icon),
            h('div', { class: 'grow' }, h('h3', {}, rule.title), h('p', { class: 'muted' }, rule.about)),
          ),
          sw,
          rule.action ? row(rule.action, 'When someone breaks this rule') : null,
          rule.tune.length
            ? h(
                'details',
                { class: 'group', open: !!rule.open },
                h('summary', {}, h('span', {}, 'Fine-tune'), h('span', { class: 'small muted' }, 'numbers and lists')),
                h(
                  'div',
                  { class: 'settings' },
                  rule.tune.map(([k, l]) => row(k, l)),
                ),
              )
            : null,
        );
      };
      return [
        m && !m.on
          ? h(
              'div',
              { class: 'card note' },
              'Moderation is off in this server, so AutoMod does nothing yet. Turn it on in Modules.',
            )
          : null,
        stat,
        h(
          'div',
          { class: 'card' },
          h('h2', {}, 'The usual response'),
          h(
            'p',
            { class: 'muted' },
            'What AutoMod does when a rule catches something and the rule has no answer of its own below. Staff, bots and exempt roles are never caught. Every catch is recorded as a case.',
          ),
          h(
            'div',
            { class: 'settings' },
            row('automodAction', 'Usually, when a rule catches something'),
            row('automodTimeoutMinutes', 'If it times someone out, for how many minutes'),
            row('automodKeepSnippets', 'Keep a short preview of what was removed (so staff can see why)'),
          ),
        ),
        ...AUTOMOD_RULES.map(card),
        whereCard({ id: guild }, { id: 'moderation', name: 'AutoMod' }, r),
      ];
    });
  }

  // Economy: the treasury, taxes and the second currency
  const KIND_WORDS = {
    'tax:pay': 'Tax on payments',
    'tax:income': 'Tax on daily and work',
    'tax:withdraw': 'Bank withdrawal fees',
    'tax:winnings': 'Tax on game winnings',
    shop: 'Shop sales',
    'fee:exchange': 'Exchange fees',
    grant: 'Paid out',
    donation: 'Gifts from members',
    staff: 'Added by staff',
  };
  function pageEconomy() {
    return withServer(
      'Economy',
      'The money members hold, the treasury, taxes and the second currency',
      async (guild) => {
        const box = h('div', { class: 'stack big' });
        let v = await call('economy', { guild });
        const know = () =>
          learn(guild, [
            ...v.log.map((e) => e.user),
            ...v.top_gems.map((g) => g.user),
            ...(v.richest || []).map((r) => r.user),
          ]);
        await know();
        const reload = async () => {
          v = await call('economy', { guild });
          await know();
          paint();
        };
        const n = (x) => Number(x || 0).toLocaleString();
        const coin = (x) => `${n(x)} ${v.rates.currencyEmoji || ''}`.trim();
        const save = async (key, value, el) => {
          try {
            await call('setting_set', { guild, module: 'economy', key, value });
            v.rates[key] = value;
            toast('Saved');
          } catch (e) {
            toast(e.message, true);
            if (el) el.value = v.rates[key];
          }
        };
        const num = (key, label, hint, max = 50) =>
          h(
            'div',
            { class: 'field' },
            h('label', {}, label),
            h('input', {
              type: 'number',
              min: 0,
              max,
              value: v.rates[key] ?? 0,
              onchange: (e) => save(key, Number(e.target.value), e.target),
            }),
            hint ? h('p', { class: 'muted small' }, hint) : null,
          );
        const toggle = (key, label) =>
          h(
            'label',
            { class: 'setting inline' },
            h('span', {}, label),
            h('input', {
              type: 'checkbox',
              class: 'toggle',
              role: 'switch',
              checked: !!v.rates[key],
              onchange: (e) => {
                save(key, e.target.checked).then(reload);
              },
            }),
          );
        function give() {
          const pick = memberPicker(guild);
          const amount = h('input', { type: 'text', placeholder: 'For example: 500' });
          const reason = h('input', { type: 'text', maxlength: 120, placeholder: 'For example: Event winner' });
          const go = h('button', { class: 'btn', type: 'button' }, 'Pay out');
          go.addEventListener('click', () =>
            busy(go, async () => {
              if (!pick.id()) throw new Error('Pick a member first.');
              const left = await call('treasury_give', {
                guild,
                user: pick.id(),
                amount: Number(String(amount.value).replace(/[, ]/g, '')) || 0,
                reason: reason.value,
              });
              toast(`Paid out. The treasury has ${n(left)} left.`);
              pick.clear();
              amount.value = '';
              reason.value = '';
              await reload();
            }),
          );
          const f = (l, el) => h('div', { class: 'field' }, h('label', {}, l), el);
          return h(
            'div',
            { class: 'card' },
            h('h3', {}, 'Pay out from the treasury'),
            h(
              'p',
              { class: 'muted small' },
              'Prizes, event rewards, refunds. The reason is kept in the record. It never pays more than it has.',
            ),
            h('div', { class: 'grid2' }, f('Member', pick.el), f('Amount', amount)),
            f('Reason', reason),
            h('div', { class: 'btns' }, go),
          );
        }
        function addCoins() {
          const amount = h('input', { type: 'text', placeholder: 'For example: 50000' });
          const note = h('input', { type: 'text', maxlength: 100, placeholder: 'What it is for (optional)' });
          const go = h('button', { class: 'btn', type: 'button' }, 'Add to the treasury');
          go.addEventListener('click', () =>
            busy(go, async () => {
              const total = await call('treasury_add', {
                guild,
                amount: Number(String(amount.value).replace(/[, ]/g, '')) || 0,
                note: note.value,
              });
              toast(`Added. The treasury has ${n(total)}.`);
              amount.value = '';
              note.value = '';
              await reload();
            }),
          );
          const f = (l, el) => h('div', { class: 'field' }, h('label', {}, l), el);
          return h(
            'div',
            { class: 'card' },
            h('h3', {}, 'Add coins to the treasury'),
            h(
              'p',
              { class: 'muted small' },
              'Puts new coins in the treasury, for prizes and rewards you pay out later. It shows in the record as added by staff.',
            ),
            h('div', { class: 'grid2' }, f('Amount', amount), f('Note', note)),
            h('div', { class: 'btns' }, go),
          );
        }
        const net = (rows) => (rows || []).reduce((a, [, x]) => a + x, 0);
        /** All the money members hold: wallets and banks, the typical member, how it is spread and the richest ten. */
        function moneyNumbers() {
          const m = v.supply;
          if (!m) return null;
          const all = m.coins + m.bank;
          const share = all ? Math.round((m.top10 / all) * 100) : 0;
          const avg = m.holders ? Math.round(all / m.holders) : 0;
          const BANDS = ['Under 100', '100 to 999', '1,000 to 9,999', '10,000 to 99,999', '100,000 and up'];
          return h(
            'div',
            { class: 'stack big' },
            h(
              'div',
              { class: 'stats' },
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(all)),
                h('span', {}, 'Money members hold'),
                h('small', { class: 'hint' }, `${n(m.coins)} in wallets, ${n(m.bank)} in banks`),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(m.median)),
                h('span', {}, 'Typical member has'),
                h('small', { class: 'hint' }, `the average is ${n(avg)}`),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, `${share}%`),
                h('span', {}, 'Held by the richest 10'),
                h(
                  'small',
                  { class: 'hint' },
                  share > 60 ? 'a few hold most of it' : share > 30 ? 'fairly spread' : 'well spread',
                ),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(m.earned)),
                h('span', {}, 'Earned in all'),
                h('small', { class: 'hint' }, 'daily, work and games, ever'),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(m.holders)),
                h('span', {}, 'Members with money'),
                h('small', { class: 'hint' }, `of ${n(m.wallets)} wallets`),
              ),
            ),
            h(
              'div',
              { class: 'two' },
              board('Richest', v.richest || [], (r) => coin(r.coins)),
              h(
                'div',
                { class: 'card' },
                h('h3', {}, 'How much members have'),
                spread(
                  BANDS.map((b, i) => [b, m.bands[i] || 0]),
                  'members',
                ),
                h('p', { class: 'muted small' }, 'Wallet and bank together.'),
                h('h3', {}, 'Where it is kept'),
                spread(
                  [
                    ['In wallets', m.coins, 'var(--accent)'],
                    ['In banks', m.bank, 'var(--good)'],
                  ],
                  'coins',
                ),
                h('h3', {}, 'Treasury next to members'),
                spread(
                  [
                    ['Members hold', all, 'var(--accent)'],
                    ['Treasury', v.treasury.balance, 'var(--warn)'],
                  ],
                  'coins',
                ),
              ),
            ),
          );
        }
        function paint() {
          const t = v.treasury;
          const kinds = (rows) =>
            rows.length
              ? h(
                  'div',
                  { class: 'list' },
                  rows.map(([k, x]) =>
                    h(
                      'div',
                      {},
                      h('span', {}, KIND_WORDS[k] || k),
                      h('b', {}, `${x < 0 ? '−' : '+'}${n(Math.abs(x))}`),
                    ),
                  ),
                )
              : h('p', { class: 'muted' }, 'Nothing yet.');
          box.replaceChildren(
            !v.on
              ? h(
                  'div',
                  { class: 'card note' },
                  'Money is off in this server. Turn it on in Modules to use any of this.',
                )
              : null,
            moneyNumbers(),
            h(
              'div',
              { class: 'stats' },
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(t.balance)),
                h('span', {}, 'In the treasury'),
                h('small', { class: 'hint' }, `${signed(net(v.week))} this week`),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(t.collected)),
                h('span', {}, 'Collected in all'),
                h('small', { class: 'hint' }, 'taxes, fees, sales, gifts'),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, n(t.paid_out)),
                h('span', {}, 'Paid out'),
                h('small', { class: 'hint' }, 'prizes and rewards'),
              ),
              h(
                'div',
                { class: 'stat' },
                h('b', {}, signed(net(v.month))),
                h('span', {}, 'Treasury, 30 days'),
                h('small', { class: 'hint' }, 'in, less what went out'),
              ),
            ),
            h(
              'div',
              { class: 'two' },
              h(
                'div',
                { class: 'card' },
                h('div', { class: 'row' }, h('h3', {}, 'Treasury, last 7 days'), h('b', {}, signed(net(v.week)))),
                kinds(v.week),
              ),
              h(
                'div',
                { class: 'card' },
                h('div', { class: 'row' }, h('h3', {}, 'Treasury, last 30 days'), h('b', {}, signed(net(v.month)))),
                kinds(v.month),
              ),
            ),
            h(
              'div',
              { class: 'card' },
              h('h3', {}, 'Taxes'),
              h(
                'p',
                { class: 'muted small' },
                'All start at 0, so nothing changes until you choose. Taxes come off what members earn or move and go to the treasury.',
              ),
              h(
                'div',
                { class: 'grid2' },
                num('taxPay', 'Payments between members (%)', 'Comes off what the receiver gets'),
                num('taxIncome', 'Daily and work rewards (%)'),
                num('taxWithdraw', 'Bank withdrawals (%)'),
                num('taxWinnings', 'Game winnings (%)', 'Only on the profit, never the stake'),
              ),
              toggle('shopToTreasury', 'Shop sales go to the treasury (otherwise the coins disappear)'),
            ),
            h(
              'div',
              { class: 'card' },
              h('h3', {}, 'Second currency'),
              h(
                'p',
                { class: 'muted small' },
                'Members swap coins for it with /exchange. Staff can hand it out with the wallet form.',
              ),
              toggle('gemsEnabled', 'Turn the second currency on'),
              v.rates.gemsEnabled
                ? h(
                    'div',
                    { class: 'grid2' },
                    num(
                      'exchangeRate',
                      `${v.rates.currencyName || 'Coins'} for one ${v.rates.gemName || 'gem'}`,
                      null,
                      1000000,
                    ),
                    num('exchangeFee', 'Exchange fee, either way (%)', 'Goes to the treasury'),
                  )
                : null,
              v.rates.gemsEnabled && v.top_gems.length
                ? h(
                    'div',
                    { class: 'list' },
                    v.top_gems.map((g, i) =>
                      h(
                        'div',
                        {},
                        h('span', {}, `${i + 1}. ${who(g.user)}`),
                        h('b', {}, `${n(g.gems)} ${v.rates.gemEmoji || ''}`),
                      ),
                    ),
                  )
                : null,
              h('p', { class: 'muted small' }, 'The name and emoji are in Modules > Money > Settings.'),
            ),
            addCoins(),
            give(),
            h(
              'div',
              { class: 'card' },
              h('h3', {}, 'Record'),
              v.log.length
                ? h(
                    'div',
                    { class: 'list' },
                    v.log.map((e) =>
                      h(
                        'div',
                        { class: 'case' },
                        h(
                          'div',
                          { class: 'text' },
                          h(
                            'b',
                            {},
                            `${e.delta < 0 ? '−' : '+'}${n(Math.abs(e.delta))} · ${KIND_WORDS[e.kind] || e.kind}`,
                          ),
                          h(
                            'p',
                            { class: 'muted small' },
                            [e.user ? who(e.user) : null, e.note].filter(Boolean).join(' · ') || ' ',
                          ),
                        ),
                        h('span', { class: 'muted small' }, when(e.at)),
                      ),
                    ),
                  )
                : h('p', { class: 'muted' }, 'No taxes or fees collected yet.'),
            ),
          );
        }
        paint();
        return [box];
      },
    );
  }

  // Leavers: who left, how, and whether anything stood out (kept for a while, then forgotten)
  const HOW = { left: 'Left', kicked: 'Kicked', banned: 'Banned' };
  // The member list: staff first, then everyone else. Staff can change nicknames and roles, time out, kick or ban.
  // The bot checks every change against the person's own Discord rights and logs it under their name; the page only
  // hides what they can't do.
  const RANKS = [
    ['owner', 'Owner'],
    ['admin', 'Admins'],
    ['mod', 'Moderators'],
    ['member', 'Members'],
    ['bot', 'Bots'],
  ];
  const TIMEOUTS = [
    [1, '1 minute'],
    [5, '5 minutes'],
    [10, '10 minutes'],
    [60, '1 hour'],
    [360, '6 hours'],
    [1440, '1 day'],
    [10080, '1 week'],
    [40320, '4 weeks'],
  ];
  const roleDot = (r) =>
    h('i', { class: 'rdot', style: `--rc:${r.color && r.color !== '#000000' ? r.color : 'var(--ink-2)'}` });
  function pagePeople() {
    S.peopleQ ??= '';
    S.peopleRank ??= 'all';
    return withServer('Members', 'Everyone in the server, staff first', async (guild) => {
      const box = h('div', { class: 'stack' });
      const listBox = h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Loading members…'));
      let data = null;
      async function load() {
        try {
          data = await call('members_list', { guild, q: S.peopleQ, rank: S.peopleRank, cursor: null });
        } catch (e) {
          listBox.replaceChildren(h('p', { class: 'msg bad' }, e.message));
          return;
        }
        paint();
      }
      const find = h('input', {
        type: 'search',
        placeholder: 'Find a member by name, nickname or ID',
        'aria-label': 'Find a member',
        value: S.peopleQ,
        oninput: (e) => {
          S.peopleQ = e.target.value;
          clearTimeout(S.peopleT);
          S.peopleT = setTimeout(load, 250);
        },
      });
      const seg = h(
        'div',
        { class: 'seg', role: 'group', 'aria-label': 'Show' },
        [
          ['all', 'Everyone'],
          ['staff', 'Staff'],
          ['members', 'Members'],
          ['bots', 'Bots'],
        ].map(([k, l]) =>
          h(
            'button',
            {
              type: 'button',
              'aria-pressed': String(S.peopleRank === k),
              onclick: (e) => {
                S.peopleRank = k;
                for (const b of seg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
                load();
              },
            },
            l,
          ),
        ),
      );
      function paint() {
        const roleOf = new Map(data.roles.map((r) => [r.id, r]));
        const groups = RANKS.map(([rank, label]) => [rank, label, data.members.filter((m) => m.rank === rank)]).filter(
          ([, , list]) => list.length,
        );
        listBox.replaceChildren(
          ...(groups.length
            ? groups.map(([rank, label, list]) =>
                h(
                  'section',
                  { class: `card pgroup rank-${rank}` },
                  h('h2', {}, label, h('small', {}, list.length.toLocaleString())),
                  h(
                    'ul',
                    { class: 'plist' },
                    list.map((m) => personRow(m, roleOf)),
                  ),
                ),
              )
            : [h('div', { class: 'card empty' }, h('p', { class: 'muted' }, 'Nobody matches that.'))]),
          data.next
            ? h('p', { class: 'muted small' }, 'Showing the first part of the list. Search to find anyone else.')
            : null,
        );
      }
      function personRow(m, roleOf) {
        const roles = m.roles
          .map((id) => roleOf.get(id))
          .filter(Boolean)
          .sort((a, b) => b.position - a.position);
        const out = m.timed_out_until && m.timed_out_until > Date.now();
        const panel = h('div', { class: 'pmanage', hidden: true });
        const li = h(
          'li',
          { class: 'prow' },
          h(
            'div',
            { class: 'pmain' },
            m.avatar
              ? h('img', { class: 'pav', src: m.avatar, alt: '', referrerpolicy: 'no-referrer', loading: 'lazy' })
              : h('span', { class: 'pav pav-none', 'aria-hidden': 'true' }, (m.nick || m.name).charAt(0).toUpperCase()),
            h(
              'div',
              { class: 'pwho' },
              h('strong', {}, m.nick || m.name),
              h(
                'small',
                {},
                m.nick ? `${m.name} · ` : '',
                h(
                  'button',
                  {
                    type: 'button',
                    class: 'pid',
                    title: 'Copy ID',
                    onclick: async () => {
                      try {
                        await navigator.clipboard.writeText(m.id);
                        toast('ID copied.');
                      } catch {
                        toast(m.id);
                      }
                    },
                  },
                  `ID ${m.id}`,
                ),
              ),
            ),
            h(
              'div',
              { class: 'proles' },
              out
                ? h(
                    'span',
                    { class: 'ptag bad' },
                    `Timed out until ${new Date(m.timed_out_until).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })}`,
                  )
                : null,
              roles.slice(0, 4).map((r) => h('span', { class: 'rchip' }, roleDot(r), r.name)),
              roles.length > 4 ? h('span', { class: 'rchip more' }, `+${roles.length - 4}`) : null,
            ),
            m.rank === 'owner'
              ? h('span', { class: 'muted small pnote' }, 'The owner')
              : h(
                  'button',
                  {
                    type: 'button',
                    class: 'btn quiet',
                    'aria-expanded': 'false',
                    onclick: (e) => {
                      const open = panel.hidden;
                      panel.hidden = !open;
                      e.currentTarget.setAttribute('aria-expanded', String(open));
                      e.currentTarget.textContent = open ? 'Close' : 'Manage';
                      if (open) panel.replaceChildren(...manage(m, roles, roleOf));
                    },
                  },
                  'Manage',
                ),
          ),
          panel,
        );
        return li;
      }
      // what each action did comes back as a sentence; the list reloads so it shows the change
      async function doAct(name, args) {
        const r = await call(name, { guild, ...args });
        toast(r?.said || 'Done.');
        await load();
      }
      const act = (name, args, btn) => busy(btn, () => doAct(name, args));
      function manage(m, roles, roleOf) {
        const you = data.you;
        const cant = (what) => h('p', { class: 'muted small' }, `Your role can't ${what} here.`);
        const below = (r) => !r.managed && r.position < you.top_position;
        const nick = h('input', {
          type: 'text',
          value: m.nick || '',
          maxlength: 32,
          placeholder: m.name,
          'aria-label': 'Nickname',
        });
        const addable = data.roles
          .filter((r) => below(r) && !m.roles.includes(r.id) && r.name !== '@everyone')
          .sort((a, b) => b.position - a.position);
        const addRole = h(
          'select',
          { 'aria-label': 'Add a role' },
          h('option', { value: '' }, 'Add a role…'),
          addable.map((r) => h('option', { value: r.id }, r.name)),
        );
        const length = h(
          'select',
          { 'aria-label': 'How long' },
          TIMEOUTS.map(([v, l]) => h('option', { value: String(v), selected: v === 60 }, l)),
        );
        const why = h('input', {
          type: 'text',
          placeholder: 'Reason (shown in the mod log)',
          maxlength: 400,
          'aria-label': 'Reason',
        });
        const wipe = h(
          'select',
          { 'aria-label': 'Delete their recent messages' },
          [
            [0, 'Keep their messages'],
            [1, 'Delete the last day of messages'],
            [7, 'Delete the last week of messages'],
          ].map(([v, l]) => h('option', { value: String(v) }, l)),
        );
        const out = m.timed_out_until && m.timed_out_until > Date.now();
        const kickBtn = h('button', { type: 'button', class: 'btn danger' }, 'Kick');
        kickBtn.onclick = () =>
          confirmInline(kickBtn, `Kick ${m.nick || m.name}? They can join again with an invite.`, 'Kick them', () =>
            doAct('member_kick', { user: m.id, reason: why.value }),
          );
        const banBtn = h('button', { type: 'button', class: 'btn danger' }, 'Ban');
        banBtn.onclick = () =>
          confirmInline(
            banBtn,
            `Ban ${m.nick || m.name}? They can't come back until someone unbans them.`,
            'Ban them',
            () => doAct('member_ban', { user: m.id, reason: why.value, delete_days: Number(wipe.value) }),
          );
        return [
          h(
            'div',
            { class: 'pcol' },
            h('h3', {}, 'Nickname'),
            you.nick
              ? h(
                  'div',
                  { class: 'prow-form' },
                  nick,
                  h(
                    'button',
                    {
                      type: 'button',
                      class: 'btn',
                      onclick: (e) => act('member_nick', { user: m.id, nick: nick.value.trim() }, e.currentTarget),
                    },
                    'Save',
                  ),
                )
              : cant('change nicknames'),
            h('h3', {}, 'Roles'),
            h(
              'div',
              { class: 'proles edit' },
              roles.length
                ? roles.map((r) =>
                    h(
                      'span',
                      { class: 'rchip' },
                      roleDot(r),
                      r.name,
                      you.roles && below(r)
                        ? h(
                            'button',
                            {
                              type: 'button',
                              class: 'rx',
                              'aria-label': `Take away ${r.name}`,
                              title: `Take away ${r.name}`,
                              onclick: (e) =>
                                act('member_role', { user: m.id, role: r.id, add: false }, e.currentTarget),
                            },
                            '×',
                          )
                        : null,
                    ),
                  )
                : h('span', { class: 'muted small' }, 'No roles yet.'),
            ),
            you.roles
              ? h(
                  'div',
                  { class: 'prow-form' },
                  addRole,
                  h(
                    'button',
                    {
                      type: 'button',
                      class: 'btn',
                      onclick: (e) =>
                        addRole.value
                          ? act('member_role', { user: m.id, role: addRole.value, add: true }, e.currentTarget)
                          : toast('Pick a role first.', true),
                    },
                    'Add',
                  ),
                )
              : cant('change roles'),
          ),
          h(
            'div',
            { class: 'pcol' },
            h('h3', {}, 'Time out, kick or ban'),
            you.timeout || you.kick || you.ban ? why : null,
            you.timeout
              ? h(
                  'div',
                  { class: 'prow-form' },
                  out
                    ? h(
                        'button',
                        {
                          type: 'button',
                          class: 'btn',
                          onclick: (e) =>
                            act('member_timeout', { user: m.id, minutes: 0, reason: why.value }, e.currentTarget),
                        },
                        'End the time out',
                      )
                    : [
                        length,
                        h(
                          'button',
                          {
                            type: 'button',
                            class: 'btn',
                            onclick: (e) =>
                              act(
                                'member_timeout',
                                { user: m.id, minutes: Number(length.value), reason: why.value },
                                e.currentTarget,
                              ),
                          },
                          'Time out',
                        ),
                      ],
                )
              : cant('time out members'),
            you.kick ? h('div', { class: 'prow-form' }, kickBtn) : null,
            you.ban ? h('div', { class: 'prow-form' }, wipe, banBtn) : null,
            !you.kick && !you.ban ? cant('kick or ban') : null,
            h('p', { class: 'muted small' }, 'Every change is saved in the mod log under your name.'),
          ),
        ];
      }
      box.append(
        h(
          'div',
          { class: 'card ptools' },
          h('label', { class: 'msearch' }, h('span', { 'aria-hidden': 'true' }, '🔍'), find),
          seg,
        ),
        listBox,
      );
      load();
      return [box];
    });
  }
  function pageLeavers() {
    S.lvDays = S.lvDays || 30;
    S.lvFind = S.lvFind || '';
    S.lvHow = S.lvHow || 'all';
    S.lvFlag = !!S.lvFlag;
    return withServer('Members', 'Who left, how, and anything that stood out', async (guild) => {
      const box = h('div', { class: 'stack big' });
      let r = await call('leavers', { guild, days: S.lvDays, q: S.lvFind });
      await learn(
        guild,
        r.leavers.map((l) => l.by),
      );
      const fetchAgain = async () => {
        r = await call('leavers', { guild, days: S.lvDays, q: S.lvFind });
        await learn(
          guild,
          r.leavers.map((l) => l.by),
        );
        paint();
      };
      const span = (ms) => {
        const d = Math.floor(ms / 864e5);
        return d < 1 ? 'under a day' : d === 1 ? '1 day' : d < 60 ? `${d} days` : `${Math.round(d / 30)} months`;
      };
      const roles = (ids) => ids.map((i) => r.roles[i]).filter(Boolean);
      function paint() {
        if (!r.keeps) {
          box.replaceChildren(
            h(
              'div',
              { class: 'card note' },
              'Leave records are switched off in this server. Turn them on in Modules > Moderation > Settings > Who leaves.',
            ),
          );
          return;
        }
        const all = r.leavers;
        const shown = all.filter((l) => (S.lvHow === 'all' || l.how === S.lvHow) && (!S.lvFlag || l.flags.length));
        const tile = (n, l) => h('div', { class: 'stat' }, h('b', {}, n.toLocaleString()), h('span', {}, l));
        const days = h(
          'div',
          { class: 'segs', role: 'group', 'aria-label': 'How far back' },
          [7, 30, r.days]
            .filter((d, i, a) => a.indexOf(d) === i && d <= r.days)
            .map((d) =>
              h(
                'button',
                {
                  class: 'seg',
                  type: 'button',
                  'aria-pressed': String(S.lvDays === d),
                  onclick: () => {
                    S.lvDays = d;
                    fetchAgain();
                  },
                },
                `${d} days`,
              ),
            ),
        );
        const how = h(
          'div',
          { class: 'segs', role: 'group', 'aria-label': 'How they went' },
          [
            ['all', 'Everyone'],
            ['left', 'Left'],
            ['kicked', 'Kicked'],
            ['banned', 'Banned'],
          ].map(([k, l]) =>
            h(
              'button',
              {
                class: 'seg',
                type: 'button',
                'aria-pressed': String(S.lvHow === k),
                onclick: () => {
                  S.lvHow = k;
                  paint();
                },
              },
              l,
            ),
          ),
        );
        box.replaceChildren(
          h(
            'div',
            { class: 'stats' },
            tile(all.length, `In the last ${S.lvDays} days`),
            tile(all.filter((l) => l.flags.length).length, 'Something stood out'),
            tile(all.filter((l) => l.how !== 'left').length, 'Kicked or banned'),
            tile(all.filter((l) => l.returned_at).length, 'Came back'),
          ),
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'tools' },
              h('input', {
                type: 'search',
                placeholder: 'Search by name',
                'aria-label': 'Search',
                value: S.lvFind,
                oninput: (e) => {
                  S.lvFind = e.target.value;
                  clearTimeout(S.lvT);
                  S.lvT = setTimeout(fetchAgain, 250);
                },
              }),
              days,
            ),
            h(
              'div',
              { class: 'tools' },
              how,
              h(
                'label',
                { class: 'chk' },
                h('input', {
                  type: 'checkbox',
                  checked: S.lvFlag,
                  onchange: (e) => {
                    S.lvFlag = e.target.checked;
                    paint();
                  },
                }),
                ' Only ones that stood out',
              ),
            ),
            shown.length
              ? h(
                  'div',
                  { class: 'list' },
                  shown.map((l) =>
                    h(
                      'div',
                      { class: 'case leaver' },
                      l.avatar
                        ? h('img', {
                            src: l.avatar,
                            alt: '',
                            width: 36,
                            height: 36,
                            class: 'lvface',
                            referrerpolicy: 'no-referrer',
                          })
                        : h('span', { class: 'pickdot big' }, (l.name || '?').slice(0, 1).toUpperCase()),
                      h(
                        'div',
                        { class: 'text' },
                        h(
                          'b',
                          {},
                          l.name,
                          ' ',
                          h('span', { class: `badge ${l.how}` }, HOW[l.how] || l.how),
                          l.returned_at ? h('span', { class: 'badge back' }, 'Came back') : null,
                        ),
                        h(
                          'p',
                          { class: 'muted small' },
                          [
                            `left ${when(l.left_at)}`,
                            l.joined_at ? `was here ${span(l.left_at - l.joined_at)}` : null,
                            roles(l.roles).length ? `roles: ${roles(l.roles).slice(0, 4).join(', ')}` : null,
                            l.strikes ? `${l.strikes} warning${l.strikes === 1 ? '' : 's'}` : null,
                          ]
                            .filter(Boolean)
                            .join(' · '),
                        ),
                        l.reason || l.by
                          ? h(
                              'p',
                              { class: 'small' },
                              [l.reason ? `Reason: ${l.reason}` : null, l.by ? `by ${who(l.by)}` : null]
                                .filter(Boolean)
                                .join(' · '),
                            )
                          : null,
                        l.flags.length
                          ? h(
                              'div',
                              { class: 'flags' },
                              l.flags.map((f) => h('span', { class: 'flag' }, f)),
                            )
                          : null,
                      ),
                      h(
                        'button',
                        {
                          class: 'btn quiet',
                          type: 'button',
                          title: 'Erase everything kept about them',
                          onclick: (e) => {
                            if (e.currentTarget.dataset.sure !== '1') {
                              const b = e.currentTarget;
                              b.dataset.sure = '1';
                              b.textContent = 'Erase?';
                              setTimeout(() => {
                                b.dataset.sure = '';
                                b.textContent = 'Forget';
                              }, 4000);
                              return;
                            }
                            busy(e.currentTarget, async () => {
                              await call('leaver_forget', { guild, user: l.user });
                              await fetchAgain();
                            });
                          },
                        },
                        'Forget',
                      ),
                    ),
                  ),
                )
              : h('p', { class: 'muted' }, all.length ? 'Nobody matches.' : 'Nobody has left in this time.'),
            h(
              'p',
              { class: 'muted small' },
              `Records are kept for ${r.days} days, then forgotten. They hold a name, when someone joined and left, their roles and whether anything stood out. Nothing they wrote. Change this in Modules > Moderation > Settings.`,
            ),
          ),
        );
      }
      paint();
      return [box];
    });
  }

  // Images: every picture uploaded for the bot, kept in the server's gallery so it is saved and can be used again
  function pageImages() {
    return withServer('Images', 'Pictures saved for the bot, ready to use again', async (guild) => {
      const box = h('div', { class: 'stack big' });
      const draw = async () => {
        const v = await call('gallery_view', { guild });
        const slotName = Object.fromEntries(v.slots);
        const input = h('input', {
          type: 'file',
          multiple: true,
          accept: 'image/png,image/jpeg,image/gif,image/webp',
          class: 'hidden-file',
          'aria-label': 'Add pictures',
          onchange: async () => {
            const files = [...input.files];
            input.value = '';
            let ok = 0;
            const bad = [];
            for (const f of files) {
              try {
                const pic = await readPicture(f);
                await call('gallery_add', { guild, name: pic.name, data: pic.data });
                ok++;
              } catch (e) {
                bad.push(`${f.name}: ${e.message || e}`);
              }
            }
            if (ok) toast(ok === 1 ? 'Picture saved to the gallery.' : `${ok} pictures saved to the gallery.`);
            if (bad.length) toast(bad.join(' · '), true);
            await draw();
          },
        });
        const add = h(
          'div',
          { class: 'row' },
          h(
            'div',
            {},
            h('b', {}, `${v.pictures.length} of ${v.max} pictures`),
            h('p', { class: 'muted small' }, 'PNG, JPG, GIF or WebP, each under 8 MB. Pick as many as you like.'),
          ),
          h(
            'div',
            { class: 'btns' },
            input,
            h('button', { class: 'btn', type: 'button', onclick: () => input.click() }, 'Add pictures'),
          ),
        );
        const using = v.slots.map(([id, label]) => [label, v.pictures.find((p) => p.uses.includes(id))]);
        const where = h(
          'div',
          { class: 'card' },
          h('h3', {}, 'Where pictures are used'),
          h(
            'div',
            { class: 'list' },
            using.map(([label, p]) =>
              h('div', {}, h('span', {}, label), h('span', { class: 'muted' }, p ? p.name : 'Nothing yet')),
            ),
          ),
          h(
            'p',
            { class: 'muted small' },
            'Pick a picture below and choose where to use it. Welcome and goodbye pictures can also be designed on the Welcome module page. Characters have their own pictures on the Critters page.',
          ),
        );
        const tile = (p) => {
          const menu = h(
            'select',
            {
              'aria-label': `Use ${p.name} for`,
              onchange: async (e) => {
                const slot = e.target.value;
                e.target.value = '';
                if (!slot) return;
                try {
                  await call('gallery_use', { guild, id: p.id, slot });
                  toast(`${p.name} is now the ${slotName[slot].toLowerCase()}.`);
                  await draw();
                } catch (er) {
                  toast(er.message || String(er), true);
                }
              },
            },
            h('option', { value: '' }, 'Use for…'),
            v.slots.map(([id, label]) => h('option', { value: id }, label)),
          );
          return h(
            'div',
            { class: 'gtile' },
            p.preview
              ? h('img', { src: p.preview, alt: p.name, loading: 'lazy' })
              : h('div', { class: 'gnone muted' }, 'No preview'),
            h('b', { class: 'gname', title: p.name }, p.name),
            h(
              'span',
              { class: 'muted small' },
              `${p.size >= 1048576 ? (p.size / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(p.size / 1024)) + ' KB'} · ${when(p.at)}`,
            ),
            p.uses.length
              ? h(
                  'div',
                  { class: 'tags' },
                  p.uses.map((u) => h('span', { class: 'tag' }, slotName[u])),
                )
              : null,
            h(
              'div',
              { class: 'btns' },
              menu,
              h(
                'button',
                {
                  class: 'btn quiet small',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.target, async () => {
                      const name = prompt('New name for this picture', p.name);
                      if (name === null || !name.trim()) return;
                      await call('gallery_rename', { guild, id: p.id, name });
                      await draw();
                    }),
                },
                'Rename',
              ),
              h(
                'button',
                {
                  class: 'btn quiet small',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.target, async () => {
                      if (
                        !confirm(`Delete ${p.name} from the gallery? Anywhere it is already in use keeps its own copy.`)
                      )
                        return;
                      await call('gallery_remove', { guild, id: p.id });
                      toast('Picture deleted.');
                      await draw();
                    }),
                },
                'Delete',
              ),
            ),
          );
        };
        box.replaceChildren(
          h('div', { class: 'card' }, add),
          v.pictures.length
            ? h('div', { class: 'ggrid' }, [...v.pictures].reverse().map(tile))
            : h(
                'div',
                { class: 'card empty' },
                h('h2', {}, 'No pictures yet'),
                h(
                  'p',
                  { class: 'muted' },
                  'Add pictures here, or with /images add in Discord. Everything you upload for the bot is kept here.',
                ),
              ),
          where,
        );
      };
      await draw();
      return [box];
    });
  }
  // Server setup: build a layout's roles and channels and connect them to the bot, or check a server that is already set up
  function pagePanels() {
    return withServer('Panels', 'Every panel this server can publish from the dashboard', async (guild) => {
      const servers = await call('servers');
      const server = servers.find((x) => x.id === guild) || { id: guild, modules: [] };
      const known = Object.keys(PANELS)
        .map((id) => (server.modules || []).find((m) => m.id === id))
        .filter(Boolean);
      if (!known.length)
        return [
          h(
            'div',
            { class: 'card empty' },
            h('h2', {}, 'No panels in this build'),
            h('p', { class: 'muted' }, 'This version of Good Boy has no modules with a panel.'),
          ),
        ];
      if (!known.some((m) => m.id === S.panelPick)) S.panelPick = (known.find((m) => m.on) || known[0]).id;
      const slot = h('div', { class: 'stack' });
      const pick = h('div', { class: 'panel-picks' });
      const show = async () => {
        const m = known.find((x) => x.id === S.panelPick);
        pick.replaceChildren(
          ...known.map((x) =>
            h(
              'button',
              {
                class: 'panel-pick',
                type: 'button',
                'aria-pressed': String(x.id === S.panelPick),
                onclick: () => {
                  S.panelPick = x.id;
                  show();
                },
              },
              h(
                'span',
                { class: 'ticon', 'data-cat': String(MOD_CAT[x.id] ?? 9), 'aria-hidden': 'true' },
                modIcon(x.id),
              ),
              h(
                'span',
                { class: 'grow' },
                h('strong', {}, PANELS[x.id].title),
                h('small', { class: 'muted' }, PANELS[x.id].short),
              ),
              h('span', { class: 'mstatus' + (x.on ? ' is-on' : '') }, h('i'), x.on ? 'Ready' : 'Off'),
            ),
          ),
        );
        if (!m.on) {
          slot.replaceChildren(
            h(
              'div',
              { class: 'card' },
              h(
                'div',
                { class: 'row' },
                h(
                  'div',
                  { class: 'grow' },
                  h('h2', {}, PANELS[m.id].title),
                  h('p', { class: 'muted' }, PANELS[m.id].about),
                  h('p', { class: 'muted small' }, `Turn on ${m.name} to post it.`),
                ),
                moduleSwitch(server, m, () => show()),
              ),
            ),
          );
          return;
        }
        if (m.id === 'roles') {
          slot.replaceChildren(roleMenuEditor(guild));
          return;
        }
        slot.replaceChildren(h('p', { class: 'muted' }, 'Loading…'));
        const settings = await call('settings', { guild, module: m.id });
        slot.replaceChildren(
          panelCard({ id: guild }, m, settings, '-' + m.id),
          m.id === 'support' ? ticketKinds(guild) : null,
        );
        addHelps();
      };
      await show();
      return [
        h(
          'p',
          { class: 'muted' },
          'Pick a panel, choose its channel, check the preview and post it. Panels are messages with buttons or menus that members use in Discord. Role menus can be made, changed and moved here too.',
        ),
        pick,
        slot,
      ];
    });
  }
  /** The language Good Boy speaks in this server: one choice for the whole server, so it sits on Server setup. */
  async function languageCard(guild) {
    let r;
    try {
      r = await call('settings', { guild, module: 'core' });
    } catch {
      return null;
    }
    const d = (r?.settings || []).find((x) => x.key === 'language');
    if (!d) return null;
    const row = settingRow(guild, 'core', d, r);
    return row ? h('div', { class: 'card' }, row) : null;
  }
  function pageSetup() {
    return withServer(
      'Server setup',
      'Build the roles and channels a server needs, or tidy the one you have',
      async (guild) => {
        const box = h('div', { class: 'stack big' });
        const ago = (ms) => {
          const m = Math.round((Date.now() - ms) / 60000);
          return m < 1
            ? 'just now'
            : m < 60
              ? `${m} min ago`
              : m < 1440
                ? `${Math.round(m / 60)} h ago`
                : `${Math.round(m / 1440)} days ago`;
        };
        // the work happens in Discord and takes a little while: ask, then look every second or two for the answer
        const run = async (btn, step, what, doneWhen, say) => {
          const before = await call('setup_view', { guild });
          await call('setup_run', { guild, step, what });
          toast(say);
          for (let k = 0; k < 40; k++) {
            await new Promise((r) => setTimeout(r, 1500));
            const v = await call('setup_view', { guild });
            if (doneWhen(v, before)) {
              await draw(v);
              return v;
            }
          }
          toast('Still working. Look again in a moment.', true);
          await draw();
        };
        const sel = { id: null };
        const draw = async (given) => {
          const v = given || (await call('setup_view', { guild }));
          const scan = v.scan;
          const last = v.last;
          const check = h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h(
                'div',
                {},
                h('h2', {}, 'Check my server'),
                h(
                  'p',
                  { class: 'muted small' },
                  scan
                    ? `Last checked ${ago(scan.at)}: ${scan.channels} channels, ${scan.roles} roles.`
                    : 'Looks for clutter, risky permissions and channels the bot is not using. Nothing changes until you press a Fix button.',
                ),
              ),
              h(
                'div',
                { class: 'btns' },
                h(
                  'button',
                  {
                    class: 'btn',
                    type: 'button',
                    onclick: (e) =>
                      busy(e.target, () =>
                        run(
                          e.target,
                          'scan',
                          '',
                          (n, b) => n.scan && (!b.scan || n.scan.at > b.scan.at),
                          'Checking your server…',
                        ),
                      ),
                  },
                  scan ? 'Check again' : 'Check now',
                ),
              ),
            ),
            scan
              ? scan.findings.length
                ? h(
                    'div',
                    { class: 'stack' },
                    scan.findings.map((f) =>
                      h(
                        'div',
                        { class: 'finding ' + f.level },
                        h(
                          'div',
                          {},
                          h('b', {}, (f.level === 'warn' ? '⚠️ ' : '💡 ') + f.title),
                          h('p', { class: 'muted small' }, f.detail),
                        ),
                        f.fix
                          ? h(
                              'button',
                              {
                                class: 'btn quiet small',
                                type: 'button',
                                onclick: (e) =>
                                  busy(e.target, async () => {
                                    const label = (v.fixes.find((x) => x[0] === f.fix) || [])[1] || 'Fix';
                                    if (!confirm(`${label}?\n\n${f.title}\n${f.detail}`)) return;
                                    await run(
                                      e.target,
                                      'fix',
                                      f.fix,
                                      (n, b) => n.last && (!b.last || n.last.at > b.last.at),
                                      'Working on it…',
                                    );
                                  }),
                              },
                              (v.fixes.find((x) => x[0] === f.fix) || [])[1] || 'Fix',
                            )
                          : null,
                      ),
                    ),
                  )
                : h('p', { class: 'ok' }, '✅ Nothing to tidy. Your channels, roles and bot connections look good.')
              : null,
          );
          // the builder: a kind of server (searchable, in groups), then its size
          const kinds = [];
          for (const l of v.layouts)
            if (!kinds.some((x) => x.kind === (l.kind || l.id)))
              kinds.push({
                kind: l.kind || l.id,
                name: l.kind_name || l.name,
                group: l.group || 'Classic',
                about: l.about,
                sizes: v.layouts.filter((x) => (x.kind || x.id) === (l.kind || l.id)),
              });
          const groups = ['All', ...new Set(kinds.map((x) => x.group))];
          sel.group ??= 'All';
          sel.find ??= '';
          sel.size ??= 'standard';
          const q = sel.find.trim().toLowerCase();
          const shownKinds = kinds.filter(
            (x) =>
              (sel.group === 'All' || x.group === sel.group) &&
              (!q || `${x.name} ${x.about} ${x.group}`.toLowerCase().includes(q)),
          );
          const kindNow = kinds.find((x) => x.kind === sel.kind);
          if (kindNow) {
            const fit =
              kindNow.sizes.find((x) => x.size === sel.size) ||
              kindNow.sizes.find((x) => x.size === 'standard') ||
              kindNow.sizes[0];
            sel.id = fit.id;
          } else sel.id = null;
          const findBox = h('input', {
            type: 'search',
            placeholder: `Search ${kinds.length} kinds of server, like "minecraft" or "study"`,
            'aria-label': 'Search layouts',
            value: sel.find,
            oninput: (e) => {
              sel.find = e.target.value;
              clearTimeout(sel.t);
              sel.t = setTimeout(() => {
                draw(v).then(() => {
                  const b = box.querySelector('.layout-find');
                  if (b) {
                    b.focus();
                    b.setSelectionRange(b.value.length, b.value.length);
                  }
                });
              }, 180);
            },
          });
          findBox.classList.add('layout-find');
          const groupChips = h(
            'div',
            { class: 'chips filter-chips', role: 'group', 'aria-label': 'Kind of server' },
            groups.map((g) =>
              h(
                'button',
                {
                  class: 'chip',
                  type: 'button',
                  'aria-pressed': String(sel.group === g),
                  onclick: () => {
                    sel.group = g;
                    draw(v);
                  },
                },
                g,
              ),
            ),
          );
          const pick = (x) =>
            h(
              'button',
              {
                type: 'button',
                class: 'layout' + (sel.kind === x.kind ? ' on' : ''),
                'aria-pressed': String(sel.kind === x.kind),
                onclick: () => {
                  sel.kind = x.kind;
                  draw(v).then(() =>
                    box
                      .querySelector('.layout-size, .tree')
                      ?.scrollIntoView({ behavior: motionNow() === 'less' ? 'auto' : 'smooth', block: 'nearest' }),
                  );
                },
              },
              h('b', {}, x.name),
              h('span', { class: 'muted small' }, x.about),
              h(
                'span',
                { class: 'muted small' },
                x.sizes.length > 1 ? `${x.group} · ${x.sizes.length} sizes` : x.group,
              ),
            );
          const sizePick =
            kindNow && kindNow.sizes.length > 1
              ? h(
                  'div',
                  { class: 'layout-size field' },
                  h(
                    'label',
                    {},
                    'Size',
                    helpTip(
                      'Starter is a few channels to get going. Standard adds info, tickets and a staff area. Big adds events, giveaways, media, more voice rooms and a role for regulars. You can build a bigger size later and only the new parts are added.',
                      'Size',
                    ),
                  ),
                  h(
                    'div',
                    { class: 'segs', role: 'group', 'aria-label': 'Size' },
                    kindNow.sizes.map((x) => {
                      const sz = (v.sizes || []).find((z) => z.id === x.size);
                      return h(
                        'button',
                        {
                          class: 'seg',
                          type: 'button',
                          'aria-pressed': String(sel.id === x.id),
                          title: sz ? sz.about : '',
                          onclick: () => {
                            sel.size = x.size;
                            draw(v);
                          },
                        },
                        `${sz ? sz.name : x.size} · ${x.channels} channels`,
                      );
                    }),
                  ),
                  h(
                    'p',
                    { class: 'muted small' },
                    ((v.sizes || []).find((z) => z.id === (v.layouts.find((l) => l.id === sel.id) || {}).size) || {})
                      .about || '',
                  ),
                )
              : null;
          const chosen = v.layouts.find((l) => l.id === sel.id);
          const tree = chosen
            ? h(
                'div',
                { class: 'tree' },
                chosen.tree.map((c) =>
                  h(
                    'div',
                    {},
                    h('b', {}, (c.private ? '🔒 ' : '') + c.name),
                    h(
                      'ul',
                      {},
                      c.channels.map((ch) =>
                        h(
                          'li',
                          {},
                          (ch.voice ? '🔊 ' : '# ') + ch.name,
                          ch.private ? ' 🔒' : ch.read_only ? ' (read only)' : '',
                        ),
                      ),
                    ),
                  ),
                ),
                h(
                  'p',
                  { class: 'muted small' },
                  `Roles: ${chosen.roles.join(', ')}. Turns on: ${chosen.modules.join(', ')}. Connects the welcome, log, ticket and suggestion channels, posts the rules and the ticket buttons.`,
                ),
              )
            : null;
          const build = h(
            'div',
            { class: 'card' },
            h('h2', {}, 'Build a layout'),
            h(
              'p',
              { class: 'muted small' },
              `${v.layouts.length} layouts. Pick the kind of server, then a size, look at what it adds, and build. It only adds what is missing and never changes or deletes anything you already have. The bot needs Manage Roles and Manage Channels.`,
            ),
            h('div', { class: 'tools' }, findBox),
            groupChips,
            shownKinds.length
              ? h('div', { class: 'layouts' }, shownKinds.map(pick))
              : h(
                  'p',
                  { class: 'muted' },
                  'No kind of server matches. Try another word, or pick Community from Classic, which fits most servers.',
                ),
            sizePick,
            tree,
            chosen
              ? h(
                  'div',
                  { class: 'btns' },
                  h(
                    'button',
                    {
                      class: 'btn',
                      type: 'button',
                      onclick: (e) =>
                        busy(e.target, async () => {
                          if (
                            !confirm(
                              `Build the ${chosen.name} layout? It adds the roles and channels this server is missing, and connects them to the bot.`,
                            )
                          )
                            return;
                          await run(
                            e.target,
                            'build',
                            chosen.id,
                            (n, b) => n.last && (!b.last || n.last.at > b.last.at),
                            'Building… this takes up to a minute.',
                          );
                        }),
                    },
                    `Build the ${chosen.name} layout`,
                  ),
                )
              : h('p', { class: 'muted small' }, 'Pick a layout to see what it would add.'),
          );
          const result = last
            ? h(
                'div',
                { class: 'card' },
                h('h3', {}, 'Last result'),
                h('p', {}, last.text),
                h(
                  'p',
                  { class: 'muted small' },
                  `${last.what === 'build' ? 'Build' : last.what === 'error' ? 'Problem' : 'Fix'} · ${ago(last.at)}`,
                ),
              )
            : null;
          box.replaceChildren(check, build, result);
        };
        await draw();
        return [await languageCard(guild), box].filter(Boolean);
      },
    );
  }
  // List pages (giveaways, custom commands, backups, top inviters, counting): what Good Boy version 3's dashboard showed
  const LISTS = [
    ['giveaways', 'Giveaways'],
    ['commands', 'Custom commands'],
    ['inviters', 'Top inviters'],
    ['counting', 'Counting'],
    ['backups', 'Backups'],
  ];
  function pageLists() {
    S.listTab = S.listTab || 'giveaways';
    return withServer(
      'Lists',
      'Giveaways, custom commands, top inviters, counting games and backups',
      async (guild) => {
        const box = h('div', { class: 'stack big' });
        const tabs = h(
          'div',
          { class: 'segs', role: 'group', 'aria-label': 'List' },
          LISTS.map(([id, label]) =>
            h(
              'button',
              {
                class: 'seg',
                type: 'button',
                'aria-pressed': String(S.listTab === id),
                onclick: () => {
                  S.listTab = id;
                  draw();
                },
              },
              label,
            ),
          ),
        );
        let v = await call('panel', { guild, panel: S.listTab });
        const reload = async () => {
          v = await call('panel', { guild, panel: S.listTab });
          paint();
        };
        function paint() {
          box.replaceChildren(
            v.rows.length
              ? h(
                  'div',
                  { class: 'card' },
                  h(
                    'div',
                    { class: 'list' },
                    v.rows.map((r) =>
                      h(
                        'div',
                        { class: 'case' },
                        h(
                          'div',
                          { class: 'text' },
                          h('b', {}, r.title),
                          h('p', { class: 'muted small' }, r.lines.join(' · ')),
                        ),
                        (r.actions || []).map((a) =>
                          h(
                            'button',
                            {
                              class: `btn ${a.ask ? 'quiet' : ''}`,
                              type: 'button',
                              onclick: (e) => {
                                const b = e.currentTarget;
                                if (a.ask && b.dataset.sure !== '1') {
                                  b.dataset.sure = '1';
                                  b.textContent = 'Sure?';
                                  setTimeout(() => {
                                    b.dataset.sure = '';
                                    b.textContent = a.label;
                                  }, 5000);
                                  return;
                                }
                                busy(b, async () => {
                                  await call('panel_action', { guild, panel: v.id, row: r.id, action: a.id });
                                  toast('Done.');
                                  await reload();
                                });
                              },
                            },
                            a.label,
                          ),
                        ),
                      ),
                    ),
                  ),
                )
              : h(
                  'div',
                  { class: 'card empty' },
                  h('h2', {}, `No ${v.title.toLowerCase()} yet`),
                  h('p', { class: 'muted' }, v.empty),
                ),
          );
        }
        paint();
        return [tabs, box];
      },
    );
  }

  // Permissions: who may use each command, in plain words
  function pagePermissions() {
    return withServer(
      'Permissions',
      'Who may use what. An administrator always can; with no role chosen, the normal rule applies',
      async (guild) => {
        const box = h('div', { class: 'stack big' });
        let v = await call('permissions', { guild });
        const DEF = { everyone: 'Everyone', moderator: 'Moderators', admin: 'Administrators' };
        const names = Object.fromEntries(v.roles.map((r) => [r.id, r.name]));
        S.permFind = S.permFind || '';
        function paint() {
          const groups = {};
          for (const p of v.permissions)
            if (!S.permFind || `${p.label} ${p.key}`.toLowerCase().includes(S.permFind.toLowerCase()))
              (groups[p.group] ||= []).push(p);
          box.replaceChildren(
            h(
              'div',
              { class: 'tools' },
              h('input', {
                type: 'search',
                placeholder: 'Find a permission',
                'aria-label': 'Find a permission',
                value: S.permFind,
                oninput: (e) => {
                  S.permFind = e.target.value;
                  clearTimeout(S.permT);
                  S.permT = setTimeout(paint, 200);
                },
              }),
            ),
            ...Object.keys(groups)
              .sort()
              .map((g) =>
                h(
                  'div',
                  { class: 'card' },
                  h(
                    'h2',
                    {},
                    g.replace(/-/g, ' ').replace(/^./, (c) => c.toUpperCase()),
                  ),
                  h(
                    'div',
                    { class: 'list' },
                    groups[g].map((p) => {
                      const sel = h(
                        'select',
                        {
                          'aria-label': `Add a role to ${p.label}`,
                          onchange: async (e) => {
                            const id = e.target.value;
                            if (!id) return;
                            try {
                              await call('permission_set', { guild, key: p.key, roles: [...p.roles, id] });
                              v = await call('permissions', { guild });
                              toast('Saved.');
                              paint();
                            } catch (err) {
                              toast(err.message, true);
                            }
                          },
                        },
                        h('option', { value: '' }, p.roles.length ? 'Add another role…' : 'Choose roles…'),
                        v.roles.filter((r) => !p.roles.includes(r.id)).map((r) => h('option', { value: r.id }, r.name)),
                      );
                      return h(
                        'div',
                        { class: 'case perm' },
                        h(
                          'div',
                          { class: 'text' },
                          h('b', {}, p.label),
                          h(
                            'p',
                            { class: 'muted small' },
                            p.roles.length
                              ? 'Only these roles (and administrators):'
                              : `Normal rule: ${DEF[p.default] || p.default}`,
                          ),
                          p.roles.length
                            ? h(
                                'div',
                                { class: 'flags' },
                                p.roles.map((id) =>
                                  h(
                                    'button',
                                    {
                                      class: 'flag',
                                      type: 'button',
                                      title: 'Take this role off',
                                      onclick: async () => {
                                        try {
                                          await call('permission_set', {
                                            guild,
                                            key: p.key,
                                            roles: p.roles.filter((x) => x !== id),
                                          });
                                          v = await call('permissions', { guild });
                                          toast('Saved.');
                                          paint();
                                        } catch (err) {
                                          toast(err.message, true);
                                        }
                                      },
                                    },
                                    `${names[id] || 'a deleted role'} ✕`,
                                  ),
                                ),
                              )
                            : null,
                        ),
                        sel,
                      );
                    }),
                  ),
                ),
              ),
          );
        }
        paint();
        return [box];
      },
    );
  }

  // Commands: every command, run from here (so nothing needs typing in Discord)
  function pageCommands() {
    return withServer(
      'Commands',
      'Run any command from here: the same boxes as in Discord, filled in on this page',
      async (guild) => {
        const [cat, dir] = await Promise.all([call('commands_view'), call('directory', { guild })]);
        const all = cat.commands;
        const slot = h('div', { class: 'stack' });
        S.cmdFind ??= '';
        S.cmdMod ??= 'all';
        const mods = [...new Map(all.map((c) => [c.module, c.module_name])).entries()].sort((x, y) =>
          x[1].localeCompare(y[1]),
        );
        // Built-in commands come straight from the bot, so a new command shows here as soon as the bot has it.
        // Ones the app hasn't shown before get a "New" badge once.
        let seen;
        try {
          seen = JSON.parse(localStorage.getItem('gb-cmds-seen') || 'null');
        } catch {
          seen = null;
        }
        const fresh = new Set(seen ? all.map((c) => c.name).filter((n) => !seen.includes(n)) : []);
        try {
          localStorage.setItem('gb-cmds-seen', JSON.stringify(all.map((c) => c.name)));
        } catch {
          /* not kept */
        }
        let custom = { prefix: '?', commands: [] };
        try {
          custom = await call('custom_commands', { guild });
        } catch {
          /* an older bot without the list */
        }
        S.cmdTab ??= 'built';
        const refocus = () => {
          const i = slot.querySelector('input[type=search]');
          if (i) {
            i.focus();
            i.setSelectionRange(i.value.length, i.value.length);
          }
        };
        function listView() {
          const q = S.cmdFind.trim().toLowerCase();
          const find = h('input', {
            type: 'search',
            placeholder: S.cmdTab === 'custom' ? 'Find a custom command' : 'Find a command',
            'aria-label': 'Find a command',
            value: S.cmdFind,
            oninput: (e) => {
              S.cmdFind = e.target.value;
              clearTimeout(S.cmdT);
              S.cmdT = setTimeout(() => {
                slot.replaceChildren(listView());
                refocus();
              }, 150);
            },
          });
          const tabs = h(
            'div',
            { class: 'seg', role: 'group', 'aria-label': 'Which commands' },
            [
              ['built', `Built-in (${all.length})`],
              ['custom', `Custom (${custom.commands.length})`],
            ].map(([k, l]) =>
              h(
                'button',
                {
                  type: 'button',
                  'aria-pressed': String(S.cmdTab === k),
                  onclick: () => {
                    S.cmdTab = k;
                    slot.replaceChildren(listView());
                  },
                },
                l,
              ),
            ),
          );
          const pick =
            S.cmdTab === 'built'
              ? h(
                  'label',
                  { class: 'mcat' },
                  h(
                    'select',
                    {
                      'aria-label': 'Show commands of',
                      onchange: (e) => {
                        S.cmdMod = e.target.value;
                        slot.replaceChildren(listView());
                      },
                    },
                    h('option', { value: 'all' }, 'Every module'),
                    mods.map(([id, name]) => h('option', { value: id, selected: S.cmdMod === id ? true : null }, name)),
                  ),
                )
              : null;
          return h(
            'div',
            { class: 'stack' },
            h(
              'div',
              { class: 'card cmdhead' },
              h(
                'div',
                { class: 'cmdtools' },
                h('label', { class: 'msearch' }, h('span', { 'aria-hidden': 'true' }, '🔍'), find),
                pick,
                tabs,
              ),
              h(
                'p',
                { class: 'muted small' },
                S.cmdTab === 'built'
                  ? 'This list comes from the bot itself, so new commands appear here on their own after an update.'
                  : `Commands your staff made with /tags add. Members use them by typing ${custom.prefix}name, or by saying the right words.`,
              ),
            ),
            S.cmdTab === 'built' ? builtView(q) : customView(q),
          );
        }
        function builtView(q) {
          const rows = all.filter(
            (c) =>
              (S.cmdMod === 'all' || c.module === S.cmdMod) &&
              (!q ||
                `${c.name} ${c.about} ${c.module_name} ${c.subs.map((s) => s.name + ' ' + s.about).join(' ')}`
                  .toLowerCase()
                  .includes(q)),
          );
          if (!rows.length)
            return h(
              'div',
              { class: 'card empty' },
              h('p', { class: 'muted' }, 'No command matches that. Try another word.'),
            );
          const byMod = new Map();
          for (const c of rows) (byMod.get(c.module) || byMod.set(c.module, []).get(c.module)).push(c);
          return h(
            'div',
            { class: 'cmdgroups' },
            [...byMod.entries()]
              .sort((x, y) => x[1][0].module_name.localeCompare(y[1][0].module_name))
              .map(([mod, list]) =>
                h(
                  'section',
                  { class: 'card cmdgroup' },
                  h(
                    'h2',
                    {},
                    h(
                      'span',
                      { class: 'ticon', 'data-cat': String(MOD_CAT[mod] ?? 9), 'aria-hidden': 'true' },
                      modIcon(mod),
                    ),
                    list[0].module_name,
                    h('small', {}, plural(list.length, 'command', 'commands')),
                  ),
                  h(
                    'ul',
                    { class: 'cmdrows' },
                    list.map((c) =>
                      h(
                        'li',
                        {},
                        h(
                          'button',
                          { type: 'button', class: 'cmdrow', onclick: () => slot.replaceChildren(formView(c)) },
                          h('code', {}, `/${c.name}`),
                          fresh.has(c.name) ? h('span', { class: 'newtag' }, 'New') : null,
                          h('span', { class: 'cmdabout' }, c.about),
                          c.subs.length
                            ? h('small', { class: 'cmdparts' }, plural(c.subs.length, 'part', 'parts'))
                            : null,
                          h('span', { class: 'shgo', 'aria-hidden': 'true' }, '›'),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
          );
        }
        const HOW = {
          exact: 'When a message is exactly',
          starts: 'When a message starts with',
          contains: 'When a message contains',
        };
        function customView(q) {
          const rows = custom.commands.filter(
            (c) => !q || `${c.name} ${c.phrase} ${c.title || ''} ${c.replies.join(' ')}`.toLowerCase().includes(q),
          );
          if (!custom.commands.length)
            return h(
              'div',
              { class: 'card empty cmdempty' },
              h('h2', {}, 'No custom commands yet'),
              h(
                'p',
                { class: 'muted' },
                'Make one in Discord with /tags add. Give it a name and a reply, and it shows here with what it says.',
              ),
            );
          if (!rows.length)
            return h('div', { class: 'card empty' }, h('p', { class: 'muted' }, 'No custom command matches that.'));
          return h(
            'div',
            { class: 'cctiles' },
            rows.map((c) =>
              h(
                'article',
                { class: 'card cctile' },
                h(
                  'div',
                  { class: 'cchow' },
                  c.trigger === 'command'
                    ? [h('small', {}, 'Type'), h('code', {}, `${custom.prefix}${c.name}`)]
                    : [h('small', {}, HOW[c.trigger] || 'When a message says'), h('code', {}, c.phrase)],
                ),
                h(
                  'div',
                  { class: 'ccreply' },
                  h('span', { class: 'ccbot', 'aria-hidden': 'true' }, h('img', { src: 'icon-192.png', alt: '' })),
                  h(
                    'div',
                    {},
                    h('small', { class: 'ccsays' }, 'Good Boy replies'),
                    c.title ? h('b', {}, c.title) : null,
                    h('p', {}, c.replies[0] || '(No text, only a picture or buttons.)'),
                    c.image ? h('img', { class: 'ccpic', src: c.image, alt: '', loading: 'lazy' }) : null,
                  ),
                ),
                h(
                  'div',
                  { class: 'cctags' },
                  c.replies.length > 1 ? h('span', {}, `🎲 One of ${c.replies.length} replies`) : null,
                  c.buttons ? h('span', {}, `🔘 ${plural(c.buttons, 'button', 'buttons')}`) : null,
                  c.cooldown ? h('span', {}, `⏱ ${plural(c.cooldown, 'second', 'seconds')} between uses`) : null,
                  h('span', {}, `Used ${plural(c.uses, 'time', 'times')}`),
                ),
              ),
            ),
          );
        }
        function field(f, values) {
          const id = `cf-${f.id}`;
          const set = (v) => {
            values[f.id] = v;
          };
          let input;
          if (f.kind === 'select')
            input = h(
              'select',
              { id, onchange: (e) => set(e.target.value) },
              h('option', { value: '' }, 'Choose…'),
              f.options.map(([l, v]) => h('option', { value: v }, l)),
            );
          else if (f.kind === 'role')
            input = h(
              'select',
              { id, onchange: (e) => set(e.target.value) },
              h('option', { value: '' }, 'Choose a role…'),
              dir.roles.map((r) => h('option', { value: r.id }, r.name)),
            );
          else if (f.kind === 'channel') {
            const cats = (f.types || []).length === 1 && f.types[0] === 4;
            input = h(
              'select',
              { id, onchange: (e) => set(e.target.value) },
              h('option', { value: '' }, cats ? 'Choose a category…' : 'Choose a channel…'),
              dir.channels
                .filter((c) => (c.kind === 'category') === cats)
                .map((c) => h('option', { value: c.id }, `${cats ? '' : c.kind === 'voice' ? '🔊 ' : '# '}${c.name}`)),
            );
          } else if (f.kind === 'member') {
            const chosen = h('span', { class: 'muted small' }, 'Nobody chosen');
            const results = h('div', { class: 'stack' });
            const look = async (q) => {
              if (q.trim().length < 2) {
                results.replaceChildren();
                return;
              }
              try {
                const found = await call('members_search', { guild, q });
                results.replaceChildren(
                  ...found.slice(0, 6).map((m) =>
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: () => {
                          set(m.id);
                          chosen.textContent = m.name;
                          results.replaceChildren();
                        },
                      },
                      m.name,
                    ),
                  ),
                );
              } catch (e) {
                toast(e.message, true);
              }
            };
            let t;
            input = h(
              'div',
              { class: 'stack' },
              h('input', {
                id,
                type: 'search',
                placeholder: 'Type a name, or paste their ID',
                oninput: (e) => {
                  const v = e.target.value.trim();
                  if (/^\d{15,25}$/.test(v)) {
                    set(v);
                    chosen.textContent = `ID ${v}`;
                    results.replaceChildren();
                  } else {
                    clearTimeout(t);
                    t = setTimeout(() => look(v), 250);
                  }
                },
              }),
              chosen,
              results,
            );
          } else if (f.kind === 'files')
            input = h(
              'p',
              { class: 'muted small' },
              "Pictures and files are added on that module's setup page (Modules).",
            );
          else
            input = f.long
              ? h('textarea', {
                  id,
                  rows: 4,
                  maxlength: f.max || 4000,
                  placeholder: f.placeholder || '',
                  oninput: (e) => set(e.target.value),
                })
              : h('input', {
                  id,
                  type: 'text',
                  maxlength: f.max || 4000,
                  placeholder: f.placeholder || '',
                  oninput: (e) => set(e.target.value),
                });
          return h(
            'div',
            { class: 'field' },
            h('label', { for: id }, f.label + (f.required ? ' *' : '')),
            input,
            f.desc ? h('p', { class: 'hint' }, f.desc) : null,
          );
        }
        function formView(c) {
          const values = {};
          let sub = c.subs.length ? c.subs[0].name : null;
          const out = h('div', { class: 'stack' });
          const body = h('div', { class: 'stack' });
          const part = () => (sub ? c.subs.find((s) => s.name === sub) : c);
          const draw = () => {
            for (const k of Object.keys(values)) delete values[k];
            const p = part();
            body.replaceChildren(
              ...[
                c.subs.length
                  ? h(
                      'div',
                      { class: 'field slim' },
                      h('label', { for: 'cmd-sub' }, 'What to do'),
                      h(
                        'select',
                        {
                          id: 'cmd-sub',
                          onchange: (e) => {
                            sub = e.target.value;
                            out.replaceChildren();
                            draw();
                          },
                        },
                        c.subs.map((s) =>
                          h(
                            'option',
                            { value: s.name, selected: s.name === sub ? true : null },
                            `${s.name} · ${s.about}`,
                          ),
                        ),
                      ),
                    )
                  : null,
                p.own_popup
                  ? h(
                      'p',
                      { class: 'note' },
                      'This one opens its own popup in Discord, so it is used there. Its settings are on the Modules page.',
                    )
                  : null,
                ...p.fields.map((f) => field(f, values)),
                p.own_popup
                  ? null
                  : h(
                      'div',
                      { class: 'btns' },
                      (() => {
                        const run = h(
                          'button',
                          {
                            class: 'btn',
                            type: 'button',
                            onclick: () =>
                              busy(run, async () => {
                                const r = await call('command_run', { guild, name: c.name, sub, values });
                                out.replaceChildren(
                                  h(
                                    'div',
                                    { class: 'card inner' },
                                    ...(r.said.length
                                      ? r.said.map((t) => h('p', {}, String(t).replace(/\*\*/g, '')))
                                      : [h('p', {}, 'Done.')]),
                                    r.note ? h('p', { class: 'note warn' }, r.note) : null,
                                  ),
                                );
                                toast('Done.');
                              }),
                          },
                          `Run /${c.name}${sub ? ' ' + sub : ''}`,
                        );
                        return run;
                      })(),
                    ),
              ].filter(Boolean),
            );
          };
          draw();
          return h(
            'div',
            { class: 'stack' },
            h(
              'button',
              { class: 'btn quiet', type: 'button', onclick: () => slot.replaceChildren(listView()) },
              '‹ All commands',
            ),
            h(
              'div',
              { class: 'card' },
              h('h2', {}, `/${c.name}`),
              h('p', { class: 'muted' }, `${c.about}. In Discord: ${c.discord}.`),
              body,
            ),
            out,
          );
        }
        slot.replaceChildren(listView());
        return [slot];
      },
    );
  }

  // Role menus: the menus posted in the server, made, changed, moved and taken away right here
  function pageRoleMenus() {
    return withServer('Role menus', 'The menus members use to pick their own roles', async (guild) => [
      roleMenuEditor(guild),
    ]);
  }
  /** Every role menu in a server, and a builder to make one or change one (used here and on the Panels page). */
  function roleMenuEditor(guild) {
    const box = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    let v = null,
      lists = { roles: [], channels: [] },
      editing = null;
    const how = (m) =>
      [
        m.mode === 'unique' ? 'Pick one (choosing another swaps it)' : m.max > 0 ? `Up to ${m.max} each` : 'Any number',
        m.type === 'dropdown' ? 'Drop-down' : 'Buttons',
        m.hours > 0 ? `Roles last ${m.hours} hour${m.hours === 1 ? '' : 's'}` : null,
      ]
        .filter(Boolean)
        .join(' · ');
    const blank = () => ({
      message: null,
      title: 'Pick your roles',
      description: '',
      roleIds: [],
      emojis: {},
      type: 'buttons',
      mode: 'toggle',
      max: 0,
      needs: '',
      level: 0,
      hours: 0,
      channel: '',
    });
    const fromMenu = (m) => ({
      message: m.message,
      title: m.title || 'Pick your roles',
      description: m.description || '',
      roleIds: m.roles.filter((r) => r.name).map((r) => r.id),
      emojis: Object.fromEntries(m.roles.filter((r) => r.emoji).map((r) => [r.id, r.emoji])),
      type: m.type === 'dropdown' ? 'dropdown' : 'buttons',
      mode: m.mode === 'unique' ? 'unique' : 'toggle',
      max: m.max || 0,
      needs: m.needs || '',
      level: m.level || 0,
      hours: m.hours || 0,
      channel: m.channel || '',
    });
    const roleName = (id) => lists.roles.find((r) => r.id === id)?.name || 'a deleted role';
    const field = (label, el, hint) =>
      h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('span', { class: 'hint' }, hint) : null);
    const seg = (label, value, choices, onPick) =>
      h(
        'div',
        { class: 'seg', role: 'group', 'aria-label': label },
        choices.map(([id, text]) =>
          h(
            'button',
            {
              type: 'button',
              'aria-pressed': String(id === value),
              onclick: (e) => {
                e.currentTarget.parentElement
                  .querySelectorAll('button')
                  .forEach((b) => b.setAttribute('aria-pressed', String(b === e.currentTarget)));
                onPick(id);
              },
            },
            text,
          ),
        ),
      );
    function builder(f) {
      const preview = h('div', { class: 'dpreview' }, h('p', { class: 'muted small' }, 'Pick a role to see the menu.'));
      let timer = null;
      const refresh = () => {
        clearTimeout(timer);
        timer = setTimeout(async () => {
          if (!f.roleIds.length) {
            preview.replaceChildren(h('p', { class: 'muted small' }, 'Pick a role to see the menu.'));
            return;
          }
          try {
            preview.replaceChildren(
              discordMessage(await call('role_menu_preview', { guild, menu: f }), S.o.live.name || 'Good Boy'),
            );
          } catch (e) {
            preview.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
          }
        }, 200);
      };
      const text = (key, max, area, ph) => {
        const el = area
          ? h('textarea', { rows: 3, maxlength: max, placeholder: ph || '' })
          : h('input', { type: 'text', maxlength: max, placeholder: ph || '' });
        el.value = f[key] ?? '';
        el.addEventListener('input', () => {
          f[key] = el.value;
          refresh();
        });
        return el;
      };
      const num = (key, max) => {
        const el = h('input', { type: 'number', min: 0, max, value: f[key] || 0 });
        el.addEventListener('input', () => {
          f[key] = Math.max(0, Math.min(max, parseInt(el.value, 10) || 0));
          refresh();
        });
        return el;
      };
      const emojis = h('div', { class: 'stack' });
      const paintEmojis = () =>
        emojis.replaceChildren(
          ...f.roleIds.map((id) => {
            const el = h('input', {
              type: 'text',
              maxlength: 60,
              placeholder: 'An emoji (optional)',
              value: f.emojis[id] || '',
              'aria-label': `Emoji for ${roleName(id)}`,
            });
            el.addEventListener('input', () => {
              if (el.value.trim()) f.emojis[id] = el.value.trim();
              else delete f.emojis[id];
              refresh();
            });
            return h('div', { class: 'row' }, h('span', { class: 'grow' }, roleName(id)), el);
          }),
        );
      const pickable = lists.roles.filter((r) => !r.managed && r.id !== guild);
      const roles = pickList({
        id: 'rm-roles',
        values: f.roleIds,
        options: pickable.map((r) => ({ id: r.id, label: r.name })),
        noun: 'role',
        onChange: (l) => {
          f.roleIds = l.slice(0, 25);
          paintEmojis();
          refresh();
        },
      });
      paintEmojis();
      const texts = lists.channels.filter((c) => c.kind === 'text');
      const channel = h(
        'select',
        {
          onchange: (e) => {
            f.channel = e.target.value;
          },
        },
        h('option', { value: '' }, texts.length ? 'Pick a channel…' : 'Start the bot to pick a channel'),
        texts.map((c) => h('option', { value: c.id, selected: c.id === f.channel }, `# ${c.name}`)),
      );
      const needs = h(
        'select',
        {
          onchange: (e) => {
            f.needs = e.target.value;
            refresh();
          },
        },
        h('option', { value: '' }, 'Everyone'),
        pickable.map((r) => h('option', { value: r.id, selected: r.id === f.needs }, r.name)),
      );
      const save = h(
        'button',
        {
          class: 'btn',
          type: 'button',
          onclick: (e) =>
            busy(e.currentTarget, async () => {
              if (!f.channel) throw new Error('Pick the channel to put the menu in.');
              const r = await call('role_menu_save', { guild, message: f.message, menu: f });
              toast(r.said || 'Saved.');
              editing = null;
              // the new message's place in Discord arrives a moment later
              await new Promise((ok) => setTimeout(ok, 1200));
              await load();
            }),
        },
        f.message ? 'Save changes' : 'Post it',
      );
      refresh();
      return h(
        'div',
        { class: 'card' },
        h('h2', {}, f.message ? 'Change this role menu' : 'New role menu'),
        h(
          'div',
          { class: 'row2' },
          h(
            'div',
            { class: 'stack' },
            field('Title', text('title', 200, false, 'Pick your roles')),
            field('Words under the title', text('description', 1500, true, 'Optional')),
            field(
              'Roles people can pick',
              roles,
              'Up to 25. Roles with powerful permissions, or above Good Boy, can’t be used.',
            ),
            f.roleIds.length ? field('Emojis', emojis, 'Shown on each button or menu choice.') : emojis,
            field(
              'Look',
              seg(
                'Look',
                f.type,
                [
                  ['buttons', 'Buttons'],
                  ['dropdown', 'Drop-down'],
                ],
                (x) => {
                  f.type = x;
                  refresh();
                },
              ),
            ),
            field(
              'How many each person can have',
              seg(
                'How many',
                f.mode,
                [
                  ['toggle', 'Several'],
                  ['unique', 'Only one'],
                ],
                (x) => {
                  f.mode = x;
                  refresh();
                },
              ),
            ),
            h(
              'div',
              { class: 'row2' },
              field('Most at once', num('max', 25), '0 means no limit.'),
              field('Roles last (hours)', num('hours', 8760), '0 means they stay.'),
            ),
            h(
              'div',
              { class: 'row2' },
              field('Only for members with', needs),
              field('Opens at level', num('level', 1000), '0 means any level.'),
            ),
            field('Channel', channel, f.message ? 'Pick another channel to move the menu there.' : null),
            h(
              'div',
              { class: 'btns' },
              save,
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    editing = null;
                    paint();
                  },
                },
                'Cancel',
              ),
            ),
          ),
          h(
            'div',
            { class: 'stack', style: 'align-self: start; position: sticky; top: 16px' },
            h('p', { class: 'muted small' }, 'How it looks in Discord'),
            preview,
          ),
        ),
      );
    }
    function paint() {
      const top = h(
        'div',
        { class: 'row' },
        h(
          'p',
          { class: 'muted grow' },
          'Members press a button or pick from a drop-down to give themselves roles. Make a menu here, check the preview, and post it. You can change or move it any time.',
        ),
        editing
          ? null
          : h(
              'button',
              {
                class: 'btn',
                type: 'button',
                onclick: () => {
                  editing = blank();
                  paint();
                },
              },
              'New role menu',
            ),
      );
      const list = v.menus.length
        ? h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'list' },
              v.menus.map((m) =>
                h(
                  'div',
                  { class: 'case' },
                  h(
                    'div',
                    { class: 'text' },
                    h('b', {}, m.title || 'Pick your roles'),
                    h(
                      'p',
                      { class: 'muted small' },
                      `${m.channel_name ? `#${m.channel_name}` : 'A channel'} · ${how(m)}`,
                    ),
                    h(
                      'p',
                      { class: 'small' },
                      m.roles
                        .map((r) => `${r.emoji ? `${r.emoji} ` : ''}${r.name || 'A role that was deleted'}`)
                        .join(', ') || 'No roles left on this menu',
                    ),
                  ),
                  h(
                    'div',
                    { class: 'btns' },
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: () => {
                          editing = fromMenu(m);
                          paint();
                          box.scrollIntoView({ behavior: motionNow() === 'less' ? 'auto' : 'smooth', block: 'start' });
                        },
                      },
                      'Change',
                    ),
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        title: 'Delete the menu message; its buttons stop working',
                        onclick: (e) => {
                          const b = e.currentTarget;
                          if (b.dataset.sure !== '1') {
                            b.dataset.sure = '1';
                            b.textContent = 'Delete it?';
                            setTimeout(() => {
                              b.dataset.sure = '';
                              b.textContent = 'Delete';
                            }, 5000);
                            return;
                          }
                          busy(b, async () => {
                            await call('role_menu_delete', { guild, message: m.message });
                            toast('The menu was deleted.');
                            await load();
                          });
                        },
                      },
                      'Delete',
                    ),
                  ),
                ),
              ),
            ),
          )
        : editing
          ? null
          : h(
              'div',
              { class: 'card empty' },
              h('h2', {}, 'No role menus yet'),
              h(
                'p',
                { class: 'muted' },
                'Press New role menu to make one. It goes up in Discord as soon as you post it.',
              ),
            );
      box.replaceChildren(top, editing ? builder(editing) : null, list);
      addHelps();
    }
    async function load() {
      try {
        const [menus, r] = await Promise.all([
          call('role_menus', { guild }),
          call('settings', { guild, module: 'roles' }),
        ]);
        v = menus;
        lists = { roles: r.roles || [], channels: r.channels || [] };
        paint();
      } catch (e) {
        box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
      }
    }
    load();
    return box;
  }

  // Social alerts: YouTube, Twitch, TikTok and the rest, set up and looked after here instead of with /server feed
  function pageAlerts() {
    return withServer(
      'Social alerts',
      'Posts in your channels when someone uploads, posts or goes live',
      async (guild) => [alertsEditor(guild)],
    );
  }
  function alertsEditor(guild) {
    const box = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    let v = null,
      roles = [],
      channels = [],
      adding = null,
      editing = null;
    // what to type for each kind, shown under the box
    const TARGET_HINT = {
      youtube: 'A channel link, @handle or channel ID.',
      twitch: 'The Twitch name, like shroud.',
      kick: 'The Kick name.',
      tiktok: 'The TikTok name, like @name.',
      instagram: 'The Instagram name.',
      x: 'The X name, like @name. Posts with a GIF or video are linked through vxtwitter.',
      bluesky: 'The Bluesky handle, like name.bsky.social.',
      reddit: 'The subreddit, like r/gaming.',
      mastodon: 'The full handle, like @name@mastodon.social.',
      freegames: 'Leave it as "all", or type epic, steam or gog.',
      github: 'owner/repo, for new releases.',
      rss: 'The feed address (RSS or Atom).',
    };
    const kindName = (id) => v.kinds.find((k) => k.id === id)?.label || id;
    const chanName = (id) => channels.find((c) => c.id === id)?.name;
    const field = (label, el, hint) =>
      h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('span', { class: 'hint' }, hint) : null);
    const texts = () => channels.filter((c) => c.kind === 'text');
    const channelSelect = (value, onPick) =>
      h(
        'select',
        { onchange: (e) => onPick(e.target.value) },
        h('option', { value: '' }, texts().length ? 'Pick a channel…' : 'Start the bot to pick a channel'),
        texts().map((c) => h('option', { value: c.id, selected: c.id === value }, `# ${c.name}`)),
      );
    const templateBox = (value, onType) => {
      const el = h('textarea', {
        rows: 3,
        maxlength: 300,
        placeholder: '**{title}**\n{url}',
      });
      el.value = value || '';
      el.addEventListener('input', () => onType(el.value));
      return el;
    };
    const TEMPLATE_HINT = 'Leave it empty for the title and link. You can use {title}, {url}, {author} and {provider}.';
    // the role to ping goes at the start of the message, as Discord writes it
    const PING = /^<@&(\d+)>\s*/;
    const pingOf = (t) => (t || '').match(PING)?.[1] || '';
    const withPing = (t, role) => (role ? `<@&${role}> ` : '') + (t || '').replace(PING, '');
    const pingSelect = (value, onPick) =>
      h(
        'select',
        { onchange: (e) => onPick(e.target.value) },
        h('option', { value: '' }, 'Nobody'),
        roles
          .filter((r) => !r.managed && r.id !== guild)
          .map((r) => h('option', { value: r.id, selected: r.id === value }, `@${r.name}`)),
      );
    const status = (f) =>
      f.paused
        ? h('span', { class: 'pill' }, 'Paused')
        : f.warned || f.failures >= 3
          ? h('span', { class: 'pill bad' }, `Not answering (${f.failures} tries)`)
          : h('span', { class: 'pill good' }, 'Working');
    function addForm() {
      const f = adding;
      const target = h('input', { type: 'text', maxlength: 200, placeholder: '' });
      target.value = f.target;
      target.addEventListener('input', () => (f.target = target.value));
      const hint = h('span', { class: 'hint' }, TARGET_HINT[f.provider] || '');
      const kind = h(
        'select',
        {
          onchange: (e) => {
            f.provider = e.target.value;
            hint.textContent = TARGET_HINT[f.provider] || '';
          },
        },
        v.kinds.map((k) => h('option', { value: k.id, selected: k.id === f.provider }, k.label)),
      );
      return h(
        'div',
        { class: 'card stack' },
        h('h2', {}, 'New alert'),
        field('What to follow', kind),
        h('div', { class: 'field' }, h('label', {}, 'Who or what'), target, hint),
        field(
          'Post in',
          channelSelect(f.channel, (c) => (f.channel = c)),
        ),
        field(
          'Ping',
          pingSelect(f.ping, (r) => (f.ping = r)),
          'A role to ping with each post.',
        ),
        field(
          'Message',
          templateBox(f.message, (t) => (f.message = t)),
          TEMPLATE_HINT,
        ),
        h(
          'div',
          { class: 'btns' },
          h(
            'button',
            {
              class: 'btn',
              type: 'button',
              onclick: (e) =>
                busy(e.currentTarget, async () => {
                  if (!f.target.trim()) throw new Error('Type who or what to follow.');
                  if (!f.channel) throw new Error('Pick the channel to post in.');
                  const values = { provider: f.provider, target: f.target.trim(), channel: f.channel };
                  const message = withPing(f.message.trim() || (f.ping ? '**{title}**\n{url}' : ''), f.ping).trim();
                  if (message) values.message = message;
                  const r = await call('command_run', { guild, name: 'feed', sub: 'add', values });
                  toast(r.note || (r.said || []).join(' ') || 'Adding it…');
                  adding = null;
                  // the bot looks the account up first, so the new alert shows up a moment later
                  await new Promise((ok) => setTimeout(ok, 2500));
                  await load();
                }),
            },
            'Add alert',
          ),
          h('button', { class: 'btn quiet', type: 'button', onclick: () => ((adding = null), paint()) }, 'Cancel'),
        ),
      );
    }
    function row(f) {
      const open = editing && editing.id === f.id;
      const act = (label, fn, cls) =>
        h(
          'button',
          { class: cls === '' ? 'btn' : 'btn quiet small', type: 'button', onclick: (e) => busy(e.currentTarget, fn) },
          label,
        );
      let sure = false;
      const remove = h(
        'button',
        {
          class: 'btn quiet small',
          type: 'button',
          onclick: (e) =>
            busy(e.currentTarget, async () => {
              if (!sure) {
                sure = true;
                remove.textContent = 'Press again to remove';
                return;
              }
              await call('feed_remove', { guild, id: f.id });
              toast('Removed.');
              await load();
            }),
        },
        'Remove',
      );
      const head = h(
        'div',
        { class: 'row' },
        h(
          'div',
          { class: 'grow' },
          h('b', {}, `${kindName(f.provider)}: ${f.target}`),
          h(
            'div',
            { class: 'muted small' },
            [
              chanName(f.channel) ? `Posts in #${chanName(f.channel)}` : 'Its channel is gone. Pick another one.',
              f.lastPost ? `last post ${ago(f.lastPost)} ago` : null,
            ]
              .filter(Boolean)
              .join(' · '),
          ),
        ),
        status(f),
      );
      const buttons = h(
        'div',
        { class: 'btns' },
        act(open ? 'Close' : 'Edit', async () => {
          editing = open
            ? null
            : {
                id: f.id,
                channel: f.channel,
                ping: pingOf(f.template),
                template: (f.template || '').replace(PING, ''),
              };
          paint();
        }),
        act(f.paused ? 'Turn on' : 'Pause', async () => {
          const r = await call('feed_change', { guild, id: f.id, paused: !f.paused });
          toast(r.said);
          await load();
        }),
        act('Test', async () => {
          const r = await call('feed_test', { guild, id: f.id });
          toast(r.said);
        }),
        remove,
      );
      const edit = open
        ? h(
            'div',
            { class: 'stack' },
            field(
              'Post in',
              channelSelect(editing.channel, (c) => (editing.channel = c)),
            ),
            field(
              'Ping',
              pingSelect(editing.ping, (r) => (editing.ping = r)),
              'A role to ping with each post.',
            ),
            field(
              'Message',
              templateBox(editing.template, (t) => (editing.template = t)),
              TEMPLATE_HINT,
            ),
            h(
              'div',
              { class: 'btns' },
              act(
                'Save',
                async () => {
                  if (!editing.channel) throw new Error('Pick the channel to post in.');
                  const r = await call('feed_change', {
                    guild,
                    id: f.id,
                    channel: editing.channel,
                    template: withPing(
                      editing.template.trim() || (editing.ping ? '**{title}**\n{url}' : ''),
                      editing.ping,
                    ).trim(),
                  });
                  toast(r.said);
                  editing = null;
                  await load();
                },
                '',
              ),
            ),
          )
        : null;
      return h('div', { class: 'card stack' }, head, buttons, edit);
    }
    function paint() {
      if (!v.on) {
        box.replaceChildren(
          h(
            'div',
            { class: 'card empty' },
            h('h2', {}, 'Social alerts are turned off'),
            h('p', { class: 'muted' }, 'Turn on the Integrations module on the Modules page to use them.'),
          ),
        );
        return;
      }
      const full = v.feeds.length >= v.most;
      const top = h(
        'div',
        { class: 'row' },
        h(
          'p',
          { class: 'muted grow' },
          `${v.feeds.length} of ${v.most} alerts used. New posts only: old ones are never reposted.`,
        ),
        h(
          'button',
          {
            class: 'btn',
            type: 'button',
            disabled: full || adding ? true : null,
            onclick: () => {
              adding = { provider: 'youtube', target: '', channel: '', message: '', ping: '' };
              paint();
            },
          },
          'New alert',
        ),
      );
      const list = v.feeds.length
        ? h('div', { class: 'stack' }, v.feeds.map(row))
        : adding
          ? null
          : h(
              'div',
              { class: 'card empty' },
              h('h2', {}, 'No alerts yet'),
              h(
                'p',
                { class: 'muted' },
                'Press New alert to post in a channel when someone uploads, posts or goes live.',
              ),
            );
      box.replaceChildren(top, adding ? addForm() : null, list);
    }
    async function load() {
      try {
        const [feeds, r] = await Promise.all([
          call('feeds', { guild }),
          call('settings', { guild, module: 'integrations' }),
        ]);
        v = feeds;
        channels = r.channels || [];
        roles = r.roles || [];
        paint();
      } catch (e) {
        box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
      }
    }
    load();
    return box;
  }

  // Roles and counters: the setup that used to be only /roles autorole, /roles reactionrole, /server levels reward-add
  // and /server counter. The commands still work; both change the same lists.
  function pageAutoRoles() {
    S.autoTab = S.autoTab || 'join';
    return withServer(
      'Roles and counters',
      'Roles given on join, at a level or for a reaction, and channels that show live numbers',
      async (guild) => [autoRolesEditor(guild)],
    );
  }
  function autoRolesEditor(guild) {
    const box = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    let v = null,
      roles = [],
      channels = [];
    const TABS = [
      ['join', 'Roles on join'],
      ['levels', 'Level rewards'],
      ['reactions', 'Reaction roles'],
      ['counters', 'Counters'],
    ];
    const field = (label, el, hint) =>
      h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('span', { class: 'hint' }, hint) : null);
    const roleName = (id) => roles.find((r) => r.id === id)?.name;
    const chanName = (id) => channels.find((c) => c.id === id)?.name;
    const givable = () => roles.filter((r) => !r.managed && r.id !== guild);
    const roleSelect = (value, onPick, empty = 'Pick a role…') =>
      h(
        'select',
        { onchange: (e) => onPick(e.target.value) },
        h('option', { value: '' }, givable().length ? empty : 'Start the bot to pick a role'),
        givable().map((r) => h('option', { value: r.id, selected: r.id === value }, `@${r.name}`)),
      );
    const save = async (change) => {
      const r = await call('setup_list_change', { guild, change });
      toast(r.said);
      await load();
    };
    const btn = (label, fn, cls = 'btn quiet small') =>
      h('button', { class: cls, type: 'button', onclick: (e) => busy(e.currentTarget, fn) }, label);
    // press once to arm, again to remove
    const removeBtn = (fn) => {
      let sure = false;
      const b = h(
        'button',
        {
          class: 'btn quiet small',
          type: 'button',
          onclick: (e) =>
            busy(e.currentTarget, async () => {
              if (!sure) {
                sure = true;
                b.textContent = 'Press again to remove';
                return;
              }
              await fn();
            }),
        },
        'Remove',
      );
      return b;
    };
    const off = (what, module) =>
      h(
        'div',
        { class: 'card empty' },
        h('h2', {}, `${what} are turned off`),
        h('p', { class: 'muted' }, `Turn on the ${module} module on the Modules page to use them.`),
      );
    const item = (title, sub, ...buttons) =>
      h(
        'div',
        { class: 'card row' },
        h('div', { class: 'grow' }, h('b', {}, title), sub ? h('div', { class: 'muted small' }, sub) : null),
        h('div', { class: 'btns' }, buttons),
      );
    const empty = (title, text) =>
      h('div', { class: 'card empty' }, h('h2', {}, title), h('p', { class: 'muted' }, text));

    function joinTab() {
      if (!v.on.roles) return off('Roles on join', 'Roles');
      const group = (who, label, hint) => {
        const list = [...(v.autoroles[who] || [])];
        let pick = '';
        const chips = h(
          'div',
          { class: 'chips' },
          list.length
            ? list.map((id) =>
                h(
                  'span',
                  { class: 'chip' },
                  `@${roleName(id) || 'deleted role'}`,
                  h(
                    'button',
                    {
                      type: 'button',
                      class: 'chip-x',
                      'aria-label': `Stop giving ${roleName(id) || 'this role'}`,
                      onclick: (e) =>
                        busy(e.currentTarget, () =>
                          save({ what: 'autoroles_save', for: who, roles: list.filter((r) => r !== id) }),
                        ),
                    },
                    '×',
                  ),
                ),
              )
            : h('span', { class: 'muted' }, 'None yet.'),
        );
        return h(
          'div',
          { class: 'card stack' },
          h('h2', {}, label),
          h('p', { class: 'muted' }, hint),
          chips,
          h(
            'div',
            { class: 'row', style: 'justify-content: flex-start' },
            roleSelect('', (r) => (pick = r), 'Add a role…'),
            btn(
              'Add',
              async () => {
                if (!pick) throw new Error('Pick a role to add.');
                if (list.includes(pick)) throw new Error('That role is already on the list.');
                if (list.length >= 10) throw new Error('Up to 10 roles each.');
                await save({ what: 'autoroles_save', for: who, roles: [...list, pick] });
              },
              'btn',
            ),
          ),
        );
      };
      return h(
        'div',
        { class: 'stack' },
        group('members', 'New members', 'Given to every person who joins. Up to 10 roles.'),
        group('bots', 'New bots', 'Given to every bot that is added. Up to 10 roles.'),
      );
    }

    function levelsTab() {
      if (!v.on.rewards) return off('Level rewards', 'Levels');
      const f = { level: '', role: '' };
      const level = h('input', { type: 'number', min: 1, max: 200, step: 1, placeholder: '10' });
      level.addEventListener('input', () => (f.level = level.value));
      const add = h(
        'div',
        { class: 'card stack' },
        h('h2', {}, 'New reward'),
        h(
          'div',
          { class: 'grid2' },
          field('At level', level, '1 to 200'),
          field(
            'Give',
            roleSelect('', (r) => (f.role = r)),
          ),
        ),
        h(
          'div',
          { class: 'btns' },
          btn(
            'Add reward',
            async () => {
              const n = Number(f.level);
              if (!Number.isInteger(n) || n < 1 || n > 200)
                throw new Error('The level must be a whole number from 1 to 200.');
              if (!f.role) throw new Error('Pick a role.');
              await save({ what: 'reward_save', level: n, role: f.role });
            },
            'btn',
          ),
        ),
      );
      const list = v.rewards.length
        ? v.rewards.map((r) =>
            item(
              `Level ${r.level}`,
              `Gives @${roleName(r.role) || 'deleted role'}`,
              removeBtn(() => save({ what: 'reward_remove', level: r.level })),
            ),
          )
        : [
            empty(
              'No level rewards yet',
              'Members get these roles when they reach a level. Setting a level again replaces its role.',
            ),
          ];
      return h('div', { class: 'stack' }, add, ...list);
    }

    function reactionsTab() {
      if (!v.on.roles) return off('Reaction roles', 'Roles');
      const f = { link: '', emoji: '', role: '' };
      const link = h('input', { type: 'text', placeholder: 'https://discord.com/channels/…' });
      link.addEventListener('input', () => (f.link = link.value));
      const emoji = h('input', { type: 'text', maxlength: 80, placeholder: '🎮' });
      emoji.addEventListener('input', () => (f.emoji = emoji.value));
      const add = h(
        'div',
        { class: 'card stack' },
        h('h2', {}, 'New reaction role'),
        field('Message', link, 'Right-click the message in Discord > Copy Message Link, then paste it here.'),
        h(
          'div',
          { class: 'grid2' },
          field('Emoji', emoji, 'Type or paste it. For a server emoji, paste it as <:name:id>.'),
          field(
            'Gives',
            roleSelect('', (r) => (f.role = r)),
          ),
        ),
        h(
          'div',
          { class: 'btns' },
          btn(
            'Add reaction role',
            async () => {
              if (!f.link.trim()) throw new Error('Paste the message link.');
              if (!f.emoji.trim()) throw new Error('Type the emoji.');
              if (!f.role) throw new Error('Pick a role.');
              await save({ what: 'reaction_add', link: f.link.trim(), emoji: f.emoji.trim(), role: f.role });
            },
            'btn',
          ),
        ),
      );
      const list = v.reaction_roles.length
        ? v.reaction_roles.map((r) =>
            item(
              `${r.custom ? 'Server emoji' : r.emoji} gives @${roleName(r.role) || 'deleted role'}`,
              [chanName(r.channel) ? `In #${chanName(r.channel)}` : null, `Message ${r.message}`]
                .filter(Boolean)
                .join(' · '),
              removeBtn(() => save({ what: 'reaction_remove', message: r.message, emoji: r.emoji })),
            ),
          )
        : [
            empty(
              'No reaction roles yet',
              'Members react to a message to get a role and remove the reaction to lose it. For buttons or a menu instead, use Role menus.',
            ),
          ];
      return h('div', { class: 'stack' }, add, ...list);
    }

    function countersTab() {
      if (!v.on.counters) return off('Counters', 'Stats');
      const words = v.counter_words.map((w) => `{${w}}`).join(' ');
      const f = { channel: '', template: 'Members: {members}' };
      const named = channels.filter((c) => c.kind !== 'category');
      const pick = h(
        'select',
        { onchange: (e) => (f.channel = e.target.value) },
        h('option', { value: '' }, named.length ? 'Pick a channel…' : 'Start the bot to pick a channel'),
        named.map((c) => h('option', { value: c.id }, c.kind === 'voice' ? `Voice: ${c.name}` : `# ${c.name}`)),
      );
      const tpl = h('input', { type: 'text', maxlength: 90 });
      tpl.value = f.template;
      tpl.addEventListener('input', () => (f.template = tpl.value));
      const add = h(
        'div',
        { class: 'card stack' },
        h('h2', {}, 'New counter'),
        h(
          'p',
          { class: 'muted' },
          'Good Boy renames the channel to show the number. A voice channel nobody can join works best.',
        ),
        h('div', { class: 'grid2' }, field('Channel', pick), field('Name', tpl, `Use at least one of ${words}.`)),
        h(
          'div',
          { class: 'btns' },
          btn(
            'Add counter',
            async () => {
              if (!f.channel) throw new Error('Pick a channel.');
              await save({ what: 'counter_save', channel: f.channel, template: f.template });
            },
            'btn',
          ),
        ),
      );
      const list = v.counters.length
        ? v.counters.map((c) =>
            item(
              c.template,
              chanName(c.channel) ? `Renames ${chanName(c.channel)} every 10 minutes` : 'Its channel is gone.',
              removeBtn(() => save({ what: 'counter_remove', channel: c.channel })),
            ),
          )
        : [empty('No counters yet', 'A counter is a channel whose name shows a live number, like Members: 1,204.')];
      return h('div', { class: 'stack' }, add, ...list);
    }

    function paint() {
      const tabs = h(
        'div',
        { class: 'segs', role: 'group', 'aria-label': 'List', style: 'align-self: flex-start' },
        TABS.map(([id, label]) =>
          h(
            'button',
            {
              type: 'button',
              class: 'seg',
              'aria-pressed': String(S.autoTab === id),
              onclick: () => ((S.autoTab = id), paint()),
            },
            label,
          ),
        ),
      );
      const body = { join: joinTab, levels: levelsTab, reactions: reactionsTab, counters: countersTab }[S.autoTab]();
      box.replaceChildren(tabs, body);
    }
    async function load() {
      try {
        const [lists, r] = await Promise.all([
          call('setup_lists', { guild }),
          call('settings', { guild, module: 'roles' }),
        ]);
        v = lists;
        roles = r.roles || [];
        channels = r.channels || [];
        paint();
      } catch (e) {
        box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
      }
    }
    load();
    return box;
  }

  // Build: the server's own modules, made with no code as "When / Only if / Then" rules
  function pageBuild() {
    return withServer('Build your own', 'Make modules of your own with no code', async (guild) => [buildEditor(guild)]);
  }
  function buildEditor(guild) {
    const box = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    let v = null,
      lists = { roles: [], channels: [] },
      editing = null;
    const field = (label, el, hint) =>
      h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('span', { class: 'hint' }, hint) : null);
    const part = (list, kind) => list.find((p) => p.kind === kind);
    const fits = (p, event) => !p.worksWith.length || p.worksWith.includes(event);
    const blankRule = () => ({ when: { kind: 'message' }, onlyIf: [], then: [{ kind: 'send', text: '' }] });
    const blank = () => ({ id: null, name: '', emoji: '🧩', on: true, rules: [blankRule()] });
    const copy = (m) => JSON.parse(JSON.stringify(m));
    /** The boxes one part asks for (a channel, a role, a number or words). */
    function boxes(p, obj) {
      return p.fields.map((f) => {
        let el;
        const set = (x) => {
          if (x === '' || x === null) delete obj[f.key];
          else obj[f.key] = x;
        };
        if (f.type === 'channel') {
          const voice = f.label.toLowerCase().includes('voice');
          const pick = lists.channels.filter((c) => (voice ? c.kind === 'voice' : c.kind !== 'voice'));
          el = h(
            'select',
            { onchange: (e) => set(e.target.value) },
            h('option', { value: '' }, f.optional ? f.label : 'Pick a channel…'),
            pick.map((c) =>
              h(
                'option',
                { value: c.id, selected: c.id === obj[f.key] },
                `${c.kind === 'voice' ? '🔊' : '#'} ${c.name}`,
              ),
            ),
          );
        } else if (f.type === 'role') {
          el = h(
            'select',
            { onchange: (e) => set(e.target.value) },
            h('option', { value: '' }, 'Pick a role…'),
            lists.roles
              .filter((r) => !r.managed && r.id !== guild)
              .map((r) => h('option', { value: r.id, selected: r.id === obj[f.key] }, r.name)),
          );
        } else if (f.type === 'number') {
          el = h('input', { type: 'number', min: f.min, max: f.max, value: obj[f.key] ?? '' });
          el.addEventListener('input', () => set(el.value === '' ? '' : parseInt(el.value, 10)));
        } else {
          const long = f.key === 'text' && p.kind !== 'contains' && p.kind !== 'starts_with' && p.kind !== 'is';
          el = long ? h('textarea', { rows: 2, maxlength: 1500 }) : h('input', { type: 'text', maxlength: 200 });
          el.value = obj[f.key] ?? '';
          el.placeholder = f.optional ? f.label : '';
          el.addEventListener('input', () => set(el.value));
        }
        el.setAttribute('aria-label', f.label);
        return field(f.label, el);
      });
    }
    /** A drop-down of the parts that fit the event, then its boxes. */
    function partRow(list, obj, event, onKind, onRemove) {
      const sel = h(
        'select',
        {
          onchange: (e) => {
            for (const k of Object.keys(obj)) delete obj[k];
            obj.kind = e.target.value;
            onKind();
          },
        },
        list
          .filter((p) => event === null || fits(p, event))
          .map((p) => h('option', { value: p.kind, selected: p.kind === obj.kind }, p.label)),
      );
      const p = part(list, obj.kind);
      return h(
        'div',
        { class: 'card soft stack' },
        h(
          'div',
          { class: 'row' },
          h('div', { class: 'grow' }, sel),
          onRemove ? h('button', { class: 'btn quiet', type: 'button', onclick: onRemove }, 'Remove') : null,
        ),
        p ? boxes(p, obj) : null,
      );
    }
    function ruleCard(f, rule, i, repaint) {
      const c = v.catalog;
      const event = rule.when.kind;
      // checks and steps that don't fit a new event are swapped for ones that do
      const fix = () => {
        rule.onlyIf = rule.onlyIf.filter((x) => fits(part(c.onlyIf, x.kind) || { worksWith: [] }, rule.when.kind));
        rule.then = rule.then.map((x) =>
          fits(part(c.then, x.kind) || { worksWith: [] }, rule.when.kind) ? x : { kind: 'send', text: '' },
        );
        repaint();
      };
      const add = (key, list, max, label) =>
        rule[key].length < max
          ? h(
              'button',
              {
                class: 'btn quiet',
                type: 'button',
                onclick: () => {
                  const first = list.find((p) => fits(p, event));
                  rule[key].push({ kind: first.kind });
                  repaint();
                },
              },
              label,
            )
          : null;
      return h(
        'div',
        { class: 'card stack' },
        h(
          'div',
          { class: 'row' },
          h('h3', { class: 'grow' }, `Rule ${i + 1}`),
          f.rules.length > 1
            ? h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    f.rules.splice(i, 1);
                    repaint();
                  },
                },
                'Remove rule',
              )
            : null,
        ),
        h('p', { class: 'eyebrow' }, 'When'),
        partRow(c.when, rule.when, null, fix, null),
        h('p', { class: 'eyebrow' }, 'Only if (all must be true)'),
        rule.onlyIf.length ? null : h('p', { class: 'muted small' }, 'Every time, with no checks.'),
        ...rule.onlyIf.map((x, j) =>
          partRow(c.onlyIf, x, event, repaint, () => {
            rule.onlyIf.splice(j, 1);
            repaint();
          }),
        ),
        add('onlyIf', c.onlyIf, c.limits.checks, 'Add a check'),
        h('p', { class: 'eyebrow' }, 'Then'),
        ...rule.then.map((x, j) =>
          partRow(
            c.then,
            x,
            event,
            repaint,
            rule.then.length > 1
              ? () => {
                  rule.then.splice(j, 1);
                  repaint();
                }
              : null,
          ),
        ),
        add('then', c.then, c.limits.steps, 'Add a step'),
      );
    }
    function builder(f) {
      const wrap = h('div', { class: 'stack big' });
      const repaint = () => wrap.replaceChildren(...inside());
      const name = h('input', { type: 'text', maxlength: 40, placeholder: 'Like "Newcomer helper"', value: f.name });
      name.addEventListener('input', () => (f.name = name.value));
      const emoji = h('input', { type: 'text', maxlength: 16, value: f.emoji, style: 'max-width: 6em' });
      emoji.addEventListener('input', () => (f.emoji = emoji.value));
      const words = v.catalog.words.map((w) => `${w.word} ${w.means}`).join(' · ');
      const inside = () => [
        h(
          'div',
          { class: 'card stack' },
          h('h2', {}, f.id ? 'Change this module' : 'New module'),
          h('div', { class: 'row2' }, field('Name', name), field('Emoji', emoji)),
          h('p', { class: 'muted small' }, `Messages can use: ${words}.`),
          v.money ? null : h('p', { class: 'muted small' }, 'Turn on Economy to give or take coins.'),
        ),
        ...f.rules.map((r, i) => ruleCard(f, r, i, repaint)),
        h(
          'div',
          { class: 'btns' },
          f.rules.length < v.catalog.limits.rules
            ? h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    f.rules.push(blankRule());
                    repaint();
                  },
                },
                'Add a rule',
              )
            : null,
          h(
            'button',
            {
              class: 'btn',
              type: 'button',
              onclick: (e) =>
                busy(e.currentTarget, async () => {
                  await call('automation_save', { guild, id: f.id, module: f });
                  toast(`${f.name || 'The module'} is saved and running.`);
                  editing = null;
                  await load();
                }),
            },
            f.id ? 'Save changes' : 'Save and turn on',
          ),
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: () => {
                editing = null;
                paint();
              },
            },
            'Cancel',
          ),
        ),
      ];
      repaint();
      return wrap;
    }
    function summary(m) {
      const c = v.catalog;
      return m.rules
        .map((r) => {
          const when = part(c.when, r.when.kind)?.label || '';
          const then = r.then.map((s) => (part(c.then, s.kind)?.label || '').toLowerCase()).join(', ');
          return `${when}${r.onlyIf.length ? ` (${r.onlyIf.length} check${r.onlyIf.length === 1 ? '' : 's'})` : ''}: ${then}`;
        })
        .join(' · ');
    }
    function paint() {
      const top = h(
        'div',
        { class: 'row' },
        h(
          'p',
          { class: 'muted grow' },
          'Pick what sets it off, what has to be true, and what Good Boy does. For example: when someone joins, only if their account is new, then give them a role and say hello. Rules can only do what is on these lists, can’t hand out roles with powerful permissions, and never react to bots.',
        ),
        editing || v.modules.length >= v.catalog.limits.modules
          ? null
          : h(
              'button',
              {
                class: 'btn',
                type: 'button',
                onclick: () => {
                  editing = blank();
                  paint();
                },
              },
              'New module',
            ),
      );
      const list = v.modules.length
        ? h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'list' },
              v.modules.map((m) =>
                h(
                  'div',
                  { class: 'case' },
                  h(
                    'div',
                    { class: 'text' },
                    h('b', {}, `${m.emoji || '🧩'} ${m.name}`),
                    h('p', { class: 'muted small' }, `${m.on === false ? 'Off' : 'On'} · ${summary(m)}`),
                  ),
                  h(
                    'div',
                    { class: 'btns' },
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: (e) =>
                          busy(e.currentTarget, async () => {
                            await call('automation_on', { guild, id: m.id, on: m.on === false });
                            await load();
                          }),
                      },
                      m.on === false ? 'Turn on' : 'Turn off',
                    ),
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: () => {
                          editing = copy(m);
                          paint();
                        },
                      },
                      'Change',
                    ),
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: (e) => {
                          const b = e.currentTarget;
                          if (b.dataset.sure !== '1') {
                            b.dataset.sure = '1';
                            b.textContent = 'Delete it?';
                            setTimeout(() => {
                              b.dataset.sure = '';
                              b.textContent = 'Delete';
                            }, 5000);
                            return;
                          }
                          busy(b, async () => {
                            await call('automation_delete', { guild, id: m.id });
                            toast(`${m.name} was deleted.`);
                            await load();
                          });
                        },
                      },
                      'Delete',
                    ),
                  ),
                ),
              ),
            ),
          )
        : editing
          ? null
          : h(
              'div',
              { class: 'card empty' },
              h('h2', {}, 'No modules of your own yet'),
              h('p', { class: 'muted' }, 'Press New module to build one. It starts working as soon as you save it.'),
            );
      box.replaceChildren(top, editing ? builder(editing) : null, list);
      addHelps();
    }
    async function load() {
      try {
        const [a, r] = await Promise.all([
          call('automations', { guild }),
          call('settings', { guild, module: 'roles' }),
        ]);
        v = a;
        lists = { roles: r.roles || [], channels: r.channels || [] };
        paint();
      } catch (e) {
        box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
      }
    }
    load();
    return box;
  }

  // Shop: the roles and items members buy with coins
  function pageShop() {
    return withServer('Shop', 'What members can buy with their coins', async (guild) => {
      const box = h('div', { class: 'stack big' });
      let v = await call('shop', { guild });
      const reload = async () => {
        v = await call('shop', { guild });
        paint();
      };
      const f = (label, el, hint) =>
        h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('p', { class: 'muted small' }, hint) : null);
      function form(item) {
        const name = h('input', {
          type: 'text',
          maxlength: 60,
          value: item ? item.name : '',
          placeholder: 'For example: VIP or Golden Bone',
        });
        const price = h('input', {
          type: 'number',
          min: 1,
          value: item ? item.price : '',
          placeholder: 'For example: 5000',
        });
        const emoji = h('input', {
          type: 'text',
          maxlength: 8,
          value: item && item.emoji ? item.emoji : '',
          placeholder: '🦴',
        });
        const role = h('select', { 'aria-label': 'Role it gives' }, [
          h('option', { value: '' }, 'No role (an item)'),
          ...v.roles.map((r) => h('option', { value: r.id, selected: item && item.role_id === r.id }, r.name)),
        ]);
        const hours = h('input', { type: 'number', min: 0, value: item ? item.hours : 0 });
        const stock = h('input', {
          type: 'number',
          min: 0,
          value: item && item.stock != null ? item.stock : '',
          placeholder: 'No limit',
        });
        const text = h(
          'textarea',
          {
            rows: 2,
            maxlength: 500,
            placeholder: 'Roles: a description. Items: what using it says ({user} is the buyer).',
          },
          item ? (item.role_id ? item.description || '' : item.message || '') : '',
        );
        const used = h('input', { type: 'checkbox', checked: !!(item && item.consumable) });
        const roleBits = [f('Hours the role lasts', hours, '0 keeps it for good')];
        const sync = () => {
          for (const el of roleBits) el.hidden = !role.value;
          used.parentElement.hidden = !!role.value;
        };
        role.addEventListener('change', sync);
        const save = h('button', { class: 'btn', type: 'button' }, item ? 'Save changes' : 'Add to the shop');
        save.addEventListener('click', () =>
          busy(save, async () => {
            toast(
              await call('shop_save', {
                guild,
                name: name.value,
                price: Number(price.value) || 0,
                emoji: emoji.value,
                role: role.value || null,
                hours: Number(hours.value) || 0,
                stock: stock.value === '' ? null : Number(stock.value),
                text: text.value,
                consumable: used.checked,
              }),
            );
            S.shopEdit = null;
            await reload();
          }),
        );
        const card = h(
          'div',
          { class: 'card' },
          h('h3', {}, item ? `Change ${item.name}` : 'Add to the shop'),
          h('div', { class: 'grid2' }, f('Name', name), f('Price', price)),
          h('div', { class: 'grid2' }, f('Emoji', emoji), f('Role it gives', role)),
          h('div', { class: 'grid2' }, ...roleBits, f('How many to sell', stock, 'Empty for no limit')),
          f('Description or what using it says', text),
          h('label', { class: 'chk' }, used, ' Used up when a member uses it'),
          h(
            'div',
            { class: 'btns' },
            save,
            item
              ? h(
                  'button',
                  {
                    class: 'btn quiet',
                    type: 'button',
                    onclick: () => {
                      S.shopEdit = null;
                      paint();
                    },
                  },
                  'Cancel',
                )
              : null,
          ),
        );
        sync();
        return card;
      }
      function paint() {
        const edit = S.shopEdit && v.items.find((i) => i.id === S.shopEdit);
        box.replaceChildren(
          h(
            'div',
            { class: 'card' },
            h(
              'div',
              { class: 'row' },
              h('h3', {}, `In the shop (${v.items.length} of ${v.max})`),
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: () => {
                    S.shopEdit = null;
                    paint();
                    document.querySelector('.main').scrollTo(0, 99999);
                  },
                },
                'Add an item',
              ),
            ),
            v.items.length
              ? h(
                  'div',
                  { class: 'list' },
                  v.items.map((i) =>
                    h(
                      'div',
                      { class: 'case' },
                      h('span', { class: 'shopemoji' }, i.emoji || (i.role_id ? '🎭' : '🎁')),
                      h(
                        'div',
                        { class: 'text' },
                        h('b', {}, i.name),
                        h(
                          'p',
                          { class: 'muted small' },
                          [
                            `${Number(i.price).toLocaleString()} coins`,
                            i.role_id
                              ? `gives ${(v.roles.find((r) => r.id === i.role_id) || {}).name || 'a role'}${i.hours ? ` for ${i.hours} hours` : ''}`
                              : i.consumable
                                ? 'used up when used'
                                : 'an item',
                            i.stock != null ? `${i.stock} left` : 'no limit',
                          ].join(' · '),
                        ),
                      ),
                      h(
                        'button',
                        {
                          class: 'btn quiet',
                          type: 'button',
                          onclick: () => {
                            S.shopEdit = i.id;
                            paint();
                          },
                        },
                        'Change',
                      ),
                      h(
                        'button',
                        {
                          class: 'btn quiet',
                          type: 'button',
                          onclick: (e) => {
                            const b = e.currentTarget;
                            if (b.dataset.sure !== '1') {
                              b.dataset.sure = '1';
                              b.textContent = 'Remove?';
                              setTimeout(() => {
                                b.dataset.sure = '';
                                b.textContent = 'Remove';
                              }, 4000);
                              return;
                            }
                            busy(b, async () => {
                              await call('shop_remove', { guild, id: i.id });
                              await reload();
                            });
                          },
                        },
                        'Remove',
                      ),
                    ),
                  ),
                )
              : h(
                  'p',
                  { class: 'muted' },
                  'The shop has nothing of yours yet. Members always see the built-in items too (streak shield, padlock, lottery ticket and so on).',
                ),
          ),
          form(edit || null),
        );
      }
      paint();
      return [box];
    });
  }

  // Word lists: type a word and press Enter; pasted text is split into separate entries
  /**
   * Turns typed or pasted text into separate entries. Commas, semicolons, new lines, tabs and bullets always separate.
   * `spaces`: a pasted line with no other separator is split at its spaces too, so "one two three" is three words
   * (typing a phrase and pressing Enter keeps it whole). Returns { items, tooLong } (a run of `max` or more letters with
   * no space or comma in it is not a word: it is refused instead of being kept as one big word).
   */
  function splitEntries(text, { spaces = false, max = 40, pasted = false, clean = (x) => x } = {}) {
    const lines = String(text)
      .replace(/[\r\n\t;|•·،，、]+/g, '\n')
      .replace(/,/g, '\n')
      .split('\n')
      .map((x) =>
        x
          .trim()
          .replace(/^(?:[-*•]\s+|\d+[.)]\s+)/, '')
          .replace(/^["'“”‘’()[\]{}]+|["'“”‘’()[\]{}]+$/g, '')
          .trim(),
      )
      .filter(Boolean);
    let parts = lines;
    // text with no separator at all that pasted in as several words: each word is its own entry
    if (spaces && pasted && lines.length === 1 && /\s/.test(lines[0])) parts = lines[0].split(/\s+/);
    const items = [],
      tooLong = [];
    for (const raw of parts) {
      const x = clean(raw);
      if (!x) continue;
      if (x.length > max && !/\s/.test(x)) {
        tooLong.push(x.slice(0, 24) + '…');
        continue;
      }
      if (x.length > 200) {
        tooLong.push(x.slice(0, 24) + '…');
        continue;
      }
      if (!items.some((y) => y.toLowerCase() === x.toLowerCase())) items.push(x);
    }
    return { items, tooLong };
  }
  /** A list as chips with a box: Enter adds what is typed, a pasted list is split up, a chip's × takes it out. */
  // The ? beside a setting: press it (or tab to it and press Enter) to read what the setting does. One open at a time;
  // a click anywhere else, Escape, or moving away closes it.
  let openTip = null;
  function closeTip() {
    if (!openTip) return;
    openTip.btn.setAttribute('aria-expanded', 'false');
    openTip.pop.remove();
    openTip = null;
  }
  document.addEventListener('click', (e) => {
    if (openTip && !e.target.closest('.qhelp, .qpop')) closeTip();
  });
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && openTip) {
      const b = openTip.btn;
      closeTip();
      b.focus();
    }
  });
  document.addEventListener('scroll', () => closeTip(), true);
  function helpTip(text, about) {
    if (!text) return null;
    const btn = h(
      'button',
      {
        class: 'qhelp',
        type: 'button',
        'aria-label': about ? `What is "${about}"?` : 'What is this?',
        'aria-expanded': 'false',
      },
      '?',
    );
    btn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (openTip && openTip.btn === btn) return closeTip();
      closeTip();
      const pop = h('div', { class: 'qpop', role: 'tooltip' }, about ? h('b', {}, about) : null, h('p', {}, text));
      document.body.append(pop);
      // under the ?, kept inside the window; above it when there is no room below
      const r = btn.getBoundingClientRect(),
        w = Math.min(320, innerWidth - 24);
      pop.style.width = `${w}px`;
      pop.style.left = `${Math.max(12, Math.min(innerWidth - w - 12, r.left + r.width / 2 - w / 2))}px`;
      const below = r.bottom + 8,
        ph = pop.offsetHeight;
      pop.style.top = `${below + ph > innerHeight - 8 && r.top - ph - 8 > 8 ? r.top - ph - 8 : below}px`;
      btn.setAttribute('aria-expanded', 'true');
      openTip = { btn, pop };
    });
    return btn;
  }
  /** The app's own settings get a ? too: by the id of what they label. */
  const APP_HELP = {
    autostart:
      'When you open this app, the bot starts and goes online by itself. Off: press Start on Home when you want it online.',
    dismiss:
      'Some replies only the member can see (their balance, forms, game windows). They are removed after this long without anyone pressing anything, so they do not pile up.',
    webon:
      'Runs a copy of this dashboard that you and your staff can open on a phone or another computer, signing in with Discord.',
    webaddr:
      "The public https link that leads to this computer, for example from Tailscale Funnel or Cloudflare Tunnel. Discord sends people back to this link after they sign in, so it must match a Redirect on your bot's OAuth2 page (this link followed by /auth/callback).",
    webport:
      'The port on this computer the web dashboard listens on. Point your tunnel at it. Leave it as it is unless another program uses it.',
    weball:
      'Lets other devices on your network reach the dashboard directly. Only needed on a web host or server; with a tunnel, leave it off.',
  };
  function addHelps() {
    for (const [id, text] of Object.entries(APP_HELP)) {
      const label = document.querySelector(`.page label[for="${id}"]`);
      if (label && !label.querySelector('.qhelp')) label.append(helpTip(text, label.textContent.trim()));
    }
  }
  /** What kind of answer a setting takes, for settings without their own words. */
  function kindHelp(d) {
    if (d.kind === 'toggle') return 'Switch it on or off. It saves by itself.';
    if (d.kind === 'number')
      return `A number from ${d.min.toLocaleString()} to ${d.max.toLocaleString()}. It saves when you leave the box.`;
    if (d.kind === 'channel' || d.kind === 'category' || d.kind === 'role')
      return `Pick a ${d.kind} from the list. Pick "No ${d.kind} chosen" to clear it.`;
    if (d.kind === 'list') return 'Type an entry and press Enter to add it. Press the x on an entry to remove it.';
    if (d.kind === 'colour') return 'Pick a color, or type a code like #ff7a59.';
    if (d.kind === 'select') return 'Pick one from the list. It saves by itself.';
    return 'Type it in. It saves when you leave the box or press Enter.';
  }
  /** The {words} a message setting can hold, read from its label, as buttons that put them where the cursor is. */
  function tokenButtons(label, box) {
    const words = [...new Set(String(label).match(/\{[a-z]+\}/gi) || [])];
    if (!words.length) return null;
    return h(
      'div',
      { class: 'tokens', role: 'group', 'aria-label': 'Add a placeholder' },
      h('span', { class: 'muted small' }, 'Add:'),
      words.map((w) =>
        h(
          'button',
          {
            class: 'token',
            type: 'button',
            title: `Put ${w} where the cursor is`,
            onclick: () => {
              const at = box.selectionStart ?? box.value.length,
                end = box.selectionEnd ?? at;
              box.value = box.value.slice(0, at) + w + box.value.slice(end);
              box.focus();
              box.setSelectionRange(at + w.length, at + w.length);
              box.dispatchEvent(new Event('input', { bubbles: true }));
            },
          },
          w,
        ),
      ),
    );
  }
  /** A typing box that is easy to use: a count of the letters left, grows with what is typed (long ones), Enter saves (one-line
   *  ones), Escape puts back what was saved. `save` gets the text. */
  function typeBox({ id, value, max, long, placeholder, save, label }) {
    const box = long
      ? h('textarea', { id, rows: 2, maxlength: max || null, placeholder: placeholder || null, spellcheck: 'true' })
      : h('input', { type: 'text', id, maxlength: max || null, placeholder: placeholder || null, autocomplete: 'off' });
    box.value = value ?? '';
    let kept = box.value;
    const count = max ? h('span', { class: 'count', 'aria-live': 'off' }) : null;
    const fit = () => {
      if (long) {
        box.style.height = 'auto';
        box.style.height = `${Math.min(320, box.scrollHeight + 4)}px`;
      }
      if (count) {
        const left = max - box.value.length;
        count.textContent = `${box.value.length.toLocaleString()} / ${max.toLocaleString()}`;
        count.classList.toggle('near', left < Math.max(10, max * 0.1));
      }
    };
    box.addEventListener('input', fit);
    box.addEventListener('change', () => {
      if (box.value !== kept) {
        kept = box.value;
        save(box.value, box);
      }
    });
    box.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && box.value !== kept) {
        e.stopPropagation();
        box.value = kept;
        fit();
      } else if (e.key === 'Enter' && !long) {
        e.preventDefault();
        box.blur();
      }
    });
    requestAnimationFrame(fit);
    const extras = [tokenButtons(label, box), count].filter(Boolean);
    return {
      box,
      extra: extras.length ? h('div', { class: 'typebar' }, extras) : null,
      set: (v) => {
        box.value = kept = v ?? '';
        fit();
      },
    };
  }

  function chipList({ values, onChange, spaces, max, clean, placeholder, id }) {
    let list = [...(values || [])];
    const wrap = h('div', { class: 'chiplist' });
    const input = h('input', {
      type: 'text',
      id,
      class: 'chipbox',
      placeholder: placeholder || 'Type a word and press Enter',
      autocomplete: 'off',
      spellcheck: 'false',
    });
    const count = h('span', { class: 'muted small' });
    const draw = () => {
      wrap.replaceChildren(
        ...list.map((w) =>
          h(
            'span',
            { class: 'chipw' },
            w,
            h(
              'button',
              {
                type: 'button',
                class: 'chipx',
                'aria-label': `Remove ${w}`,
                title: 'Remove',
                onclick: () => {
                  list = list.filter((x) => x !== w);
                  draw();
                  onChange(list);
                },
              },
              '×',
            ),
          ),
        ),
        input,
      );
      count.textContent = list.length ? `${list.length} in the list. Press Enter after each one.` : '';
    };
    const add = (text, pasted) => {
      const { items, tooLong } = splitEntries(text, { spaces, max: max || 40, pasted, clean });
      const fresh = items.filter((x) => !list.some((y) => y.toLowerCase() === x.toLowerCase()));
      if (tooLong.length)
        toast(
          `Not added: ${tooLong.join(', ')}. That is too long to be one word. Put a space, comma or new line between words.`,
          true,
        );
      if (!fresh.length) {
        input.value = '';
        return;
      }
      if (list.length + fresh.length > 100) {
        toast('A list can have up to 100 entries.', true);
        return;
      }
      list = list.concat(fresh);
      input.value = '';
      draw();
      onChange(list);
      if (fresh.length > 1) toast(`Added ${fresh.length}.`);
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        if (input.value.trim()) add(input.value, false);
      } else if (e.key === 'Backspace' && !input.value && list.length) {
        list = list.slice(0, -1);
        draw();
        onChange(list);
      }
    });
    input.addEventListener('paste', (e) => {
      const t = (e.clipboardData || window.clipboardData).getData('text');
      if (t && /[\s,;|]/.test(t.trim())) {
        e.preventDefault();
        add(t, true);
      }
    });
    input.addEventListener('blur', () => {
      if (input.value.trim()) add(input.value, false);
    });
    draw();
    const box = h('div', { class: 'chipwrap' }, wrap, count);
    box.setValues = (v) => {
      list = [...(v || [])];
      draw();
    };
    return box;
  }
  // plain words for the values some settings choose between
  const CHOICE_WORDS = {
    default: 'Use the usual response',
    delete: 'Delete the message',
    'delete-warn': 'Delete and warn',
    'delete-timeout': 'Delete and time out',
    'move-afk': 'Move them to an AFK channel',
    deafen: 'Deafen them where they are',
    stay: 'Leave them where they are',
    lock: 'Remove the messages and lock the account until staff check',
    undo: 'Undo it at once and tell staff',
    both: 'A raid or a nuke',
    raid: 'A raid (lots of joins at once)',
    nuke: 'A nuke (fast deleting or banning)',
    clean: 'Only remove the messages and tell staff',
    off: 'Off',
    ping: 'A message that pings them',
    quiet: 'A message with no ping',
    card: 'A picture card',
    plain: 'Plain text',
    'language:en': 'English',
    'language:pl': 'Polski',
    'language:es': 'Español',
    'language:pt-BR': 'Português (Brasil)',
    'language:fr': 'Français',
    'language:de': 'Deutsch',
    'language:auto': "Each member's Discord language",
    flat: 'Flat (as it was made)',
    night: 'Night (softer)',
  };
  // a choice with no words of its own still reads like a sentence: "auto-detect" shows as "Auto detect"
  const choiceWords = (x, d) =>
    CHOICE_WORDS[`${d?.key}:${x}`] ??
    CHOICE_WORDS[x] ??
    String(x).charAt(0).toUpperCase() + String(x).slice(1).replace(/[-_]/g, ' ');
  // Settings that turn a module's only feature on or off: the module's own switch does that, so they only show when they
  // were switched off (paused) in Discord, to switch back on.
  const PAUSE_ONLY = ['altwatch.enabled', 'deadchat.enabled'];
  // Pictures are picked in the welcome and goodbye designer, not typed as file names.
  const DESIGNER_ONLY = [
    'member-management.welcomeImage',
    'member-management.goodbyeImage',
    'member-management.welcomeMorePictures',
    'member-management.goodbyeMorePictures',
  ];
  // Picking the channel switches the feature on.
  const AUTO_ON = {
    'member-management.welcomeChannel': ['welcomeEnabled', 'Welcome messages'],
    'member-management.goodbyeChannel': ['goodbyeEnabled', 'Goodbye messages'],
    'engagement.starboardChannel': ['starEnabled', 'Starboard posts'],
    'member-management.birthdayChannel': null,
  };
  // Lists of channels or roles: picked from the server's own, kept as the same IDs as before.
  const PICK_LISTS = {
    'engagement.starIgnoreChannels': 'channels',
    'community.noXpChannels': 'channels',
    'plural.channels': 'text',
    'stats.ignoredChannels': 'channels',
    'stats.inactiveExemptRoles': 'roles',
  };
  // Lists with a fixed set of choices: ticks.
  const TICK_LISTS = {
    'deadchat.topics': [
      ['gaming', 'Gaming'],
      ['furry', 'Furry'],
      ['food', 'Food'],
      ['cars', 'Cars'],
      ['movies', 'Movies and shows'],
      ['anime', 'Anime'],
      ['music', 'Music'],
      ['animals', 'Animals and pets'],
      ['travel', 'Travel'],
      ['sports', 'Sports'],
      ['hobbies', 'Hobbies'],
      ['books', 'Books'],
      ['life', 'Life and you'],
      ['hypothetical', 'What if'],
      ['wyr', 'Would you rather'],
      ['nostalgia', 'Nostalgia'],
      ['tech', 'Tech'],
      ['science', 'Science and space'],
      ['work', 'School and work'],
      ['seasons', 'Holidays and seasons'],
    ],
    'support.hiddenCategories': [
      ['scam', 'Scam or hacked account'],
      ['safety', 'Safety concern'],
      ['report', 'Report a member'],
      ['appeal', 'Appeal'],
      ['bot', 'Problem with the bot'],
      ['access', 'Role or access help'],
      ['partner', 'Partnership'],
      ['other', 'Question or other'],
    ],
    'support.hiddenStaffButtons': [
      ['claim', 'Claim'],
      ['priority', 'Priority'],
      ['transcript', 'Transcript'],
      ['reply', 'Reply as the bot'],
    ],
  };
  // One server time zone: every module that needs one shares it, so changing it in one place changes it everywhere.
  const TZ_MODULES = ['reminders', 'stats', 'achievements', 'engagement', 'partyfinder', 'member-management'];
  const TZ_PLACES = [
    [-10, 'Hawaii'],
    [-9, 'Alaska'],
    [-8, 'Los Angeles, Vancouver'],
    [-7, 'Denver, Phoenix'],
    [-6, 'Chicago, Mexico City'],
    [-5, 'New York, Toronto'],
    [-4, 'Halifax, Santiago'],
    [-3, 'São Paulo, Buenos Aires'],
    [-2, 'South Georgia'],
    [-1, 'Azores, Cape Verde'],
    [0, 'London, Lisbon, UTC'],
    [1, 'Berlin, Paris, Lagos'],
    [2, 'Athens, Cairo, Johannesburg'],
    [3, 'Moscow, Istanbul, Nairobi'],
    [4, 'Dubai'],
    [5, 'Karachi'],
    [6, 'Dhaka'],
    [7, 'Bangkok, Jakarta'],
    [8, 'Singapore, Perth, Manila'],
    [9, 'Tokyo, Seoul'],
    [10, 'Sydney, Brisbane'],
    [11, 'Solomon Islands'],
    [12, 'Auckland, Fiji'],
  ];
  const utc = (n) => (n === 0 ? 'UTC' : `UTC${n > 0 ? '+' : '−'}${Math.abs(n)}`);
  /** The first sentence of a setting's help, shown under its name. */
  const firstLine = (t) => {
    if (!t) return '';
    const m = String(t).match(/^.*?[.!?](\s|$)/);
    return (m ? m[0] : String(t)).trim();
  };
  /** Chips with names for a list of channel or role IDs, and a menu to add one more. */
  function pickList({ id, values, options, noun, onChange }) {
    let list = [...(values || [])];
    const name = (v) => {
      const o = options.find((x) => x.id === v);
      return o ? o.label : `Unknown ${noun}`;
    };
    const wrap = h('div', { class: 'chips pickchips' });
    const add = h('select', {
      id,
      onchange: (e) => {
        if (e.target.value && !list.includes(e.target.value)) {
          list = [...list, e.target.value];
          paint();
          onChange(list);
        }
      },
    });
    function paint() {
      wrap.replaceChildren(
        ...list.map((v) =>
          h(
            'span',
            { class: 'chip on' },
            name(v),
            h(
              'button',
              {
                type: 'button',
                class: 'chipx',
                'aria-label': `Remove ${name(v)}`,
                onclick: () => {
                  list = list.filter((x) => x !== v);
                  paint();
                  onChange(list);
                },
              },
              '×',
            ),
          ),
        ),
      );
      add.replaceChildren(
        h('option', { value: '' }, list.length ? `Add another ${noun}…` : `Add a ${noun}…`),
        ...options.filter((o) => !list.includes(o.id)).map((o) => h('option', { value: o.id }, o.label)),
      );
      add.value = '';
    }
    paint();
    const box = h('div', { class: 'pickbox' }, wrap, add);
    box.setValues = (v) => {
      list = [...(v || [])];
      paint();
    };
    return box;
  }
  /** Ticks for a list with a fixed set of choices. */
  function tickList({ id, values, choices, onChange }) {
    let list = [...(values || [])];
    const box = h(
      'div',
      { class: 'ticks', id, role: 'group' },
      choices.map(([v, label]) =>
        h(
          'label',
          { class: 'tick' },
          h('input', {
            type: 'checkbox',
            checked: list.includes(v),
            onchange: (e) => {
              list = e.target.checked ? [...new Set([...list, v])] : list.filter((x) => x !== v);
              onChange(list);
            },
          }),
          h('span', {}, label),
        ),
      ),
    );
    box.setValues = (v) => {
      list = [...(v || [])];
      box.querySelectorAll('input').forEach((c, i) => (c.checked = list.includes(choices[i][0])));
    };
    return box;
  }
  function settingRow(guild, module, d, lists) {
    const full = `${module}.${d.key}`;
    if (PAUSE_ONLY.includes(full) && d.value !== false) return null;
    if (DESIGNER_ONLY.includes(full)) return null;
    const id = `s-${module}-${d.key}`;
    const save = async (value, el) => {
      try {
        const kept = await call('setting_set', { guild, module, key: d.key, value });
        d.value = kept;
        note.textContent = 'Saved';
        note.className = 'saved show';
        setTimeout(() => {
          note.className = 'saved';
        }, 1500);
      } catch (e) {
        toast(e.message, true);
        if (el) setInput(d.value);
      }
    };
    const note = h('span', { class: 'saved', 'aria-live': 'polite' });
    const said = firstLine(window.GBHelp?.[full]);
    const helpLine = said ? h('p', { class: 'sethelp', id: `${id}-help` }, said) : null;
    let input,
      setInput = () => {};
    if (d.kind === 'toggle') {
      input = h('input', {
        type: 'checkbox',
        class: 'toggle',
        role: 'switch',
        id,
        checked: !!d.value,
        onchange: (e) => save(e.target.checked),
      });
      if (helpLine) input.setAttribute('aria-describedby', helpLine.id);
      return h(
        'div',
        { class: 'setting inline' },
        h(
          'div',
          { class: 'setlabel' },
          h('label', { for: id }, d.label, helpTip(window.GBHelp?.[full] || kindHelp(d), d.label)),
          helpLine,
        ),
        note,
        input,
      );
    }
    let extra = null,
      bad = null;
    if (d.key === 'timezoneOffset' && d.kind === 'number') {
      const now = Number(d.value ?? 0);
      input = h(
        'select',
        {
          id,
          onchange: async (e) => {
            const v = Number(e.target.value);
            await save(v, e.target);
            // the other modules follow, so the server has one time zone
            await Promise.all(
              TZ_MODULES.filter((m) => m !== module).map((m) =>
                call('setting_set', { guild, module: m, key: 'timezoneOffset', value: v }).catch(() => null),
              ),
            );
          },
        },
        (TZ_PLACES.some(([n]) => n === now) ? TZ_PLACES : [...TZ_PLACES, [now, 'Your own']])
          .sort((a, b) => a[0] - b[0])
          .map(([n, place]) => h('option', { value: String(n), selected: n === now }, `${place} (${utc(n)})`)),
      );
      input.dataset.hint =
        'The same time zone is used everywhere in this server. Clocks that change for summer need it changed by hand.';
      setInput = (v) => {
        input.value = String(v ?? 0);
      };
      return h(
        'div',
        { class: 'setting field' },
        h('div', { class: 'row tight' }, h('label', { for: id }, 'Server time zone'), note),
        input,
        h('span', { class: 'hint' }, input.dataset.hint),
      );
    }
    if (d.kind === 'number') {
      // a number outside what the setting takes is said right there, and not sent
      bad = h('span', { class: 'hint bad', hidden: true });
      input = h('input', {
        type: 'number',
        id,
        min: d.min,
        max: d.max,
        value: d.value ?? '',
        inputmode: 'numeric',
        step: 1,
        oninput: (e) => {
          const v = e.target.value;
          const off = v !== '' && (Number(v) < d.min || Number(v) > d.max || !Number.isInteger(Number(v)));
          bad.hidden = !off;
          bad.textContent = off
            ? `Use a whole number from ${d.min.toLocaleString()} to ${d.max.toLocaleString()}.`
            : '';
          e.target.toggleAttribute('aria-invalid', off);
        },
        onchange: (e) => {
          if (!e.target.hasAttribute('aria-invalid') && e.target.value !== '') save(e.target.value, e.target);
        },
        onkeydown: (e) => {
          if (e.key === 'Enter') e.target.blur();
        },
      });
    } else if (d.kind === 'channel' || d.kind === 'category' || d.kind === 'role') {
      const all =
        d.kind === 'role'
          ? lists.roles
          : lists.channels.filter((c) => c.kind === (d.kind === 'category' ? 'category' : 'text'));
      if (all.length) {
        input = h(
          'select',
          {
            id,
            onchange: async (e) => {
              const v = e.target.value || null;
              await save(v);
              // picking where something goes switches it on, so there is no second switch to find
              const pair = AUTO_ON[full];
              if (v && pair) {
                try {
                  await call('setting_set', { guild, module, key: pair[0], value: true });
                  const sw = document.getElementById(`s-${module}-${pair[0]}`);
                  if (sw && !sw.checked) {
                    sw.checked = true;
                    toast(`${pair[1]} are on.`);
                  }
                } catch {
                  /* the channel is saved either way */
                }
              }
            },
          },
          h('option', { value: '' }, `No ${d.kind} chosen`),
          all.map((c) =>
            h('option', { value: c.id, selected: c.id === d.value }, d.kind === 'channel' ? `# ${c.name}` : c.name),
          ),
        );
      } else {
        input = h('input', {
          type: 'text',
          id,
          value: d.value ?? '',
          placeholder: `Paste a ${d.kind} ID`,
          onchange: (e) => save(e.target.value.trim() || null, e.target),
        });
        input.dataset.hint = `Start the bot to pick from a list of ${d.kind}s.`;
      }
    } else if (d.kind === 'colour') {
      // a real color picker next to the code, kept in step with each other
      const code = h('input', {
        type: 'text',
        id,
        class: 'colourcode',
        maxlength: 7,
        value: d.value ?? '',
        placeholder: '#rrggbb',
        spellcheck: 'false',
        'aria-label': `${d.label} (code)`,
      });
      const wheel = h('input', {
        type: 'color',
        class: 'colourwheel',
        value: /^#[0-9a-f]{6}$/i.test(d.value ?? '') ? d.value : '#000000',
        'aria-label': `${d.label} (picker)`,
        oninput: (e) => {
          code.value = e.target.value;
        },
        onchange: (e) => save(e.target.value, code),
      });
      code.addEventListener('change', () => {
        const v = code.value.trim();
        if (/^#?[0-9a-f]{3}([0-9a-f]{3})?$/i.test(v)) {
          const full = '#' + v.replace('#', '');
          wheel.value = full.length === 4 ? '#' + [...full.slice(1)].map((c) => c + c).join('') : full;
        }
        save(v, code);
      });
      input = h('div', { class: 'colourrow' }, wheel, code);
    } else if (d.kind === 'select') {
      input = h(
        'select',
        { id, onchange: (e) => save(e.target.value) },
        d.options.map((x) => h('option', { value: x, selected: x === d.value }, choiceWords(x, d))),
      );
    } else if (d.kind === 'list' && PICK_LISTS[full] && (lists.channels || []).length) {
      const what = PICK_LISTS[full];
      const options =
        what === 'roles'
          ? (lists.roles || []).map((r) => ({ id: r.id, label: r.name }))
          : (lists.channels || [])
              .filter((c) => (what === 'text' ? c.kind === 'text' : c.kind === 'text' || c.kind === 'category'))
              .map((c) => ({ id: c.id, label: c.kind === 'category' ? `${c.name} (category)` : `# ${c.name}` }));
      input = pickList({
        id,
        values: d.value || [],
        options,
        noun: what === 'roles' ? 'role' : 'channel',
        onChange: (list) => save(list),
      });
    } else if (d.kind === 'list' && TICK_LISTS[full]) {
      // a server's own ticket kinds that are already hidden show as ticked boxes too
      const known = TICK_LISTS[full].map(([v]) => v);
      const extra = (d.value || []).filter((v) => !known.includes(v)).map((v) => [v, v]);
      input = tickList({
        id,
        values: d.value || [],
        choices: [...TICK_LISTS[full], ...extra],
        onChange: (list) => save(list),
      });
    } else if (d.kind === 'list') {
      // the strike ladder is one step per line (so a step has spaces in it); every other list is words, links or names
      const steps = d.key === 'strikeLadder';
      input = chipList({
        id,
        values: d.value || [],
        spaces: !steps,
        max: d.key === 'allowedDomains' ? 100 : 40,
        placeholder: steps
          ? 'Type a step like 2 timeout 1d and press Enter'
          : d.key === 'allowedDomains'
            ? 'Type a website like youtube.com and press Enter'
            : 'Type a word and press Enter',
        clean:
          d.key === 'allowedDomains'
            ? (x) =>
                x
                  .toLowerCase()
                  .replace(/^[a-z]+:\/\//, '')
                  .replace(/^www\./, '')
                  .replace(/[/?#].*$/, '')
            : undefined,
        onChange: (list) => save(list),
      });
    } else {
      // messages and other long text get a box that grows, a letter count and buttons for their {placeholders}
      // passwords are typed into a hidden box and never shown again
      if (/Password$/.test(d.key)) {
        input = h('input', {
          type: 'password',
          id,
          autocomplete: 'off',
          spellcheck: 'false',
          placeholder: d.value ? 'Saved. Type a new one to change it' : 'Type the password',
          onchange: (e) => {
            const v = e.target.value;
            e.target.value = '';
            e.target.placeholder = v ? 'Saved. Type a new one to change it' : 'Type the password';
            save(v || null);
          },
        });
        return h(
          'div',
          { class: 'setting field' },
          h(
            'div',
            { class: 'row tight' },
            h('label', { for: id }, d.label, helpTip(window.GBHelp?.[full] || kindHelp(d), d.label)),
            note,
          ),
          helpLine,
          input,
        );
      }
      const t = typeBox({
        id,
        value: d.value,
        max: d.max,
        long: (d.max || 0) > 120,
        label: d.label,
        save: (v, el) => save(v, el),
      });
      input = t.box;
      extra = t.extra;
    }
    if (module === 'voice' && d.key === 'naturalVoice') extra = hearIt(guild, () => d.value);
    setInput = (v) => {
      if (input.setValues) return input.setValues(v);
      const box = input.matches('input,select,textarea') ? input : input.querySelector('.colourcode');
      box.value = Array.isArray(v) ? v.join(', ') : (v ?? '');
      if (box.classList.contains('colourcode') && /^#[0-9a-f]{6}$/i.test(box.value))
        input.querySelector('.colourwheel').value = box.value;
    };
    const hint =
      d.kind === 'number' ? `${d.min.toLocaleString()} to ${d.max.toLocaleString()}` : input.dataset.hint || null;
    return h(
      'div',
      { class: 'setting field' },
      h(
        'div',
        { class: 'row tight' },
        h('label', { for: id }, d.label, helpTip(window.GBHelp?.[full] || kindHelp(d), d.label)),
        note,
      ),
      helpLine,
      input,
      extra,
      bad,
      hint ? h('span', { class: 'hint' }, hint) : null,
    );
  }

  /** "Hear it": the bot says a short line in the chosen voice, played right here. */
  function hearIt(guild, voice) {
    const note = h('span', { class: 'hint', 'aria-live': 'polite' });
    let playing = null;
    const btn = h(
      'button',
      {
        class: 'btn quiet',
        type: 'button',
        onclick: () =>
          busy(btn, async () => {
            if (playing) {
              playing.pause();
              playing = null;
            }
            note.textContent = 'Getting the voice ready (the first time can take a minute)…';
            try {
              const r = await call('tts_sample', { guild, voice: voice() || null, sample: null });
              note.textContent = r.note || '';
              playing = new Audio(r.audio);
              await playing.play();
            } catch (e) {
              note.textContent = '';
              toast(e.message || String(e), true);
            }
          }),
      },
      '▶ Hear it',
    );
    return h('div', { class: 'row tight' }, btn, note);
  }
  /** A module's settings. With headings, each group folds away so a long list stays short; the first is open. */
  function grouped(guild, module, r) {
    const groups = [];
    // settings with the same heading go together, in the order the headings first appear
    for (const d of r.settings) {
      const name = d.group || '';
      const same = groups.find((x) => x.name === name);
      if (same) same.items.push(d);
      else groups.push({ name, items: [d] });
    }
    if (groups.length < 2)
      return [
        h(
          'div',
          { class: 'settings' },
          r.settings.map((d) => settingRow(guild, module, d, r)),
        ),
      ];
    const opened = (S.groupOpen ??= {});
    return groups.map((gr, k) => {
      const key = `${module}:${gr.name}`;
      const box = h(
        'details',
        {
          class: 'group',
          open: opened[key] ?? k === 0,
          ontoggle: (e) => {
            opened[key] = e.target.open;
          },
        },
        h(
          'summary',
          {},
          h('span', {}, gr.name),
          h('span', { class: 'small muted' }, `${gr.items.length} setting${gr.items.length === 1 ? '' : 's'}`),
        ),
        h(
          'div',
          { class: 'settings' },
          gr.items.map((d) => settingRow(guild, module, d, r)),
        ),
      );
      return box;
    });
  }

  /** Money's reset: one button, a plain question in its place, and a backup made before anything is cleared. */
  function resetZone(g) {
    const btn = h('button', { class: 'btn danger', type: 'button' }, 'Reset the economy…');
    btn.addEventListener('click', () =>
      confirmInline(
        btn,
        `Reset everyone's coins, streaks, items and pets in ${g.name}? A backup is made first.`,
        'Reset',
        async () => {
          const n = await call('economy_reset', { guild: g.id });
          toast(`The economy in ${g.name} was reset (${plural(n, 'wallet', 'wallets')}). A backup was made first.`);
          draw();
        },
      ),
    );
    return h(
      'div',
      { class: 'danger-zone' },
      h(
        'div',
        { class: 'text' },
        h('h3', {}, 'Start the economy again'),
        h(
          'p',
          { class: 'small muted' },
          'Everyone goes back to the starting coins. The shop and settings stay. Members can also be reset one at a time with /money reset in Discord.',
        ),
      ),
      btn,
    );
  }

  // Modules as a grid of app tiles, each opening its own page. The type is a filter and a sort, not a heading.
  const MOD_CATS = [
    'Safety & support',
    'Welcome & members',
    'Levels & stats',
    'Money',
    'Games & fun',
    'Social & profiles',
    'Roles & messages',
    'Music & voice',
    'Connections',
    'Tools & backup',
  ];
  const MOD_CAT = {
    moderation: 0,
    altwatch: 0,
    modmail: 0,
    support: 0,
    'member-management': 1,
    invites: 1,
    deadchat: 1,
    community: 2,
    stats: 2,
    achievements: 2,
    economy: 3,
    fun: 4,
    games: 4,
    critters: 4,
    counting: 4,
    roleplay: 4,
    giveaways: 4,
    eclipseid: 5,
    family: 5,
    plural: 5,
    partyfinder: 5,
    quotes: 5,
    timezones: 5,
    confessions: 5,
    events: 5,
    roles: 6,
    tags: 6,
    messages: 6,
    engagement: 6,
    botnews: 6,
    music: 7,
    voice: 7,
    tempvoice: 7,
    integrations: 8,
    clips: 8,
    reminders: 9,
    utility: 9,
    backup: 9,
    gallery: 5,
    logs: 0,
  };
  /** A module's own drawn badge (icons.js), or its old symbol if that file did not load. */
  const modIcon = (id) => (window.GBIcons ? window.GBIcons.badge(id) : '◆');
  const TAB_OF = (kind) =>
    kind === 'channel' || kind === 'category' || kind === 'role'
      ? 'setup'
      : kind === 'toggle' || kind === 'select' || kind === 'colour'
        ? 'settings'
        : 'advanced';
  function modStatus(m) {
    if (m.needs_setup) return h('span', { class: 'mstatus warn' }, h('i'), 'Needs setup');
    return h('span', { class: 'mstatus' + (m.on ? ' is-on' : '') }, h('i'), m.on ? 'On' : 'Off');
  }
  function moduleSwitch(g, m, after) {
    return h('input', {
      type: 'checkbox',
      class: 'toggle',
      role: 'switch',
      checked: m.on,
      'aria-label': `${m.name} on`,
      onclick: (e) => e.stopPropagation(),
      onchange: async (e) => {
        try {
          await call('module_set', { guild: g.id, module: m.id, on: e.target.checked });
          m.on = e.target.checked;
          toast(`${m.name} turned ${m.on ? 'on' : 'off'}`);
          after && after();
        } catch (err) {
          e.target.checked = !e.target.checked;
          toast(err.message, true);
        }
      },
    });
  }
  function pageServers() {
    const invite = h(
      'button',
      { class: 'btn quiet', type: 'button', onclick: (e) => busy(e.target, () => call('open', { what: 'invite' })) },
      'Invite to a server',
    );
    const body = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    (async () => {
      let servers;
      try {
        servers = await call('servers');
      } catch (e) {
        body.replaceChildren(h('p', { class: 'msg bad' }, e.message));
        return;
      }
      if (!servers.length) {
        body.replaceChildren(
          h('div', { class: 'head' }, h('h1', {}, 'Modules')),
          h(
            'div',
            { class: 'card empty' },
            h('h2', {}, 'No servers yet'),
            h(
              'p',
              { class: 'muted' },
              S.o.token_saved
                ? 'Invite the bot to a server, then start it. The server shows up here a moment after the bot joins.'
                : "Add your bot's token first, then invite the bot to a server.",
            ),
            h(
              'div',
              { class: 'btns' },
              S.o.token_saved
                ? invite
                : h('button', { class: 'btn', type: 'button', onclick: () => go('bot') }, 'Add token'),
            ),
          ),
        );
        return;
      }
      const g = servers.find((x) => x.id === S.guild) || servers[0];
      S.guild = g.id;
      const picker =
        servers.length > 1
          ? h(
              'div',
              { class: 'field slim page-guild' },
              h('label', { for: 'guild' }, 'Server'),
              h(
                'select',
                {
                  id: 'guild',
                  onchange: (e) => {
                    S.guild = e.target.value;
                    S.open = null;
                    draw();
                  },
                },
                servers.map((x) => h('option', { value: x.id, selected: x.id === g.id }, x.name)),
              ),
            )
          : h('span', { class: 'muted' }, g.name);
      const m = S.open && g.modules.find((x) => x.id === S.open);
      const move = manyBots()
        ? h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              'aria-expanded': String(S.moving === g.id),
              onclick: () => {
                S.moving = S.moving === g.id ? null : g.id;
                draw();
              },
            },
            'Move to another bot',
          )
        : null;
      body.replaceChildren(
        ...(m
          ? modulePage(g, m)
          : [...moduleGrid(g, picker, invite, move), S.moving === g.id && manyBots() ? moveCard(g) : null].filter(
              Boolean,
            )),
      );
    })();
    return [body];
  }
  /** Moving one server to another of the app's bots: everything comes across and this bot leaves the server. */
  function moveCard(g) {
    const list = h('div', { class: 'stack' }, h('p', { class: 'muted small' }, 'Loading…'));
    const here = (S.bots.bots.find((b) => b.showing) || {}).name || 'This bot';
    async function load() {
      let targets;
      try {
        targets = await call('move_targets', { guild: g.id });
      } catch (e) {
        list.replaceChildren(h('p', { class: 'msg bad' }, e.message));
        return;
      }
      if (!targets.length) {
        S.moving = null;
        draw();
        return;
      }
      list.replaceChildren(
        ...targets.map((t) => {
          let what;
          if (!t.set_up)
            what = [
              h('p', { class: 'muted small' }, 'Not set up yet.'),
              h('button', { class: 'btn quiet', type: 'button', onclick: () => showBot(t.id) }, 'Set it up'),
            ];
          else if (!t.online)
            what = [
              h('p', { class: 'muted small' }, 'Offline. Start it first.'),
              h('button', { class: 'btn quiet', type: 'button', onclick: () => showBot(t.id) }, `Go to ${t.name}`),
            ];
          else if (!t.in_server)
            what = [
              h('p', { class: 'muted small' }, `Not in ${g.name} yet.`),
              h(
                'div',
                { class: 'btns' },
                h(
                  'button',
                  {
                    class: 'btn',
                    type: 'button',
                    onclick: (e) => busy(e.target, () => call('move_invite', { guild: g.id, to: t.id })),
                  },
                  `Add it to ${g.name}`,
                ),
                h(
                  'button',
                  { class: 'btn quiet', type: 'button', onclick: (e) => busy(e.target, load) },
                  'Check again',
                ),
              ),
            ];
          else {
            const go = h('button', { class: 'btn', type: 'button' }, `Move to ${t.name}`);
            go.addEventListener('click', () =>
              confirmInline(
                go,
                `Everything ${here} keeps for ${g.name} (settings, levels, coins, warnings, tickets and the rest) goes to ${t.name}. Then ${here} deletes its copy and leaves the server.`,
                'Move it',
                async () => {
                  const r = await call('move_server', { guild: g.id, to: t.id });
                  toast(
                    `${g.name} moved to ${t.name} (${plural(r.rows, 'saved thing', 'saved things')}).${r.panels ? ` ${plural(r.panels, 'ticket panel was', 'ticket panels were')} posted again.` : ''}`,
                  );
                  S.moving = null;
                  S.guild = null;
                  await refresh();
                  draw();
                },
              ),
            );
            what = [h('p', { class: 'muted small' }, 'Ready.'), go];
          }
          return h(
            'div',
            { class: 'row move-row' },
            h('div', { class: 'text' }, h('b', {}, t.name)),
            h('div', { class: 'move-what' }, what),
          );
        }),
      );
    }
    load();
    return h(
      'div',
      { class: 'card', id: 'move-card' },
      h('h2', {}, `Move ${g.name} to another bot`),
      h(
        'p',
        { class: 'muted' },
        `Give ${g.name} a bot of its own (its own name and picture) without losing anything. Pick one of your other bots below. It has to be online and in the server.`,
      ),
      list,
      h(
        'p',
        { class: 'note small' },
        'Buttons the old bot posted only work while it is in the server, so post role menus, the verify button and voice room panels again from the new bot. Ticket panels are posted again for you. Moving to a bot on another computer? Run /server move in Discord to get a code.',
      ),
    );
  }
  // Favorite modules sit at the top of the grid. Kept on this device.
  const favMods = () => {
    try {
      return new Set(JSON.parse(localStorage.getItem('gb-fav-mods') || '[]'));
    } catch {
      return new Set();
    }
  };
  function toggleFav(id) {
    const f = favMods();
    if (f.has(id)) f.delete(id);
    else f.add(id);
    try {
      localStorage.setItem('gb-fav-mods', JSON.stringify([...f]));
    } catch {
      /* not kept */
    }
  }
  const MOD_SORTS = [
    ['setup', 'Needs setup first'],
    ['az', 'A to Z'],
    ['on', 'Turned on first'],
  ];
  function sortMods(list, how) {
    const fav = favMods(),
      byName = (a, b) => a.name.localeCompare(b.name);
    const rank =
      {
        setup: (m) => (m.needs_setup ? 0 : m.on ? 1 : 2),
        az: () => 0,
        on: (m) => (m.on ? 0 : 1),
        type: (m) => MOD_CAT[m.id] ?? 9,
      }[how] || (() => 0);
    return [...list].sort(
      (a, b) => (fav.has(b.id) ? 1 : 0) - (fav.has(a.id) ? 1 : 0) || rank(a) - rank(b) || byName(a, b),
    );
  }
  function moduleGrid(g, picker, invite, move) {
    S.modq = S.modq || '';
    S.modf = S.modf || 'all';
    S.modc = S.modc ?? -1;
    if (!S.mods) {
      try {
        S.mods = localStorage.getItem('gb-mod-sort') || 'setup';
        if (!MOD_SORTS.some(([k]) => k === S.mods)) S.mods = 'setup';
      } catch {
        S.mods = 'setup';
      }
    }
    const list = h('div', { class: 'modlist' });
    const search = h('input', {
      type: 'search',
      placeholder: 'Search modules and settings',
      'aria-label': 'Search modules and settings',
      id: 'modsearch',
      value: S.modq,
      oninput: (e) => {
        S.modq = e.target.value.toLowerCase();
        paint();
      },
    });
    const seg = h(
      'div',
      { class: 'seg', role: 'group', 'aria-label': 'Show' },
      [
        ['all', 'All'],
        ['on', 'On'],
        ['off', 'Off'],
        ['setup', 'Needs setup'],
      ].map(([k, l]) =>
        h(
          'button',
          {
            type: 'button',
            'aria-pressed': String(S.modf === k),
            onclick: (e) => {
              S.modf = k;
              for (const b of seg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
              paint();
            },
          },
          l,
        ),
      ),
    );
    S.modView ??= (() => {
      try {
        return localStorage.getItem('gb-mod-view') || 'cats';
      } catch {
        return 'cats';
      }
    })();
    const catBar = h('div', { class: 'catbar', role: 'group', 'aria-label': 'Kind of module' });
    function paintCats() {
      const count = (k) => g.modules.filter((m) => k < 0 || (MOD_CAT[m.id] ?? 9) === k).length;
      catBar.replaceChildren(
        ...[[-1, 'All'], ...MOD_CATS.map((c, k) => [k, c])]
          .filter(([k]) => count(k) > 0)
          .map(([k, label]) =>
            h(
              'button',
              {
                type: 'button',
                class: 'catchip',
                'data-cat': String(k),
                'aria-pressed': String(S.modc === k),
                onclick: () => {
                  S.modc = k;
                  paintCats();
                  paint();
                },
              },
              label,
              h('small', {}, String(count(k))),
            ),
          ),
      );
    }
    paintCats();
    const viewSeg = h(
      'div',
      { class: 'seg', role: 'group', 'aria-label': 'Layout' },
      [
        ['cats', 'By category'],
        ['list', 'One list'],
      ].map(([k, l]) =>
        h(
          'button',
          {
            type: 'button',
            'aria-pressed': String(S.modView === k),
            onclick: (e) => {
              S.modView = k;
              try {
                localStorage.setItem('gb-mod-view', k);
              } catch {
                /* not kept */
              }
              for (const b of viewSeg.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
              paint();
            },
          },
          l,
        ),
      ),
    );
    const sorter = h(
      'label',
      { class: 'mcat' },
      h('span', { class: 'sr-only' }, 'Sort'),
      h(
        'select',
        {
          'aria-label': 'Sort modules',
          onchange: (e) => {
            S.mods = e.target.value;
            try {
              localStorage.setItem('gb-mod-sort', S.mods);
            } catch {
              /* not kept */
            }
            paint();
          },
        },
        MOD_SORTS.map(([k, label]) => h('option', { value: k, selected: S.mods === k }, label)),
      ),
    );
    // one search for every setting in every module: the first search loads them all, later ones are instant
    const hits = h('div', { class: 'sethits-holder' });
    async function settingIndex() {
      if (S.setIndex?.guild === g.id) return S.setIndex.list;
      const all = await Promise.all(
        g.modules.map((m) =>
          call('settings', { guild: g.id, module: m.id })
            .then((r) => (r?.settings || []).map((d) => ({ m, d, r })))
            .catch(() => []),
        ),
      );
      const list = all
        .flat()
        .filter(({ m, d }) => !DESIGNER_ONLY.includes(`${m.id}.${d.key}`) && !/Password$/.test(d.key));
      S.setIndex = { guild: g.id, list };
      return list;
    }
    async function paintHits() {
      const q = S.modq.trim();
      if (q.length < 2) return hits.replaceChildren();
      const list = await settingIndex();
      if (S.modq.trim() !== q) return;
      const words = q.split(/\s+/);
      const found = list.filter(({ m, d }) => {
        const text = `${d.label} ${d.group || ''} ${window.GBHelp?.[`${m.id}.${d.key}`] || ''} ${m.name}`.toLowerCase();
        return words.every((w) => text.includes(w));
      });
      if (!found.length) return hits.replaceChildren();
      const more = found.length - 8;
      hits.replaceChildren(
        h(
          'div',
          { class: 'card sethits' },
          h('h2', {}, plural(found.length, 'setting matches', 'settings match')),
          h(
            'ul',
            {},
            found
              .slice(0, 8)
              .map(({ m, d, r }) =>
                h(
                  'li',
                  {},
                  h(
                    'button',
                    { type: 'button', onclick: () => openSetting(m, d, r) },
                    h(
                      'span',
                      { class: 'ticon', 'data-cat': String(MOD_CAT[m.id] ?? 9), 'aria-hidden': 'true' },
                      modIcon(m.id),
                    ),
                    h(
                      'span',
                      { class: 'shtext' },
                      h('strong', {}, d.label),
                      h('small', {}, d.group ? `${m.name} · ${d.group}` : m.name),
                    ),
                    h('span', { class: 'shgo', 'aria-hidden': 'true' }, '›'),
                  ),
                ),
              ),
          ),
          more > 0
            ? h('p', { class: 'muted' }, `And ${plural(more, 'more', 'more')}. Add another word to narrow it down.`)
            : null,
        ),
      );
    }
    function openSetting(m, d, r) {
      const easy = essentialKeys(m, r).includes(d.key);
      S.open = m.id;
      S.modTab = easy ? 'setup' : 'advanced';
      S.advq = easy ? '' : d.label;
      flashSetting(`s-${m.id}-${d.key}`);
      draw();
    }
    function paint() {
      paintHits();
      const fav = favMods();
      const filtered = g.modules.filter(
        (m) =>
          (!S.modq || `${m.name} ${m.id} ${m.about}`.toLowerCase().includes(S.modq)) &&
          (S.modc < 0 || (MOD_CAT[m.id] ?? 9) === S.modc) &&
          (S.modf === 'all' ||
            (S.modf === 'on' && m.on) ||
            (S.modf === 'off' && !m.on) ||
            (S.modf === 'setup' && m.needs_setup)),
      );
      const shown = sortMods(filtered, S.mods);
      const tile = (m) =>
        h(
          'div',
          {
            class: 'tile',
            role: 'button',
            tabindex: '0',
            onclick: () => {
              S.open = m.id;
              S.modTab = null;
              S.advq = '';
              draw();
            },
            onkeydown: (e) => {
              if (e.key === 'Enter') {
                S.open = m.id;
                S.modTab = null;
                S.advq = '';
                draw();
              }
            },
          },
          h(
            'div',
            { class: 'ttop' },
            h('span', { class: 'ticon', 'data-cat': String(MOD_CAT[m.id] ?? 9), 'aria-hidden': 'true' }, modIcon(m.id)),
            h(
              'span',
              { class: 'tname' },
              h('strong', {}, m.name),
              h('small', { class: 'tcat' }, MOD_CATS[MOD_CAT[m.id] ?? 9] || ''),
            ),
            h(
              'button',
              {
                class: 'favbtn',
                type: 'button',
                'aria-pressed': String(fav.has(m.id)),
                'aria-label': fav.has(m.id) ? `Unpin ${m.name}` : `Pin ${m.name} to the top`,
                title: fav.has(m.id) ? 'Pinned to the top' : 'Pin to the top',
                onclick: (e) => {
                  e.stopPropagation();
                  toggleFav(m.id);
                  paint();
                },
                onkeydown: (e) => e.stopPropagation(),
              },
              fav.has(m.id) ? '★' : '☆',
            ),
          ),
          h('p', { class: 'tdesc' }, m.about),
          h('div', { class: 'tfoot' }, modStatus(m), moduleSwitch(g, m, paint)),
        );
      // By category: pinned modules first, then one titled group for each kind of module. Searching, or picking one
      // kind, shows a single list.
      const grouped = S.modView !== 'list' && S.modc < 0 && !S.modq.trim();
      const groups = grouped
        ? [
            ['★ Pinned', shown.filter((m) => fav.has(m.id))],
            ...MOD_CATS.map((c, k) => [c, shown.filter((m) => !fav.has(m.id) && (MOD_CAT[m.id] ?? 9) === k)]),
          ].filter(([, l]) => l.length)
        : [[null, shown]];
      list.replaceChildren(
        ...(shown.length
          ? groups.map(([title, l]) =>
              h(
                'section',
                { class: 'mgroup' },
                title ? h('h2', { class: 'mgrouphead' }, title, h('small', {}, String(l.length))) : null,
                h('div', { class: 'tiles' }, l.map(tile)),
              ),
            )
          : S.modq.trim().length >= 2
            ? []
            : [h('div', { class: 'card empty' }, h('p', { class: 'muted' }, 'No modules match. Try another word.'))]),
      );
    }
    paint();
    return [
      h(
        'div',
        { class: 'card modhead' },
        h(
          'div',
          {},
          h('h1', {}, 'Modules'),
          h('p', { class: 'muted' }, 'Turn features on or off. Click one to set it up.'),
        ),
        h(
          'div',
          { class: 'modtools' },
          picker,
          h('label', { class: 'msearch' }, h('span', { 'aria-hidden': 'true' }, '🔍'), search),
          sorter,
          viewSeg,
          seg,
          invite,
          move,
        ),
        catBar,
      ),
      hits,
      list,
      g.waiting
        ? h(
            'p',
            { class: 'note' },
            `${plural(g.waiting, 'more module from version 3 is', 'more modules from version 3 are')} turned on in this server. Their settings and data are kept, and each one returns as it is rebuilt.`,
          )
        : null,
    ].filter(Boolean);
  }
  // Panels people post from the dashboard: ticket buttons, the music player and verification.
  const PANELS = {
    support: {
      name: 'Tickets',
      title: 'Ticket panel',
      short: 'Members open a private ticket with your staff',
      about:
        'Members press a button, or pick from a menu, to open a private ticket with your staff. Set up the kinds of ticket below, and posted panels update by themselves.',
      wording: true,
    },
    'member-management': {
      name: 'Verification',
      title: 'Verification panel',
      short: 'New members verify to see the server',
      about:
        'A Verify me button. New members press it to get the verified role and see the rest of the server. Set the verified role in Welcome first.',
      wording: false,
    },
    music: {
      name: 'Music',
      title: 'Music player',
      short: 'Play, skip, volume and queue buttons',
      about:
        'A live player with buttons to play, pause, skip, change the volume and see the queue. It updates by itself while music plays. Posting it again moves it to the new channel.',
      wording: false,
    },
    roles: {
      name: 'Role menus',
      title: 'Role menus',
      short: 'Members pick their own roles',
      about: 'Buttons or a drop-down that members use to give themselves roles.',
      wording: false,
    },
    games: {
      name: 'Arcade',
      title: 'Arcade panel',
      short: 'Slots, blackjack, fishing and mini games',
      about:
        'Buttons for slots, blackjack, coin flip, fishing, Paddle Duel and every mini game that is on. Each button opens a private game just for the member who pressed it. Needs Economy on.',
      wording: false,
    },
  };
  /** The kinds of ticket this server offers: its own and the built-in ones, in order, each with its questions. */
  function ticketKinds(guild) {
    const box = h('div', { class: 'card kinds' }, h('p', { class: 'muted' }, 'Loading…'));
    const COLORS = [
      ['gray', 'Gray'],
      ['blue', 'Blue'],
      ['green', 'Green'],
      ['red', 'Red'],
    ];
    let v = null,
      editing = null;
    const change = async (c, done) => {
      try {
        v = await call('ticket_kinds_change', { guild, change: c });
        editing = null;
        paint();
        document.dispatchEvent(new CustomEvent('gb-panel-changed', { detail: 'support' }));
        if (done) toast(done);
      } catch (e) {
        toast(e.message || String(e), true);
      }
    };
    function form(k) {
      const name = h('input', {
        value: k ? k.label : '',
        maxlength: 40,
        placeholder: 'Staff application',
        'aria-label': 'Name',
      });
      const emoji = h('input', {
        value: k ? k.emoji : '',
        maxlength: 8,
        class: 'emoji-box',
        placeholder: '🎫',
        'aria-label': 'Emoji',
      });
      let color = k ? k.color : 'gray';
      const colors = h(
        'div',
        { class: 'segs', role: 'group', 'aria-label': 'Button color' },
        COLORS.map(([id, l]) =>
          h(
            'button',
            {
              class: `seg dotc c-${id}`,
              type: 'button',
              'aria-pressed': String(color === id),
              onclick: (e) => {
                color = id;
                for (const b of colors.children) b.setAttribute('aria-pressed', String(b === e.currentTarget));
              },
            },
            l,
          ),
        ),
      );
      const qs = [0, 1, 2, 3].map((i) =>
        h('input', {
          value: (k && k.questions[i]) || '',
          maxlength: 45,
          placeholder:
            ['What do you need help with?', 'When did it happen?', 'Anything else staff should know?', ''][i] ||
            'Another question',
          'aria-label': `Question ${i + 1}`,
        }),
      );
      const save = h(
        'button',
        {
          class: 'btn',
          type: 'button',
          onclick: (e) =>
            busy(e.currentTarget, () =>
              change(
                {
                  op: 'save',
                  id: k ? k.id : '',
                  label: name.value,
                  emoji: emoji.value,
                  color,
                  questions: qs.map((q) => q.value),
                },
                k ? 'Saved.' : `Added ${name.value.trim()}.`,
              ),
            ),
        },
        k ? 'Save' : 'Add it',
      );
      const f = h(
        'div',
        { class: 'kind-form' },
        h(
          'div',
          { class: 'kind-row2' },
          h(
            'div',
            { class: 'field grow' },
            h(
              'label',
              {},
              'Name',
              helpTip(
                'What the button or menu choice says, like "Staff application" or "Report a bug". Up to 40 letters.',
                'Name',
              ),
            ),
            name,
          ),
          h('div', { class: 'field' }, h('label', {}, 'Emoji'), emoji),
        ),
        h(
          'div',
          { class: 'field' },
          h(
            'label',
            {},
            'Button color',
            helpTip(
              'The color of its button when the panel shows buttons. Red stands out for urgent things.',
              'Button color',
            ),
          ),
          colors,
        ),
        h(
          'div',
          { class: 'field' },
          h(
            'label',
            {},
            'Questions in the form',
            helpTip(
              'Up to 4 short questions the member answers before the ticket opens, so staff know what it is about. Leave empty for none.',
              'Questions',
            ),
          ),
          h('div', { class: 'stack tight' }, qs),
        ),
        h(
          'div',
          { class: 'btns' },
          save,
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: () => {
                editing = null;
                paint();
              },
            },
            'Cancel',
          ),
        ),
      );
      setTimeout(() => name.focus(), 0);
      return f;
    }
    function paint() {
      const own = v.kinds.filter((k) => k.own).length;
      const rows = v.kinds.map((k, i) =>
        editing === k.id
          ? h('div', { class: 'kind editing' }, form(k))
          : h(
              'div',
              { class: 'kind' + (k.on ? '' : ' off') },
              h(
                'div',
                { class: 'kind-move' },
                h(
                  'button',
                  {
                    class: 'btn quiet small',
                    type: 'button',
                    disabled: i === 0,
                    'aria-label': `Move ${k.label} up`,
                    onclick: () => change({ op: 'move', id: k.id, dir: -1 }),
                  },
                  '↑',
                ),
                h(
                  'button',
                  {
                    class: 'btn quiet small',
                    type: 'button',
                    disabled: i === v.kinds.length - 1,
                    'aria-label': `Move ${k.label} down`,
                    onclick: () => change({ op: 'move', id: k.id, dir: 1 }),
                  },
                  '↓',
                ),
              ),
              h('span', { class: 'kind-emoji', 'aria-hidden': 'true' }, k.emoji || '•'),
              h(
                'div',
                { class: 'grow text' },
                h(
                  'b',
                  {},
                  k.label,
                  ' ',
                  h('span', { class: `cdot c-${k.color}`, title: `${k.color} button` }),
                  k.own ? h('span', { class: 'chip small' }, 'Yours') : null,
                ),
                h(
                  'p',
                  { class: 'muted small' },
                  [
                    k.questions.length
                      ? `${k.questions.length} question${k.questions.length === 1 ? '' : 's'}`
                      : k.report
                        ? 'asks who and why'
                        : k.appeal
                          ? 'asks what to review'
                          : 'no questions',
                    k.urgency !== 'normal' && k.urgency !== 'low' ? `${k.urgency} priority` : null,
                  ]
                    .filter(Boolean)
                    .join(' · '),
                ),
              ),
              h('input', {
                type: 'checkbox',
                class: 'toggle',
                role: 'switch',
                checked: k.on,
                'aria-label': `Show ${k.label}`,
                onchange: (e) => {
                  e.target.disabled = true;
                  change({ op: 'toggle', id: k.id });
                },
              }),
              h(
                'button',
                {
                  class: 'btn quiet small',
                  type: 'button',
                  onclick: () => {
                    editing = k.id;
                    paint();
                  },
                },
                'Edit',
              ),
              k.own
                ? (() => {
                    const del = h('button', { class: 'btn danger small', type: 'button' }, 'Remove');
                    del.addEventListener('click', () =>
                      confirmInline(del, `Remove ${k.label}? Tickets already open stay open.`, 'Remove', () =>
                        change({ op: 'delete', id: k.id }, `Removed ${k.label}.`),
                      ),
                    );
                    return del;
                  })()
                : null,
            ),
      );
      const reasons = h('textarea', { rows: 5, maxlength: 2500, 'aria-label': 'Report reasons' }, v.reasons.join('\n'));
      box.replaceChildren(
        h(
          'div',
          { class: 'row' },
          h(
            'div',
            { class: 'grow' },
            h('h2', {}, 'Kinds of ticket'),
            h(
              'p',
              { class: 'muted small' },
              'What members can open a ticket about in this server. Turn off what you do not need, add your own, and put them in order with the arrows.',
            ),
          ),
          h(
            'div',
            { class: 'segs', role: 'group', 'aria-label': 'Panel style' },
            [
              [true, 'Menu'],
              [false, 'Buttons'],
            ].map(([menu, l]) =>
              h(
                'button',
                {
                  class: 'seg',
                  type: 'button',
                  'aria-pressed': String(v.menu === menu),
                  title: menu
                    ? 'One "Make a ticket" button that opens a menu of these'
                    : 'A button for each of these on the panel',
                  onclick: () => change({ op: 'menu', menu }),
                },
                l,
              ),
            ),
          ),
        ),
        h('div', { class: 'kinds-list' }, rows),
        editing === 'new'
          ? h('div', { class: 'kind editing' }, form(null))
          : h(
              'div',
              { class: 'btns' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  disabled: own >= v.most_own,
                  onclick: () => {
                    editing = 'new';
                    paint();
                  },
                },
                own >= v.most_own ? `${v.most_own} of your own is the most` : 'Add a kind of ticket',
              ),
              (() => {
                const r = h('button', { class: 'btn quiet', type: 'button' }, 'Put back the defaults');
                r.addEventListener('click', () =>
                  confirmInline(
                    r,
                    'Put names, colors, order and switched-off kinds back to normal? Your own kinds stay.',
                    'Reset',
                    () => change({ op: 'reset' }, 'Back to the defaults.'),
                  ),
                );
                return r;
              })(),
            ),
        h(
          'details',
          { class: 'group' },
          h(
            'summary',
            {},
            h('span', {}, 'Report reasons'),
            h('span', { class: 'small muted' }, `${v.reasons.length} reasons`),
          ),
          h(
            'div',
            { class: 'stack' },
            h(
              'p',
              { class: 'muted small' },
              'When someone reports a member, they pick one of these. One per line, up to 25.',
            ),
            reasons,
            h(
              'div',
              { class: 'btns' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.currentTarget, () =>
                      change({ op: 'reasons', list: reasons.value.split('\n') }, 'Reasons saved.'),
                    ),
                },
                'Save reasons',
              ),
            ),
          ),
        ),
      );
    }
    call('ticket_kinds', { guild })
      .then((x) => {
        v = x;
        paint();
      })
      .catch((e) => box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e))));
    return box;
  }
  function panelCard(g, m, r, suffix = '') {
    const p = PANELS[m.id];
    const fieldId = (name) => `panel-${name}${suffix}`;
    const text = (r.channels || []).filter((c) => c.kind !== 'category' && c.kind !== 'voice');
    const ch = h(
      'select',
      { id: fieldId('ch') },
      text.length
        ? text.map((c) => h('option', { value: c.id }, `# ${c.name}`))
        : h('option', { value: '' }, 'Start the bot to pick a channel'),
    );
    const title = h('input', { id: fieldId('title'), value: 'Need help?', maxlength: 200 });
    // empty: the bot's own words, which fit the panel style (one "Make a ticket" button, or a button for each kind)
    const words = h('textarea', {
      id: fieldId('text'),
      rows: 3,
      maxlength: 1500,
      placeholder: 'Leave empty for the usual words, which match the menu or buttons below',
    });
    const pin = h('input', { type: 'checkbox', class: 'toggle', role: 'switch', id: fieldId('pin'), checked: true });
    const preview = h('div', { class: 'dpreview' }, h('p', { class: 'muted small' }, 'Loading the preview…'));
    let timer = null;
    const refresh = () => {
      clearTimeout(timer);
      timer = setTimeout(async () => {
        try {
          preview.replaceChildren(
            discordMessage(
              await call('panel_preview', {
                guild: g.id,
                module: m.id,
                title: p.wording ? title.value : null,
                text: p.wording ? words.value : null,
              }),
              S.o.live.name || 'Good Boy',
            ),
          );
        } catch (e) {
          preview.replaceChildren(h('p', { class: 'muted small' }, e.message));
        }
      }, 200);
    };
    title.addEventListener('input', refresh);
    words.addEventListener('input', refresh);
    refresh();
    // the ticket button editor changes what the panel shows
    document.addEventListener('gb-panel-changed', function again(e) {
      if (!preview.isConnected) {
        document.removeEventListener('gb-panel-changed', again);
        return;
      }
      if (e.detail === m.id) refresh();
    });
    const post = h(
      'button',
      {
        class: 'btn',
        type: 'button',
        onclick: (e) =>
          busy(e.target, async () => {
            if (!ch.value) throw new Error('Start the bot, then pick a channel.');
            await call('post_panel', {
              guild: g.id,
              module: m.id,
              channel: ch.value,
              title: p.wording ? title.value : null,
              text: p.wording ? words.value : null,
              pin: pin.checked,
            });
            toast(
              `Posted${pin.checked ? ' and pinned' : ''} in #${text.find((c) => c.id === ch.value)?.name || 'the channel'}.`,
            );
          }),
      },
      'Post it',
    );
    return h(
      'div',
      { class: 'card panelcard' },
      h(
        'div',
        { class: 'stack' },
        h('div', {}, h('h2', {}, `Post the ${p.title.toLowerCase()}`), h('p', { class: 'muted small' }, p.about)),
        h('div', { class: 'field' }, h('label', { for: fieldId('ch') }, 'Channel'), ch),
        ...(p.wording
          ? [
              h('div', { class: 'field' }, h('label', { for: fieldId('title') }, 'Title'), title),
              h('div', { class: 'field' }, h('label', { for: fieldId('text') }, 'Text'), words),
            ]
          : []),
        h(
          'label',
          { class: 'row pinrow', for: fieldId('pin') },
          h(
            'span',
            {},
            h('strong', {}, 'Pin it in the channel'),
            h('span', { class: 'muted small' }, ' so it stays easy to find'),
          ),
          pin,
        ),
        h('div', { class: 'btns' }, post),
      ),
      h('div', { class: 'stack' }, h('span', { class: 'muted small' }, 'How it will look in Discord'), preview),
    );
  }
  // A card as Discord shows it (from the same layout the bot sends), for previews.
  function discordMessage(d, botName) {
    const md = (t) => {
      const esc = String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
      return esc
        .split('\n')
        .map((line) => {
          let l = line
            .replace(/`([^`]+)`/g, '<code class="dcode">$1</code>')
            .replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
            .replace(/(^|\s)\*(.+?)\*/g, '$1<i>$2</i>')
            .replace(/&lt;#(\d+)&gt;/g, '<span class="dmention">#channel</span>')
            .replace(/&lt;@&amp;(\d+)&gt;/g, '<span class="dmention">@role</span>')
            .replace(/&lt;@!?(\d+)&gt;/g, '<span class="dmention">@member</span>')
            .replace(/&lt;t:\d+:\w&gt;/g, '<span class="dmention">just now</span>');
          if (l.startsWith('### ')) return `<div class="dh3">${l.slice(4)}</div>`;
          if (l.startsWith('-# ')) return `<div class="dsmall">${l.slice(3)}</div>`;
          return `<div>${l || '&nbsp;'}</div>`;
        })
        .join('');
    };
    const html = (x) => {
      const e = h('div');
      e.innerHTML = x;
      return e;
    };
    const part = (c) => {
      if (c.type === 10) return h('div', { class: 'dtext' }, html(md(c.content)));
      if (c.type === 9)
        return h(
          'div',
          { class: 'dsection' },
          h('div', {}, ...c.components.map(part)),
          c.accessory?.media?.url ? h('img', { class: 'dthumb', src: c.accessory.media.url, alt: '' }) : null,
        );
      if (c.type === 1)
        return h(
          'div',
          { class: 'drow' },
          ...c.components.map((b) =>
            b.type === 2
              ? h('span', { class: `dbtn s${b.style}` }, b.emoji?.name ? `${b.emoji.name} ` : '', b.label || '')
              : h('span', { class: 'dselect' }, b.placeholder || 'Pick one'),
          ),
        );
      if (c.type === 13) return h('div', { class: 'dfile' }, '📄 ', (c.file?.url || '').replace('attachment://', ''));
      if (c.type === 14) return h('div', { class: c.divider ? 'dsep' : 'dspace' });
      if (c.type === 12)
        return h(
          'div',
          { class: 'dgallery' },
          ...c.items
            .filter((i) => /^https:/.test(i.media?.url || ''))
            .map((i) => h('img', { src: i.media.url, alt: '', loading: 'lazy', referrerpolicy: 'no-referrer' })),
        );
      return null;
    };
    const top = d.components[0];
    const colour = top.accent_color != null ? `#${top.accent_color.toString(16).padStart(6, '0')}` : 'transparent';
    return h(
      'div',
      { class: 'dmsg' },
      h('img', { class: 'davatar', src: 'mascot.png', alt: '' }),
      h(
        'div',
        {},
        h(
          'div',
          { class: 'dwho' },
          h('b', {}, botName),
          h('span', { class: 'dapp' }, 'APP'),
          h('span', { class: 'dwhen' }, 'Today at 4:20 PM'),
        ),
        h('div', { class: 'dbox', style: `--c:${colour}` }, ...top.components.map(part).filter(Boolean)),
      ),
    );
  }
  /** "Where it works": the module is on everywhere except the channels and categories listed. */
  /**
   * "Where it works": you choose the channels it DOES work in (it works everywhere until you choose). What is kept is the
   * list of channels it is off in, which is every channel you did not pick, so the bot reads it as it always did.
   */
  function whereCard(g, m, r) {
    const chans = r.channels.filter((c) => c.kind !== 'category' && c.kind !== 'other');
    const cats = r.channels.filter((c) => c.kind === 'category');
    const isOff = (c, off) => off.includes(c.id) || (c.parent && off.includes(c.parent));
    // what is on now: everything not switched off (directly or through its category)
    let on = new Set(chans.filter((c) => !isOff(c, r.off_channels || [])).map((c) => c.id));
    let mode = (r.off_channels || []).length ? 'some' : 'all';
    const body = h('div', { class: 'stack' });
    const note = h('span', { class: 'saved', 'aria-live': 'polite' });
    let timer;
    const save = () => {
      clearTimeout(timer);
      timer = setTimeout(async () => {
        const off = mode === 'all' ? [] : chans.filter((c) => !on.has(c.id)).map((c) => c.id);
        try {
          r.off_channels = await call('off_channels_set', { guild: g.id, module: m.id, channels: off });
          note.textContent = 'Saved';
          note.className = 'saved show';
          setTimeout(() => {
            note.className = 'saved';
          }, 1500);
        } catch (e) {
          toast(e.message, true);
        }
      }, 350);
    };
    const row = (c) =>
      h(
        'label',
        { class: 'chanrow' },
        h('input', {
          type: 'checkbox',
          checked: on.has(c.id),
          onchange: (e) => {
            if (e.target.checked) on.add(c.id);
            else on.delete(c.id);
            count();
            save();
          },
        }),
        h('span', {}, `${c.kind === 'voice' ? '🔊 ' : c.kind === 'forum' ? '💬 ' : '# '}${c.name}`),
      );
    const countEl = h('p', { class: 'muted small' });
    const count = () => {
      countEl.textContent = on.size
        ? `Works in ${on.size} of ${chans.length} channels.`
        : 'Nothing is picked yet, so it is off everywhere until you pick some channels.';
    };
    const paint = () => {
      if (mode === 'all') {
        body.replaceChildren(h('p', { class: 'muted small' }, 'It works in every channel, including ones made later.'));
        return;
      }
      if (!chans.length) {
        body.replaceChildren(h('p', { class: 'muted' }, "Start the bot to see this server's channels."));
        return;
      }
      const loose = chans.filter((c) => !c.parent || !cats.some((k) => k.id === c.parent));
      const groups = [
        ...(loose.length ? [{ name: 'No category', items: loose, id: null }] : []),
        ...cats
          .map((k) => ({ name: k.name, id: k.id, items: chans.filter((c) => c.parent === k.id) }))
          .filter((x) => x.items.length),
      ];
      const setAll = (items, yes) => {
        for (const c of items) {
          if (yes) on.add(c.id);
          else on.delete(c.id);
        }
        paint();
        save();
      };
      body.replaceChildren(
        h(
          'div',
          { class: 'btns' },
          h('button', { class: 'btn quiet', type: 'button', onclick: () => setAll(chans, true) }, 'Pick all'),
          h('button', { class: 'btn quiet', type: 'button', onclick: () => setAll(chans, false) }, 'Pick none'),
        ),
        countEl,
        ...groups.map((gr) =>
          h(
            'div',
            { class: 'chancat' },
            h(
              'div',
              { class: 'row tight' },
              h('b', {}, gr.name),
              h(
                'span',
                { class: 'btns' },
                h(
                  'button',
                  { class: 'btn quiet small', type: 'button', onclick: () => setAll(gr.items, true) },
                  'All of these',
                ),
                h(
                  'button',
                  { class: 'btn quiet small', type: 'button', onclick: () => setAll(gr.items, false) },
                  'None',
                ),
              ),
            ),
            h('div', { class: 'chanlist' }, gr.items.map(row)),
          ),
        ),
        h(
          'p',
          { class: 'muted small' },
          'A channel made after you choose is not picked: it works there too until you open this again and choose.',
        ),
      );
      count();
    };
    const choose = (v) => {
      mode = v;
      if (v === 'some' && on.size === chans.length) on = new Set();
      paint();
      save();
      for (const b of seg.children) b.setAttribute('aria-pressed', String(b.dataset.v === v));
    };
    const seg = h(
      'div',
      { class: 'segs', role: 'group', 'aria-label': 'Where it works' },
      h(
        'button',
        {
          class: 'seg',
          type: 'button',
          'data-v': 'all',
          'aria-pressed': String(mode === 'all'),
          onclick: () => choose('all'),
        },
        'Every channel',
      ),
      h(
        'button',
        {
          class: 'seg',
          type: 'button',
          'data-v': 'some',
          'aria-pressed': String(mode === 'some'),
          onclick: () => choose('some'),
        },
        'Only channels I pick',
      ),
    );
    paint();
    return h(
      'div',
      { class: 'card' },
      h('div', { class: 'row tight' }, h('h2', {}, 'Where it works'), note),
      h('p', { class: 'muted' }, `Choose where ${m.name} does its job. Admins can still use its commands anywhere.`),
      seg,
      body,
    );
  }
  /** "Who can use it": this module's permission lines, with role pickers. */
  function whoCard(g, m, r) {
    const DEF = { everyone: 'Everyone', moderator: 'Moderators', admin: 'Administrators' };
    const name = (id) => (r.roles.find((x) => x.id === id) || {}).name || 'a deleted role';
    const box = h(
      'div',
      { class: 'card' },
      h('h2', {}, 'Who can use it'),
      h(
        'p',
        { class: 'muted' },
        'Each line starts with its default. Add roles to choose exactly who can do it instead. The owner and Administrators can always do everything.',
      ),
    );
    const list = h('div', { class: 'list' });
    const set = async (p, roles) => {
      try {
        await call('permission_set', { guild: g.id, key: p.key, roles });
        p.roles = roles;
        toast('Saved.');
      } catch (e) {
        toast(e.message, true);
      }
      paint();
    };
    function paint() {
      list.replaceChildren(
        ...r.permissions.map((p) =>
          h(
            'div',
            { class: 'case' },
            h(
              'div',
              { class: 'text' },
              h('b', {}, p.label),
              h(
                'p',
                { class: 'muted small' },
                p.roles.length
                  ? 'Only these roles (and administrators):'
                  : `Normal rule: ${DEF[p.default] || p.default}`,
              ),
              p.roles.length
                ? h(
                    'div',
                    { class: 'flags' },
                    p.roles.map((id) =>
                      h(
                        'button',
                        {
                          class: 'flag',
                          type: 'button',
                          title: 'Take this role off',
                          onclick: () =>
                            set(
                              p,
                              p.roles.filter((x) => x !== id),
                            ),
                        },
                        `@${name(id)} ✕`,
                      ),
                    ),
                  )
                : null,
            ),
            h(
              'select',
              {
                'aria-label': `Add a role to ${p.label}`,
                onchange: (e) => {
                  if (e.target.value) set(p, [...p.roles, e.target.value]);
                },
              },
              h('option', { value: '' }, p.roles.length ? 'Add another role…' : 'Choose roles…'),
              r.roles.filter((x) => !p.roles.includes(x.id)).map((x) => h('option', { value: x.id }, x.name)),
            ),
          ),
        ),
      );
    }
    paint();
    box.append(list);
    return box;
  }
  /** "History": what the bot has noted lately about this module. */
  function historyCard(g, m) {
    const box = h('div', { class: 'card' }, h('h2', {}, 'History'), h('p', { class: 'muted' }, 'Loading…'));
    call('activity', { guild: g.id, sinceId: 0 }).then(
      (a) => {
        const words = [m.id, ...m.commands.map((c) => c.name)].map((w) => w.toLowerCase());
        const mine = a.entries
          .filter((e) => words.some((w) => e.text.toLowerCase().includes(w)))
          .reverse()
          .slice(0, 60);
        box.replaceChildren(
          h('h2', {}, 'History'),
          h('p', { class: 'muted small' }, 'What the bot has noted about this module since it started.'),
          mine.length
            ? h(
                'div',
                { class: 'list' },
                mine.map((e) =>
                  h(
                    'div',
                    { class: 'case' },
                    h(
                      'div',
                      { class: 'text' },
                      h('p', { class: e.kind === 'error' ? 'bad' : '' }, e.text),
                      h('p', { class: 'muted small' }, new Date(e.at).toLocaleString()),
                    ),
                  ),
                ),
              )
            : h('p', { class: 'muted' }, 'Nothing recorded for this module yet.'),
        );
      },
      (e) => box.replaceChildren(h('h2', {}, 'History'), h('p', { class: 'muted' }, e.message || String(e))),
    );
    return box;
  }
  /** A picture chosen on this computer, as text the program can carry: { name, data }. */
  function readPicture(file) {
    return new Promise((ok, no) => {
      if (!file) return no(new Error('Pick a picture first.'));
      if (file.size > 8 * 1024 * 1024) return no(new Error('That picture is too big. Use one under 8 MB.'));
      const r = new FileReader();
      r.onload = () => ok({ name: file.name, data: String(r.result) });
      r.onerror = () => no(new Error('That picture could not be read.'));
      r.readAsDataURL(file);
    });
  }
  /** A button that opens the computer's file picker and hands back the chosen picture. */
  function pictureButton(label, onPicked) {
    const input = h('input', {
      type: 'file',
      accept: 'image/png,image/jpeg,image/gif,image/webp',
      class: 'hidden-file',
      'aria-label': label,
      onchange: async () => {
        const file = input.files && input.files[0];
        input.value = '';
        if (!file) return;
        try {
          await onPicked(await readPicture(file));
        } catch (e) {
          toast(e.message || String(e), true);
        }
      },
    });
    return [input, h('button', { class: 'btn quiet', type: 'button', onclick: () => input.click() }, label)];
  }
  /** Welcome module: design the welcome and goodbye messages, with a live preview drawn the way Discord will get it. */
  const THEME_CHOICES = [
    ['dark', 'Dark'],
    ['light', 'Light'],
    ['midnight', 'Midnight'],
    ['sunset', 'Sunset'],
    ['forest', 'Forest'],
    ['ocean', 'Ocean'],
    ['candy', 'Candy'],
  ];
  const HOLES = [
    ['{user}', 'Mention them'],
    ['{username}', 'Their name'],
    ['{server}', 'Server name'],
    ['{count}', 'Member number'],
  ];
  /** Discord shows **words** in bold; the preview does the same (and nothing else, so nothing can be injected). */
  function boldWords(text) {
    // names are sent with their formatting marks made plain (a backslash before them); the preview shows them plain
    return String(text)
      .split(/(?<!\\)\*\*/)
      .map((part) => part.replace(/\\([*_~`|\\>#])/g, '$1'))
      .map((part, i) => (i % 2 ? h('b', {}, part) : part));
  }
  function greetingPicturesCard(g, r) {
    const get = (key) => ((r && r.settings.find((d) => d.key === key)) || {}).value;
    const root = h('div', { class: 'card gdesign-card' });
    let kind = 'welcome';
    const build = async () => {
      const keys = {
        look: `${kind}Look`,
        message: `${kind}Message`,
        title: `${kind}CardTitle`,
        line: `${kind}CardLine`,
        accent: `${kind}CardAccent`,
        theme: `${kind}CardTheme`,
      };
      const v = {};
      for (const [f, key] of Object.entries(keys)) v[f] = get(key) ?? '';
      if (!v.look) v.look = 'plain';
      const moreKey = `${kind}MorePictures`;
      let more = [...(get(moreKey) || [])];
      let pics, gallery;
      try {
        [pics, gallery] = await Promise.all([
          call('images_view', { guild: g.id }),
          call('gallery_view', { guild: g.id }),
        ]);
      } catch (e) {
        root.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
        return;
      }
      const pic = pics[kind];
      const preview = h('div', { class: 'gpreview', 'aria-live': 'polite' });
      let timer = 0;
      const paint = async () => {
        let out;
        try {
          out = await call('greeting_preview', { guild: g.id, kind, tried: v });
        } catch (e) {
          preview.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
          return;
        }
        const img = out.image || (v.look === 'plain' && pic.has ? pic.preview : null);
        preview.replaceChildren(
          h(
            'div',
            { class: 'msgprev', 'aria-label': `How the ${kind} message will look` },
            h('b', {}, 'Good Boy ', h('span', { class: 'tagapp' }, 'APP')),
            h(
              'div',
              { class: 'msgtext' },
              out.text ? boldWords(out.text) : h('span', { class: 'muted' }, 'No message written yet'),
            ),
            img ? h('img', { class: 'picprev wide', src: img, alt: 'The picture, as it will be sent' }) : null,
          ),
          v.look === 'card' && !out.has_picture
            ? h(
                'p',
                { class: 'muted small' },
                'No background picture yet, so the card uses its color theme. Add one to make it yours.',
              )
            : null,
        );
      };
      const soon = () => {
        clearTimeout(timer);
        timer = setTimeout(paint, 250);
      };
      const field = (label, el, hint) =>
        h('div', { class: 'field' }, h('label', {}, label), el, hint ? h('span', { class: 'hint' }, hint) : null);
      const box = (f, max, area, ph) => {
        const el = area
          ? h('textarea', { rows: 3, maxlength: max, placeholder: ph || '' })
          : h('input', { type: 'text', maxlength: max, placeholder: ph || '' });
        el.value = v[f];
        el.addEventListener('input', () => {
          v[f] = el.value;
          soon();
        });
        return el;
      };
      const message = box('message', 1900, true);
      const holes = h(
        'div',
        { class: 'btns holes' },
        HOLES.map(([code, label]) =>
          h(
            'button',
            {
              class: 'btn quiet small',
              type: 'button',
              title: `Adds ${code}`,
              onclick: () => {
                const at = message.selectionStart ?? message.value.length;
                message.value = message.value.slice(0, at) + code + message.value.slice(message.selectionEnd ?? at);
                v.message = message.value;
                message.focus();
                message.setSelectionRange(at + code.length, at + code.length);
                soon();
              },
            },
            label,
          ),
        ),
      );
      const wheel = h('input', {
        type: 'color',
        class: 'colourwheel',
        value: /^#[0-9a-f]{6}$/i.test(v.accent) ? v.accent : '#6b93ff',
        'aria-label': 'Ring and bar color (picker)',
      });
      const code = h('input', {
        type: 'text',
        class: 'colourcode',
        maxlength: 7,
        value: v.accent,
        placeholder: '#rrggbb',
        spellcheck: 'false',
        'aria-label': 'Ring and bar color (code)',
      });
      wheel.addEventListener('input', () => {
        code.value = v.accent = wheel.value;
        soon();
      });
      code.addEventListener('input', () => {
        v.accent = code.value;
        if (/^#[0-9a-f]{6}$/i.test(code.value)) {
          wheel.value = code.value;
          soon();
        }
      });
      const theme = h(
        'select',
        {
          'aria-label': 'Colors behind your picture',
          onchange: (e) => {
            v.theme = e.target.value;
            soon();
          },
        },
        THEME_CHOICES.map(([id, label]) => h('option', { value: id, selected: id === v.theme }, label)),
      );
      const cardFields = h(
        'div',
        { class: 'stack', hidden: v.look !== 'card' },
        field('Big words', box('title', 120, false), 'You can use {username}, {server} and {count} here too.'),
        field('Smaller words', box('line', 160, false)),
        h(
          'div',
          { class: 'row2' },
          field('Ring and bar color', h('div', { class: 'colourrow' }, wheel, code)),
          field('Colors behind your picture', theme),
        ),
      );
      const look = h(
        'div',
        { class: 'seg', role: 'group', 'aria-label': 'Look' },
        [
          ['plain', 'Words'],
          ['card', 'Picture card'],
        ].map(([id, label]) =>
          h(
            'button',
            {
              type: 'button',
              'aria-pressed': String(v.look === id),
              onclick: (e) => {
                v.look = id;
                for (const b of e.currentTarget.parentNode.children)
                  b.setAttribute('aria-pressed', String(b === e.currentTarget));
                cardFields.hidden = id !== 'card';
                soon();
              },
            },
            label,
          ),
        ),
      );
      const reload = () => build();
      const picture = h(
        'div',
        { class: 'field' },
        h('label', {}, 'Upload a picture'),
        h(
          'p',
          { class: 'muted small' },
          v.look === 'card'
            ? 'Goes behind the card. PNG, JPG, GIF or WebP under 8 MB.'
            : 'Sent with the message. PNG, JPG, GIF or WebP under 8 MB. A moving GIF stays moving.',
        ),
        h(
          'div',
          { class: 'btns' },
          ...pictureButton(pic.has ? 'Change picture' : 'Choose a picture', async (f) => {
            await call('greeting_image_set', { guild: g.id, kind, name: f.name, data: f.data });
            toast('Picture saved.');
            reload();
          }),
          pic.has
            ? h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: async () => {
                    try {
                      await call('greeting_image_clear', { guild: g.id, kind });
                      toast('Picture removed.');
                      reload();
                    } catch (e) {
                      toast(e.message || String(e), true);
                    }
                  },
                },
                'Remove',
              )
            : null,
        ),
      );
      // more pictures: one of them (or the main one) is picked at random for each member
      const moreTiles = h('div', { class: 'pic-picks' });
      const drawMore = () =>
        moreTiles.replaceChildren(
          ...gallery.pictures.map((p) =>
            h(
              'button',
              {
                type: 'button',
                class: 'pic-pick',
                'aria-pressed': String(more.includes(p.id)),
                title: p.name,
                onclick: () => {
                  more = more.includes(p.id) ? more.filter((x) => x !== p.id) : [...more, p.id];
                  drawMore();
                },
              },
              p.preview ? h('img', { src: p.preview, alt: '' }) : null,
              h('span', {}, p.name),
            ),
          ),
          gallery.pictures.length ? null : h('p', { class: 'muted small' }, 'No pictures in the gallery yet.'),
        );
      drawMore();
      const morePictures = h(
        'div',
        { class: 'field' },
        h('label', {}, 'More pictures, picked at random'),
        h(
          'p',
          { class: 'muted small' },
          'Pick a few and each member gets one of them (or the picture above) at random, like the random messages.',
        ),
        moreTiles,
        h(
          'div',
          { class: 'btns' },
          ...pictureButton('Add a picture', async (f) => {
            const id = await call('gallery_add', { guild: g.id, name: f.name, data: f.data });
            gallery = await call('gallery_view', { guild: g.id });
            if (id && !more.includes(id)) more.push(id);
            drawMore();
            toast('Picture added. Press Save to use it.');
          }),
        ),
      );
      const save = h(
        'button',
        {
          class: 'btn',
          type: 'button',
          onclick: (e) =>
            busy(e.target, async () => {
              for (const [f, key] of Object.entries({ ...keys, more: moreKey })) {
                const value = f === 'more' ? more : v[f];
                const kept = await call('setting_set', { guild: g.id, module: 'member-management', key, value });
                const d = r.settings.find((x) => x.key === key);
                if (d) d.value = kept;
              }
              toast('Saved. New members get this.');
              await paint();
            }),
        },
        'Save',
      );
      const tabs = h(
        'div',
        { class: 'seg', role: 'tablist', 'aria-label': 'Which message' },
        [
          ['welcome', 'Welcome'],
          ['goodbye', 'Goodbye'],
        ].map(([id, label]) =>
          h(
            'button',
            {
              type: 'button',
              role: 'tab',
              'aria-selected': String(kind === id),
              onclick: () => {
                kind = id;
                build();
              },
            },
            label,
          ),
        ),
      );
      root.replaceChildren(
        h('div', { class: 'row' }, h('h2', {}, 'Welcome and goodbye designer'), tabs),
        h(
          'p',
          { class: 'muted' },
          kind === 'welcome'
            ? 'What new members get when they join. Change anything and the preview updates. Nothing changes for members until you press Save.'
            : 'What is posted when someone leaves. Change anything and the preview updates. Nothing changes until you press Save.',
        ),
        h(
          'div',
          { class: 'gdesign' },
          h(
            'div',
            { class: 'stack' },
            picture,
            morePictures,
            field('Look', look),
            field('Message', message, 'The words members read above the picture.'),
            holes,
            cardFields,
            h('div', { class: 'btns' }, save),
          ),
          h(
            'div',
            { class: 'stack' },
            h('b', {}, 'Preview'),
            h('p', { class: 'muted small' }, 'With a sample member called Alex.'),
            preview,
          ),
        ),
      );
      paint();
    };
    build();
    return root;
  }
  /** Eclipse ID module: what it does here, the two switches that matter, and how many people use it. */
  function eclipseCard(g, r) {
    const get = (key) => ((r && r.settings.find((d) => d.key === key)) || {}).value;
    const root = h('div', { class: 'card' }, h('p', { class: 'muted' }, 'Loading…'));
    (async () => {
      let v;
      try {
        v = await call('eclipse_view', { guild: g.id });
      } catch (e) {
        root.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
        return;
      }
      const sw = (key, label, hint) => {
        const input = h('input', {
          type: 'checkbox',
          class: 'toggle',
          role: 'switch',
          checked: !!get(key),
          'aria-label': label,
          onchange: async (e) => {
            try {
              const kept = await call('setting_set', {
                guild: g.id,
                module: 'eclipseid',
                key,
                value: e.target.checked,
              });
              const d = r.settings.find((x) => x.key === key);
              if (d) d.value = kept;
              toast('Saved');
            } catch (er) {
              e.target.checked = !e.target.checked;
              toast(er.message || String(er), true);
            }
          },
        });
        return h(
          'label',
          { class: 'setting inline' },
          h('span', {}, h('b', {}, label), h('br'), h('span', { class: 'muted small' }, hint)),
          input,
        );
      };
      const stat = (n, label) =>
        h('div', { class: 'stat' }, h('b', {}, Number(n).toLocaleString()), h('span', {}, label));
      root.replaceChildren(
        h('h2', {}, 'Eclipse ID'),
        h(
          'p',
          { class: 'muted' },
          'A gaming profile each member controls. It is one card per person, the same in every server that runs Good Boy, so members fill it in once. They choose who sees each part and which servers show it.',
        ),
        h(
          'div',
          { class: 'stats' },
          stat(v.cards, 'Cards made'),
          stat(v.here, 'People seen here'),
          stat(v.picked, 'With games picked up'),
        ),
        sw(
          'autoDetect',
          'Pick up what members play',
          'Reads the game a member is playing from their Discord status and adds it to their card as "picked up automatically", with the kind of device. Members can switch this off for themselves with /id auto, hide it, or erase it.',
        ),
        v.auto && !v.presence
          ? h(
              'p',
              { class: 'note' },
              'Discord is not sending statuses yet, so nothing can be picked up. Turn on "Presence Intent" on your application\'s Bot page in the Discord developer portal, then restart the bot. Servers with 100 or more members also need Discord to approve it.',
            )
          : null,
        sw(
          'robloxLookup',
          'Let /id roblox check a Roblox name',
          'Contacts Roblox to see that a username exists. It does not prove the account is theirs.',
        ),
        h('h3', {}, 'What members can do'),
        h(
          'ul',
          {},
          [
            ['/id edit', 'fill in their card'],
            ['/id privacy', 'choose who sees each part'],
            ['/id share', 'choose which servers show it'],
            ['/id auto', 'pick up games, or stop it and forget'],
            ['/id find', 'find members who play a game'],
            ['/id export and /id import', 'move the card to another Good Boy with a code'],
          ].map(([c, t]) => h('li', {}, h('code', {}, c), ' · ' + t)),
        ),
      );
    })();
    return root;
  }
  /** Critters module: the server's own characters, each with its picture. */
  function crittersCard(g) {
    const body = h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Loading…'));
    let v = null;
    const load = async () => {
      try {
        v = await call('critters_view', { guild: g.id });
      } catch (e) {
        body.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
        return;
      }
      paint();
    };
    const label = (list, id) => (list.find((x) => x[1] === id) || [id, id])[0];
    function form(c) {
      const editing = !!c;
      const name = h('input', { type: 'text', maxlength: 30, value: c ? c.name : '', 'aria-label': 'Name' });
      const type = h(
        'select',
        { 'aria-label': 'Type' },
        v.types.map(([l, val]) => h('option', { value: val, selected: c ? c.element === val : null }, l)),
      );
      const rarity = h(
        'select',
        { 'aria-label': 'Rarity' },
        v.rarities.map(([l, val]) => h('option', { value: val, selected: c ? c.rarity === val : null }, l)),
      );
      const num = (k, l, d) =>
        h(
          'label',
          { class: 'mini' },
          l,
          h('input', { type: 'number', min: 10, max: 200, value: c ? c[k] : d, 'aria-label': l }),
        );
      const stats = {
        hp: num('hp', 'Health', 50),
        atk: num('atk', 'Attack', 50),
        def: num('def', 'Defense', 50),
        spd: num('spd', 'Speed', 50),
      };
      let chosen = null,
        remove = false;
      const prev = h('div', { class: 'picprev small' });
      const link = h('input', {
        type: 'url',
        placeholder: 'Or paste a picture link (https://…)',
        value: c && c.picture && c.picture.kind === 'link' ? c.picture.link : '',
        'aria-label': 'Picture link',
      });
      const showPrev = () => {
        const src = chosen ? chosen.data : !remove && c && c.picture ? c.picture.preview : null;
        prev.replaceChildren(
          src ? h('img', { src, alt: 'Picture' }) : h('span', { class: 'muted small' }, 'No picture'),
        );
      };
      showPrev();
      const save = h(
        'button',
        {
          class: 'btn',
          type: 'button',
          onclick: () =>
            busy(save, async () => {
              const picture = chosen
                ? 'file'
                : link.value.trim() &&
                    !(c && c.picture && c.picture.kind === 'link' && link.value.trim() === c.picture.link)
                  ? 'link'
                  : remove
                    ? 'remove'
                    : link.value.trim()
                      ? 'keep'
                      : c && c.picture && c.picture.kind === 'link'
                        ? 'remove'
                        : 'keep';
              const n = (k) => Number(stats[k].querySelector('input').value) || 50;
              const said = await call('critter_save', {
                guild: g.id,
                editing: editing ? c.id : null,
                name: name.value,
                element: type.value,
                rarity: rarity.value,
                hp: n('hp'),
                atk: n('atk'),
                def: n('def'),
                spd: n('spd'),
                picture,
                link: link.value.trim(),
                file_name: chosen ? chosen.name : null,
                data: chosen ? chosen.data : null,
              });
              toast(String(said).replace(/\*\*/g, ''));
              await load();
            }),
        },
        editing ? 'Save changes' : 'Add character',
      );
      return h(
        'div',
        { class: 'card inner' },
        h('div', { class: 'field' }, h('label', {}, 'Name'), name),
        h(
          'div',
          { class: 'row2' },
          h('div', { class: 'field' }, h('label', {}, 'Type'), type),
          h('div', { class: 'field' }, h('label', {}, 'Rarity'), rarity),
        ),
        h('div', { class: 'row4' }, ...Object.values(stats)),
        h(
          'div',
          { class: 'field' },
          h('label', {}, 'Picture'),
          prev,
          h(
            'div',
            { class: 'btns' },
            ...pictureButton(chosen || (c && c.picture) ? 'Change picture' : 'Choose a picture', async (f) => {
              chosen = f;
              remove = false;
              showPrev();
            }),
            c && c.picture
              ? h(
                  'button',
                  {
                    class: 'btn quiet',
                    type: 'button',
                    onclick: () => {
                      chosen = null;
                      remove = true;
                      link.value = '';
                      showPrev();
                    },
                  },
                  'Remove picture',
                )
              : null,
          ),
          link,
        ),
        h(
          'div',
          { class: 'btns' },
          save,
          h('button', { class: 'btn quiet', type: 'button', onclick: () => paint() }, 'Cancel'),
        ),
      );
    }
    function paint() {
      const slot = h('div', { class: 'stack' });
      const add = h(
        'button',
        {
          class: 'btn',
          type: 'button',
          onclick: () => {
            slot.replaceChildren(form(null));
            add.hidden = true;
          },
        },
        'Add a character',
      );
      body.replaceChildren(
        v.characters.length
          ? h(
              'div',
              { class: 'list' },
              v.characters.map((c) =>
                h(
                  'div',
                  { class: 'case' },
                  c.picture
                    ? h('img', { class: 'thumb', src: c.picture.preview, alt: '' })
                    : h('div', { class: 'thumb none' }, '?'),
                  h(
                    'div',
                    { class: 'text' },
                    h('b', {}, c.name),
                    h(
                      'p',
                      { class: 'muted small' },
                      `${label(v.types, c.element)} · ${label(v.rarities, c.rarity)} · ❤️ ${c.hp} ⚔️ ${c.atk} 🛡️ ${c.def} 💨 ${c.spd}`,
                    ),
                  ),
                  h(
                    'div',
                    { class: 'btns' },
                    h(
                      'button',
                      {
                        class: 'btn quiet',
                        type: 'button',
                        onclick: () => {
                          slot.replaceChildren(form(c));
                          add.hidden = true;
                        },
                      },
                      'Edit',
                    ),
                    (() => {
                      const del = h(
                        'button',
                        {
                          class: 'btn danger',
                          type: 'button',
                          onclick: () =>
                            confirmInline(
                              del,
                              `Remove ${c.name}? Critters people already caught stay theirs.`,
                              'Remove',
                              async () => {
                                try {
                                  toast(
                                    String(await call('critter_remove', { guild: g.id, id: c.id })).replace(
                                      /\*\*/g,
                                      '',
                                    ),
                                  );
                                  await load();
                                } catch (e) {
                                  toast(e.message || String(e), true);
                                }
                              },
                            ),
                        },
                        'Remove',
                      );
                      return del;
                    })(),
                  ),
                ),
              ),
            )
          : h('p', { class: 'muted' }, 'No characters yet. Wild critters can only appear once you add some.'),
        slot,
        add,
      );
    }
    load();
    return h(
      'div',
      { class: 'card' },
      h('h2', {}, 'Characters'),
      h(
        'p',
        { class: 'muted' },
        'The characters that appear while people chat. Each can have a picture from your computer or a link.',
      ),
      body,
    );
  }
  /** Scrolls to a setting once its page has loaded and makes it glow for a moment. */
  function flashSetting(id) {
    let tries = 0;
    const look = () => {
      const row = document.getElementById(id)?.closest('.mstep, .setting');
      if (!row) return ++tries < 30 && setTimeout(look, 100);
      row.scrollIntoView({ behavior: motionNow() === 'less' ? 'auto' : 'smooth', block: 'center' });
      row.classList.add('flash');
      setTimeout(() => row.classList.remove('flash'), 2400);
    };
    setTimeout(look, 50);
  }
  // Ctrl+K (or Cmd+K) jumps to the search for modules and settings from anywhere
  document.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
      const nav = document.querySelector('button.nav[data-page="servers"]');
      if (!nav) return;
      e.preventDefault();
      S.open = null;
      nav.click();
      setTimeout(() => document.getElementById('modsearch')?.focus(), 80);
    }
  });
  // The few settings each module needs to get going, in the order to do them. Everything else is in Advanced settings.
  // A module not listed here shows its channels, roles and first switches as its steps.
  const ESSENTIALS = {
    community: ['levelUpChannel', 'levelUpStyle', 'rankCards', 'voiceXp', 'reactionXp', 'repEnabled'],
    moderation: ['logChannel', 'dmOnAction', 'raidProtection', 'antiNuke', 'hackedAction'],
    support: ['ticketCategory', 'staffRole', 'logChannel', 'askRating'],
    'member-management': ['welcomeChannel', 'goodbyeChannel', 'verificationRole', 'restoreRoles', 'birthdayChannel'],
    music: ['requestChannel', 'djRole', 'eq', 'autoplay', 'resumeAfterRestart'],
    economy: ['currencyName', 'currencyEmoji', 'dailyBase', 'robbing'],
    engagement: ['starboardChannel', 'suggestionChannel'],
    voice: ['naturalVoice', 'noMicChannel', 'readVoiceChat'],
    tempvoice: ['nameTemplate', 'defaultLimit'],
    stats: ['recapChannel', 'reviewChannel', 'inactiveDays'],
    deadchat: ['channel', 'role', 'quietMinutes'],
    altwatch: ['channel', 'threshold', 'action'],
    giveaways: ['bonusRole'],
    counting: ['oneAtATime', 'saveEvery'],
    reminders: ['timezoneOffset'],
  };
  function essentialKeys(m, r) {
    const shown = r.settings.filter((d) => !DESIGNER_ONLY.includes(`${m.id}.${d.key}`));
    if (ESSENTIALS[m.id]) return ESSENTIALS[m.id].filter((k) => shown.some((d) => d.key === k));
    const pick = shown.filter((d) => TAB_OF(d.kind) === 'setup');
    for (const d of shown) if (pick.length < 5 && TAB_OF(d.kind) === 'settings' && !pick.includes(d)) pick.push(d);
    return pick.slice(0, 6).map((d) => d.key);
  }
  const isDone = (d) =>
    d.kind === 'toggle' || d.kind === 'select' || d.kind === 'colour' || d.kind === 'number'
      ? true
      : Array.isArray(d.value)
        ? d.value.length > 0
        : d.value !== null && d.value !== undefined && String(d.value).trim() !== '';
  /** The Set up tab: numbered steps, each with its control, ticked off once filled in. */
  function setupSteps(g, m, r) {
    const keys = essentialKeys(m, r);
    const steps = keys.map((k) => r.settings.find((d) => d.key === k)).filter(Boolean);
    const count = h('span', { class: 'stepcount' });
    const bar = h('i');
    const items = steps.map((d, i) => {
      const row = settingRow(g.id, m.id, d, r);
      if (!row) return null;
      const li = h(
        'li',
        { class: 'mstep' + (isDone(d) ? ' done' : '') },
        h('span', { class: 'stepnum', 'aria-hidden': 'true' }, String(i + 1)),
        h('div', { class: 'stepbody' }, row),
      );
      // a step ticks itself off as soon as it is saved
      row.addEventListener('change', () =>
        setTimeout(() => {
          li.classList.toggle('done', isDone(d));
          tally();
        }, 600),
      );
      return li;
    });
    function tally() {
      const done = steps.filter(isDone).length;
      count.textContent = steps.length ? `${done} of ${steps.length} done` : '';
      bar.style.width = steps.length ? `${Math.round((done / steps.length) * 100)}%` : '0';
    }
    tally();
    const advanced = r.settings.length - steps.length;
    return h(
      'div',
      { class: 'card setupcard' },
      h(
        'div',
        { class: 'setuphead' },
        h(
          'div',
          {},
          h('h2', {}, `Get ${m.name} going`),
          h('p', { class: 'muted' }, 'Just these. Everything else already works.'),
        ),
        count,
      ),
      h('div', { class: 'stepbar', 'aria-hidden': 'true' }, bar),
      steps.length
        ? h('ol', { class: 'msteps' }, items.filter(Boolean))
        : h('p', { class: 'muted' }, `${m.name} works as soon as it is on. Nothing to set up.`),
      advanced > 0
        ? h(
            'button',
            {
              type: 'button',
              class: 'btn quiet advlink',
              onclick: () => {
                S.modTab = 'advanced';
                draw();
              },
            },
            `Advanced settings (${advanced}) ›`,
          )
        : null,
    );
  }
  /** The Advanced settings tab: every other setting, in tidy groups, with a box to find one. */
  function advancedCard(g, m, r) {
    const keys = new Set(essentialKeys(m, r));
    // settings that a card on the Set up tab already shows (the welcome designer, the Eclipse ID card) stay there
    const inCard = (d) =>
      (m.id === 'member-management' && /^(welcome|goodbye)(Look|Message|Image|Card[A-Za-z]*)$/.test(d.key)) ||
      (m.id === 'eclipseid' && /^(autoDetect|robloxLookup)$/.test(d.key));
    const rest = r.settings.filter((d) => !keys.has(d.key) && !inCard(d));
    const holder = h('div', { class: 'advgroups' });
    const find = h('input', {
      type: 'search',
      placeholder: `Find a ${m.name} setting`,
      'aria-label': `Find a ${m.name} setting`,
      value: S.advq || '',
      oninput: (e) => {
        S.advq = e.target.value;
        paint();
      },
    });
    function paint() {
      const q = (S.advq || '').toLowerCase().trim();
      const hit = (d) =>
        !q ||
        `${d.label} ${d.group || ''} ${(window.GBHelp || {})[`${m.id}.${d.key}`] || ''}`.toLowerCase().includes(q);
      const list = rest.filter(hit);
      if (q) for (const d of list) (S.groupOpen ??= {})[`${m.id}:${d.group || ''}`] = true;
      holder.replaceChildren(
        ...(list.length
          ? grouped(g.id, m.id, { ...r, settings: list })
          : [h('p', { class: 'muted' }, q ? 'No setting matches that. Try another word.' : 'No advanced settings.')]),
      );
    }
    paint();
    return h(
      'div',
      { class: 'card advcard' },
      h(
        'div',
        { class: 'advhead' },
        h(
          'div',
          {},
          h('h2', {}, 'Advanced settings'),
          h('p', { class: 'muted' }, 'Fine-tune how it works. The defaults are fine for most servers.'),
        ),
        h('label', { class: 'msearch' }, h('span', { 'aria-hidden': 'true' }, '🔍'), find),
      ),
      holder,
    );
  }
  function modulePage(g, m) {
    const body = h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Loading…'));
    const bar = h('div', { class: 'seg modtabs', role: 'tablist' });
    const head = h(
      'div',
      { class: 'card mhead' },
      h('span', { class: 'ticon big', 'data-cat': String(MOD_CAT[m.id] ?? 9), 'aria-hidden': 'true' }, modIcon(m.id)),
      h('div', { class: 'grow' }, h('h1', {}, m.name), h('p', { class: 'muted' }, m.about)),
      modStatus(m),
      moduleSwitch(g, m, () => draw()),
    );
    call('settings', { guild: g.id, module: m.id }).then(
      (r) => {
        const tabs = [
          ['setup', 'Set up'],
          ...(PANELS[m.id] ? [['panels', 'Panels']] : []),
          ['advanced', 'Advanced settings'],
          ['access', 'Where and who'],
          ['commands', m.commands.length ? 'Commands' : 'About'],
          ['history', 'History'],
        ].filter(([k]) => k !== 'advanced' || r.settings.length > essentialKeys(m, r).length);
        S.modTab = tabs.some(([k]) => k === S.modTab) ? S.modTab : tabs[0][0];
        bar.replaceChildren(
          ...tabs.map(([k, l]) =>
            h(
              'button',
              {
                type: 'button',
                role: 'tab',
                'aria-selected': String(S.modTab === k),
                onclick: (e) => {
                  S.modTab = k;
                  for (const b of bar.children) b.setAttribute('aria-selected', String(b === e.currentTarget));
                  tab();
                },
              },
              l,
            ),
          ),
        );
        function tab() {
          if (S.modTab === 'panels') {
            body.replaceChildren(panelCard(g, m, r));
            return;
          }
          if (S.modTab === 'access') {
            body.replaceChildren(whereCard(g, m, r), ...((r.permissions || []).length ? [whoCard(g, m, r)] : []));
            return;
          }
          if (S.modTab === 'advanced') {
            body.replaceChildren(advancedCard(g, m, r));
            return;
          }
          if (S.modTab === 'history') {
            body.replaceChildren(historyCard(g, m));
            return;
          }
          if (S.modTab === 'commands') {
            body.replaceChildren(
              h(
                'div',
                { class: 'card' },
                m.commands.length
                  ? m.commands.map((c) =>
                      h(
                        'div',
                        { class: 'cmdrow' },
                        h('code', {}, c.path || `/${c.name}`),
                        h(
                          'div',
                          {},
                          h('div', {}, c.about),
                          c.subs.length ? h('div', { class: 'muted small' }, c.subs.join(' · ')) : null,
                        ),
                      ),
                    )
                  : h('p', { class: 'muted' }, 'This module has no commands of its own.'),
              ),
            );
            return;
          }
          body.replaceChildren(
            setupSteps(g, m, r),
            ...(m.id === 'member-management' ? [greetingPicturesCard(g, r)] : []),
            ...(m.id === 'critters' ? [crittersCard(g)] : []),
            ...(m.id === 'eclipseid' ? [eclipseCard(g, r)] : []),
            ...(m.id === 'economy' ? [resetZone(g)] : []),
          );
        }
        tab();
      },
      (e) => body.replaceChildren(h('p', { class: 'msg bad' }, e.message)),
    );
    return [
      h(
        'button',
        {
          type: 'button',
          class: 'btn quiet back',
          onclick: () => {
            S.open = null;
            draw();
          },
        },
        '‹ All modules',
      ),
      head,
      m.on
        ? null
        : h(
            'div',
            { class: 'card note' },
            `${m.name} is off. You can change its settings now; they apply when you turn it on.`,
          ),
      bar,
      body,
    ].filter(Boolean);
  }
  function secretCard({
    title,
    about,
    saved,
    add,
    replace,
    placeholder,
    kind,
    onSave,
    onTest,
    onForget,
    forgetAsk,
    steps,
  }) {
    const slot = h('div', { class: 'stack', hidden: true });
    const openForm = () => {
      const input = h('input', {
        type: 'password',
        id: `in-${kind}`,
        autocomplete: 'off',
        spellcheck: 'false',
        placeholder,
      });
      slot.replaceChildren(
        h('div', { class: 'field' }, h('label', { for: `in-${kind}` }, saved ? `New ${kind}` : title), input),
        h(
          'div',
          { class: 'btns' },
          h(
            'button',
            {
              class: 'btn',
              type: 'button',
              onclick: (e) =>
                busy(e.target, async () => {
                  await onSave(input.value);
                  input.value = '';
                  await refresh();
                  draw();
                }),
            },
            kind === 'token' ? 'Check and save' : 'Save',
          ),
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: () => {
                input.value = '';
                slot.hidden = true;
              },
            },
            'Cancel',
          ),
        ),
      );
      slot.hidden = false;
      input.focus();
    };
    const forget = h(
      'button',
      {
        class: 'btn danger',
        type: 'button',
        onclick: () =>
          confirmInline(forget, forgetAsk, 'Remove', async () => {
            await onForget();
            await refresh();
            draw();
          }),
      },
      `Remove ${kind}`,
    );
    return h(
      'div',
      { class: 'card' },
      h(
        'div',
        { class: 'row' },
        h('div', { class: 'text' }, h('h2', {}, title), h('p', { class: 'muted' }, about)),
        h('span', { class: saved ? 'pill good' : 'pill' }, saved ? 'Saved' : 'Not added'),
      ),
      h(
        'div',
        { class: 'btns' },
        h('button', { class: saved ? 'btn quiet' : 'btn', type: 'button', onclick: openForm }, saved ? replace : add),
        saved && onTest
          ? h(
              'button',
              { class: 'btn quiet', type: 'button', onclick: (e) => busy(e.target, onTest) },
              'Test connection',
            )
          : null,
        h(
          'button',
          {
            class: 'btn quiet',
            type: 'button',
            onclick: () => {
              S.topic = steps;
              go('help');
            },
          },
          'How to get it',
        ),
        saved ? forget : null,
      ),
      slot,
    );
  }
  /** The bots this app runs. Each is a whole bot of its own: its own name, picture, servers, data and licence. */
  function botsCard() {
    if (window.GB.web || !S.bots) return null;
    const label = h('input', {
      type: 'text',
      id: 'in-newbot',
      maxlength: 40,
      autocomplete: 'off',
      placeholder: 'What is it for? (for example: SMP server)',
    });
    const rows = S.bots.bots.map((b) => {
      const rename = h(
        'button',
        {
          class: 'btn quiet',
          type: 'button',
          onclick: () => {
            const box = h('input', {
              type: 'text',
              maxlength: 40,
              value: b.label,
              'aria-label': `Name for ${b.name} in this app`,
            });
            row.querySelector('.bot-tools').replaceChildren(
              box,
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.target, async () => {
                      S.bots = await call('bot_rename', { id: b.id, label: box.value });
                      draw();
                    }),
                },
                'Save',
              ),
            );
            box.focus();
          },
        },
        'Rename',
      );
      const remove = b.first ? null : h('button', { class: 'btn danger', type: 'button' }, 'Remove');
      remove &&
        remove.addEventListener('click', () =>
          confirmInline(
            remove,
            `Stop ${b.name} and take it out of this app? Its token is forgotten here and its data is kept in a folder. The bot itself stays on Discord.`,
            'Remove',
            async () => {
              const r = await call('bot_remove', { id: b.id });
              toast(`${b.name} was removed. Its data is kept in ${r.kept_in}`);
              await refresh();
              draw();
            },
          ),
        );
      const row = h(
        'div',
        { class: 'row bot-row' },
        h(
          'div',
          { class: 'text' },
          h('b', {}, h('span', { class: `dot ${PHASE_DOT[b.phase] || ''}`, 'aria-hidden': 'true' }), ' ', b.name),
          h(
            'p',
            { class: 'muted small' },
            !b.set_up
              ? 'Not set up yet'
              : b.phase === 'online'
                ? `Online in ${plural(b.servers, 'server', 'servers')}`
                : b.phase === 'starting'
                  ? 'Starting'
                  : b.phase === 'problem'
                    ? 'Needs attention'
                    : 'Stopped',
            b.label && b.label !== b.name ? ` · ${b.label}` : '',
          ),
        ),
        h(
          'div',
          { class: 'btns bot-tools' },
          b.showing
            ? h('span', { class: 'pill good' }, 'Showing')
            : h('button', { class: 'btn quiet', type: 'button', onclick: () => showBot(b.id) }, 'Show'),
          rename,
          remove,
        ),
      );
      return row;
    });
    const full = S.bots.bots.length >= S.bots.most;
    return h(
      'div',
      { class: 'card', id: 'your-bots' },
      h('h2', {}, 'Your bots'),
      h(
        'p',
        { class: 'muted' },
        "Run a separate bot for each server or community, each with its own name and picture, all from this app. Every bot needs its own application on Discord's developer page. The settings on this page belong to the bot you are showing.",
      ),
      h('div', { class: 'stack' }, rows),
      full
        ? h('p', { class: 'muted small' }, `This app runs up to ${S.bots.most} bots.`)
        : h(
            'div',
            { class: 'stack' },
            h(
              'div',
              { class: 'field' },
              h('label', { for: 'in-newbot' }, 'Add another bot'),
              label,
              h('span', { class: 'hint' }, "Next you paste the new bot's token, like the first time."),
            ),
            h(
              'div',
              { class: 'btns' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.target, async () => {
                      await call('bot_add', { label: label.value });
                      S.step = 0;
                      S.who = null;
                      S.setup = null;
                      await refresh();
                      draw();
                    }),
                },
                'Add a bot',
              ),
            ),
          ),
    );
  }
  /** Extra bots that only play music, so several channels can have music at once. */
  function musicBotsCard() {
    const list = h('div', { class: 'stack' }, h('p', { class: 'muted small' }, 'Loading…'));
    const input = h('input', {
      type: 'password',
      id: 'in-musicbot',
      autocomplete: 'off',
      spellcheck: 'false',
      placeholder: "Paste the new music bot's token here",
    });
    const load = async () => {
      try {
        const r = await call('helpers_list');
        if (!r.helpers.length) {
          list.replaceChildren(
            h(
              'p',
              { class: 'muted small' },
              'No extra music bots yet. Each one you add can play in its own voice channel at the same time.',
            ),
          );
          return;
        }
        list.replaceChildren(
          ...r.helpers.map((b) =>
            h(
              'div',
              { class: 'row' },
              h(
                'div',
                {},
                h('b', {}, b.name),
                b.problem
                  ? h('p', { class: 'msg bad small' }, b.problem)
                  : h('p', { class: 'muted small' }, 'Add it to a server with this link, then it joins by itself:'),
                b.invite
                  ? h(
                      'a',
                      { href: b.invite, target: '_blank', rel: 'noopener', class: 'small' },
                      'Add ' + b.name + ' to a server',
                    )
                  : null,
              ),
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: (e) =>
                    busy(e.target, async () => {
                      if (
                        !confirm(
                          'Remove ' + b.name + ' from Good Boy? It stays on Discord; only its token is forgotten here.',
                        )
                      )
                        return;
                      await call('helper_remove', { slot: b.slot });
                      toast('Removed.');
                      await load();
                    }),
                },
                'Remove',
              ),
            ),
          ),
        );
      } catch (e) {
        list.replaceChildren(h('p', { class: 'msg bad' }, e.message));
      }
    };
    load();
    return h(
      'div',
      { class: 'card' },
      h('h2', {}, 'Music bots'),
      h(
        'p',
        { class: 'muted' },
        "Make another bot on Discord's developer page (no special settings), paste its token here, then add it to your servers. With more music bots, each voice channel can have its own music at once. Members still use one set of music buttons: Good Boy sends a free music bot to whoever pressed.",
      ),
      h(
        'details',
        { class: 'guide-steps' },
        h('summary', {}, 'How to make a music bot (about 2 minutes)'),
        h(
          'ol',
          { class: 'small' },
          h(
            'li',
            {},
            'Open ',
            h(
              'a',
              { href: 'https://discord.com/developers/applications', target: '_blank', rel: 'noopener' },
              "Discord's developer page",
            ),
            ' and press New Application. Give it a name, like "Good Boy Music 2".',
          ),
          h('li', {}, 'Open Bot on the left, press Reset Token, and copy the token. Keep it secret, like a password.'),
          h('li', {}, 'Paste the token below and press Check and add.'),
          h(
            'li',
            {},
            'Press the "Add … to a server" link that appears and pick your server. That\'s it: it joins voice channels by itself when needed.',
          ),
        ),
      ),
      list,
      h('div', { class: 'field' }, h('label', { for: 'in-musicbot' }, "New music bot's token"), input),
      h(
        'div',
        { class: 'btns' },
        h(
          'button',
          {
            class: 'btn',
            type: 'button',
            onclick: (e) =>
              busy(e.target, async () => {
                const r = await call('helper_add', { token: input.value });
                input.value = '';
                toast(r.restarted ? `${r.name} added. Good Boy restarted so it can join.` : `${r.name} added.`);
                await load();
              }),
          },
          'Check and add',
        ),
      ),
    );
  }
  function pageSwitch() {
    const box = h('div', { class: 'stack big' });
    let st = null,
      checked = null;
    S.swOk = S.swOk || { stopped: false, token: false };
    async function load() {
      st = await call('v3_status');
      paint();
    }
    const step = (n, title, ...kids) => h('div', { class: 'card pad' }, h('h2', {}, `${n}. ${title}`), ...kids);
    const tile = (n, l) => h('div', { class: 'stat' }, h('b', {}, (n ?? 0).toLocaleString()), h('span', {}, l));
    function paint() {
      const tick = (key, label) =>
        h(
          'label',
          { class: 'chk' },
          h('input', {
            type: 'checkbox',
            checked: S.swOk[key],
            onchange: (e) => {
              S.swOk[key] = e.target.checked;
              paint();
            },
          }),
          ` ${label}`,
        );
      const ready = S.swOk.stopped && S.swOk.token && !st.running;
      let asked = false;
      box.replaceChildren(
        ...[
          h(
            'div',
            { class: 'stats' },
            tile(st.v3?.servers, 'Servers in version 3'),
            tile(st.v3?.records, 'Saved records in version 3'),
            tile(st.v4?.servers, 'Servers now'),
            tile(st.v4?.records, 'Saved records now'),
          ),
          h(
            'div',
            { class: 'card pad' },
            h('h2', {}, st.found ? 'Where the version 3 data is' : 'The version 3 data was not found'),
            st.found
              ? h('p', { class: 'muted small' }, st.folder)
              : h(
                  'p',
                  { class: 'muted' },
                  `Looked in ${st.looked_in || 'the usual place'}. If Good Boy version 3 keeps its data somewhere else, paste the folder that holds the file eclipse.db (it is usually called bot-data).`,
                ),
            (() => {
              const inp = h('input', {
                type: 'text',
                placeholder: 'C:\\Users\\you\\AppData\\Roaming\\Good Boy\\bot-data',
                spellcheck: 'false',
                style: { width: '100%' },
              });
              return h(
                'div',
                { class: 'field' },
                h('label', {}, st.found ? 'Use a different folder' : 'Folder with eclipse.db'),
                inp,
                h(
                  'div',
                  { class: 'row' },
                  h(
                    'button',
                    {
                      class: 'btn',
                      type: 'button',
                      onclick: (e) =>
                        busy(e.currentTarget, async () => {
                          st = await call('v3_folder_set', { path: inp.value });
                          toast('Found it.');
                          paint();
                        }),
                    },
                    'Use this folder',
                  ),
                ),
              );
            })(),
          ),
          step(
            1,
            'Copy your version 3 data',
            h(
              'p',
              { class: 'muted' },
              'This only reads the version 3 data; nothing there is changed, and Good Boy version 3 keeps working. Copy again any time to bring in what happened since. Whatever Good Boy has now is set aside in a dated folder, never deleted.',
            ),
            st.running ? h('p', { class: 'note warn' }, 'Good Boy is running. Stop it on Home first.') : null,
            h(
              'div',
              { class: 'row' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  disabled: !st.found || st.running,
                  onclick: (e) => {
                    const b = e.currentTarget;
                    if (st.v4 && b.dataset.sure !== '1') {
                      b.dataset.sure = '1';
                      b.textContent = 'Set my current copy aside and copy again?';
                      setTimeout(() => {
                        b.dataset.sure = '';
                        b.textContent = 'Copy my version 3 data again';
                      }, 6000);
                      return;
                    }
                    busy(b, async () => {
                      const r = await call('v3_recopy');
                      checked = null;
                      toast(r.kept ? `Copied. The previous copy is kept in ${r.kept}` : 'Copied.');
                      await load();
                    });
                  },
                },
                st.v4 ? 'Copy my version 3 data again' : 'Copy my version 3 data',
              ),
            ),
          ),
          step(
            2,
            'Check the copy',
            h(
              'p',
              { class: 'muted' },
              'Compares every table in version 3 with the copy. More rows in the copy is fine (new activity). Fewer or missing means something did not carry across.',
            ),
            h(
              'div',
              { class: 'row' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  disabled: !st.v4 || !st.found,
                  onclick: (e) =>
                    busy(e.currentTarget, async () => {
                      checked = await call('v3_check');
                      paint();
                    }),
                },
                'Check the copy',
              ),
            ),
            checked
              ? [
                  h(
                    'p',
                    { class: checked.problems || !checked.v3_ok || !checked.v4_ok ? 'msg bad' : 'msg good' },
                    !checked.v3_ok || !checked.v4_ok
                      ? 'One of the databases did not pass its own integrity check. Do not switch yet.'
                      : checked.problems
                        ? `${plural(checked.problems, 'table has', 'tables have')} fewer rows than Good Boy version 3 (listed below).`
                        : `Everything from version 3 is in the copy (${plural(checked.rows.length, 'table', 'tables')} checked).`,
                  ),
                  checked.rows.some((r) => r.state !== 'same')
                    ? h(
                        'div',
                        { class: 'list' },
                        checked.rows
                          .filter((r) => r.state !== 'same')
                          .map((r) =>
                            h(
                              'div',
                              { class: 'case' },
                              h(
                                'div',
                                { class: 'text' },
                                h('b', {}, r.table),
                                h(
                                  'p',
                                  { class: 'muted small' },
                                  `Version 3: ${r.v3.toLocaleString()} · Now: ${r.v4 == null ? 'missing' : r.v4.toLocaleString()} · ${{ fewer: 'fewer in the copy', missing: 'not in the copy', more: 'more in the copy (new activity)' }[r.state]}`,
                                ),
                              ),
                            ),
                          ),
                      )
                    : null,
                ]
              : null,
          ),
          step(
            3,
            'Switch over',
            h(
              'p',
              { class: 'muted' },
              'Two programs must never run the same bot at once: members would get every answer twice. Tick both, then start.',
            ),
            tick('stopped', 'Good Boy version 3 is closed completely (not just minimised).'),
            tick('token', 'Settings has the token of the bot I want this Good Boy to run.'),
            h(
              'div',
              { class: 'row' },
              h(
                'button',
                {
                  class: 'btn',
                  type: 'button',
                  disabled: !ready,
                  onclick: (e) =>
                    busy(e.currentTarget, async () => {
                      await call('bot_start');
                      toast('Good Boy is starting. Watch Home for the green light.');
                      await refresh();
                      await load();
                    }),
                },
                st.running ? 'Good Boy is running' : 'Start Good Boy now',
              ),
            ),
          ),
          step(
            4,
            'Going back to version 3',
            h(
              'p',
              { class: 'muted' },
              'Stop Good Boy on Home, close this app, and open Good Boy version 3 again. Its data was never changed, so it carries on where it was. Anything members earned or did while this version was running stays in this copy and will not appear in version 3.',
            ),
          ),
        ].filter(Boolean),
      );
      void asked;
    }
    load().catch((e) => box.replaceChildren(h('div', { class: 'card note' }, e.message || String(e))));
    return [
      h(
        'div',
        { class: 'head' },
        h('h1', {}, 'From version 3'),
        h(
          'p',
          { class: 'muted' },
          'Try the new version on a copy of your data, check it, and switch when you are happy. You can always go back.',
        ),
      ),
      box,
    ];
  }

  // Check-up: what would stop the bot working, in plain words
  function pageCheckup() {
    const box = h('div', { class: 'stack big' });
    async function run(btn) {
      const r = await call('health');
      const dot = { good: 'on', warn: 'warn', bad: 'off' };
      box.replaceChildren(
        h(
          'div',
          { class: r.bad ? 'card note warn' : 'card note' },
          r.bad
            ? `${plural(r.bad, 'thing needs', 'things need')} fixing before the bot will work properly.`
            : r.warn
              ? `Nothing is broken. ${plural(r.warn, 'thing is', 'things are')} worth a look.`
              : 'Everything looks fine.',
        ),
        h(
          'div',
          { class: 'card' },
          h(
            'div',
            { class: 'list' },
            r.checks.map((c) =>
              h(
                'div',
                { class: 'case' },
                h('span', { class: `dot ${dot[c.level] || ''}`, style: { flex: '0 0 auto' } }),
                h('div', { class: 'text' }, h('b', {}, c.title), h('p', { class: 'muted small' }, c.detail)),
              ),
            ),
          ),
        ),
      );
    }
    const go = h(
      'button',
      { class: 'btn', type: 'button', onclick: (e) => busy(e.currentTarget, () => run(e.currentTarget)) },
      'Run the check-up',
    );
    setTimeout(() => go.click(), 0);
    return [
      h(
        'div',
        { class: 'head' },
        h('h1', {}, 'Check-up'),
        h(
          'p',
          { class: 'muted' },
          "Looks at the token, the connection, your data, each server's modules and the permissions the bot has there. Press it again after you change something.",
        ),
      ),
      go,
      box,
    ];
  }

  // Phone and web: the same dashboard in a browser and as an app on iPhone and Android
  /** The licence (the same keys Good Boy version 3 uses): who it is for, what it unlocks, paste or remove one. */
  /** The bot's name, picture, banner and description on Discord. Free: the Good Boy look, kept in place. Licence: your own. */
  function brandCard() {
    const slot = h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Looking at your bot…'));
    const card = h('div', { class: 'card' }, h('h2', {}, 'Bot name, picture and banner'), slot);
    const WORDS = {
      avatar: 'profile picture',
      banner: 'banner',
      name: 'name',
      icon: 'app icon',
      description: 'description',
    };
    const read = (input) =>
      new Promise((resolve, reject) => {
        const f = input.files && input.files[0];
        if (!f) return resolve(undefined);
        if (f.size > 8 * 1024 * 1024) return reject(new Error('That picture is too big. Discord takes up to 8 MB.'));
        const r = new FileReader();
        r.onload = () => resolve(String(r.result).split(',')[1] || '');
        r.onerror = () => reject(new Error('That picture could not be read.'));
        r.readAsDataURL(f);
      });
    (async () => {
      let st;
      try {
        st = await call('brand_status');
      } catch (e) {
        slot.replaceChildren(h('p', { class: 'muted' }, e.message || String(e)));
        return;
      }
      const say = (r) => {
        const bad = Object.entries(r.problems || {});
        toast(
          bad.length
            ? bad.map(([k, v]) => `${WORDS[k] || k}: ${v}`).join(' ')
            : r.changed.length
              ? `Put on: ${r.changed.map((k) => WORDS[k] || k).join(', ')}. Discord can take a minute to show it.`
              : 'Everything is already in place.',
          bad.length > 0,
        );
      };
      const newest = h(
        'button',
        {
          class: 'btn quiet',
          type: 'button',
          onclick: (e) =>
            busy(e.target, async () => {
              say(await call('brand_keep', { newest: true }));
              await refresh();
              draw();
            }),
        },
        'Use the newest Good Boy picture and banner',
      );
      if (!st.licensed) {
        slot.replaceChildren(
          h(
            'p',
            {},
            st.done
              ? 'Your bot wears the Good Boy look.'
              : `Not in place yet: ${st.missing.map((k) => WORDS[k] || k).join(', ')}. Good Boy puts it back by itself in the background.`,
          ),
          h(
            'p',
            { class: 'muted small' },
            'A license lets you use your own name, picture, banner and description instead.',
          ),
          h(
            'div',
            { class: 'btns' },
            h(
              'button',
              {
                class: 'btn quiet',
                type: 'button',
                onclick: (e) =>
                  busy(e.target, async () => {
                    say(await call('brand_keep', {}));
                    await refresh();
                    draw();
                  }),
              },
              'Check and put back now',
            ),
            h(
              'button',
              {
                class: 'btn quiet',
                type: 'button',
                onclick: (e) =>
                  busy(e.target, async () => {
                    say(await call('brand_keep', { force: true }));
                  }),
              },
              'Set everything again',
            ),
            newest,
          ),
        );
        return;
      }
      const name = h('input', {
        type: 'text',
        id: 'brandname',
        maxlength: 32,
        value: st.name || '',
        'aria-label': 'Bot name',
      });
      const about = h(
        'textarea',
        { id: 'branddesc', rows: 4, maxlength: 400, 'aria-label': 'Description' },
        (st.description || '').replace(/\n*Good Boy v\S+ · Basic Ghost Labs\s*$/, ''),
      );
      const pic = h('input', {
        type: 'file',
        id: 'brandpic',
        accept: 'image/png,image/jpeg,image/gif',
        'aria-label': 'Profile picture',
      });
      const ban = h('input', {
        type: 'file',
        id: 'brandban',
        accept: 'image/png,image/jpeg,image/gif',
        'aria-label': 'Banner',
      });
      slot.replaceChildren(
        h(
          'p',
          { class: 'muted' },
          'Your license lets you choose how your bot looks on Discord. Leave a picture empty to keep the one it has. A short "Good Boy" credit line stays at the end of the description.',
        ),
        h('div', { class: 'field' }, h('label', { for: 'brandname' }, 'Name (2 to 32 characters)'), name),
        h('div', { class: 'field' }, h('label', { for: 'brandpic' }, 'Profile picture (PNG, JPG or GIF)'), pic),
        h('div', { class: 'field' }, h('label', { for: 'brandban' }, 'Banner (about 680 × 240)'), ban),
        h('div', { class: 'field' }, h('label', { for: 'branddesc' }, 'Description'), about),
        h(
          'div',
          { class: 'btns' },
          h(
            'button',
            {
              class: 'btn',
              type: 'button',
              onclick: (e) =>
                busy(e.target, async () => {
                  try {
                    await call('brand_custom', {
                      name: name.value,
                      description: about.value,
                      image: await read(pic),
                      banner: await read(ban),
                    });
                    toast('Saved. Discord can take a minute to show it.');
                    pic.value = '';
                    ban.value = '';
                  } catch (er) {
                    toast(er.message || String(er), true);
                  }
                }),
            },
            'Save',
          ),
          newest,
        ),
        h(
          'p',
          { class: 'muted small' },
          'Want the Good Boy art back? The last button puts the newest Good Boy picture, banner and app icon on your bot. Your name and description stay.',
        ),
      );
    })();
    return card;
  }
  function licenceCard() {
    const l = S.o.licence || { has_key: false };
    const box = h('input', {
      type: 'text',
      id: 'licencekey',
      placeholder: 'Paste your license key (GB1.…)',
      'aria-label': 'License key',
      autocomplete: 'off',
      spellcheck: 'false',
    });
    const save = async (key, msg) => {
      try {
        await call('licence_set', { key });
        await refresh();
        draw();
        toast(msg);
      } catch (e) {
        toast(e.message, true);
      }
    };
    const ends = l.ends ? new Date(l.ends).toLocaleDateString() : 'never';
    const status = !l.has_key
      ? h(
          'p',
          { class: 'muted' },
          'No license. Everything works; a license adds your own name, picture and banner for the bot.',
        )
      : l.ok
        ? h(
            'p',
            {},
            h('b', {}, 'License active'),
            l.to ? ` for ${l.to}` : '',
            ` · Ends ${ends} · Unlocks ${l.features.map((f) => ({ whitelabel: 'your own bot name and pictures', supporter: 'supporter perks' })[f] ?? f).join(', ') || 'nothing'}`,
          )
        : h('p', { class: 'warn' }, l.error || 'This license does not work.');
    return h(
      'div',
      { class: 'card' },
      h('h2', {}, 'License'),
      status,
      h(
        'p',
        { class: 'muted small' },
        'A license from version 3 carries over by itself because the bot and its token stay the same.',
      ),
      h(
        'div',
        { class: 'btns' },
        box,
        h(
          'button',
          { class: 'btn', type: 'button', onclick: (e) => busy(e.target, () => save(box.value, 'License saved.')) },
          'Save',
        ),
        ...(l.has_key
          ? [
              h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  onclick: (e) => busy(e.target, () => save('', 'License removed.')),
                },
                'Remove',
              ),
            ]
          : []),
        h(
          'button',
          {
            class: 'btn quiet',
            type: 'button',
            onclick: (e) =>
              busy(e.target, async () => {
                try {
                  await call('licence_refresh');
                  await refresh();
                  draw();
                  toast('Checked for a new key and for canceled licenses.');
                } catch (err) {
                  toast(err.message, true);
                }
              }),
          },
          'Check now',
        ),
      ),
    );
  }

  /** Can people sign in? Checked with Discord when Settings opens (and on demand), so a wrong client secret or a missing
   *  redirect shows up here, with what to do, instead of as an error on someone's phone. */
  function signinBox(p) {
    const box = h('div', { class: 'signin-check', 'aria-live': 'polite' });
    const paint = (r) => {
      if (!r) {
        box.replaceChildren(h('p', { class: 'msg' }, 'Checking sign-in with Discord…'));
        return;
      }
      const again = h(
        'button',
        {
          class: 'btn quiet small',
          type: 'button',
          onclick: () => {
            S.signin = null;
            run();
          },
        },
        'Check again',
      );
      if (r.failed) {
        box.replaceChildren(h('p', { class: 'msg' }, 'Sign-in could not be checked right now.'), again);
        return;
      }
      if (r.ok) {
        box.replaceChildren(
          h('p', { class: 'msg good' }, `Sign in with Discord is set up. Discord sends people back to ${r.redirect}.`),
          again,
        );
        return;
      }
      box.replaceChildren(
        h(
          'div',
          { class: 'msg bad' },
          h(
            'b',
            {},
            r.unsure && !r.problems.length ? 'Discord could not be asked right now.' : 'People cannot sign in yet:',
          ),
          h(
            'ul',
            { class: 'howto' },
            r.problems.map((x) => h('li', {}, x.text)),
          ),
        ),
        again,
      );
    };
    const run = async () => {
      paint(null);
      try {
        S.signin = { at: Date.now(), r: await call('signin_check') };
      } catch {
        S.signin = { at: Date.now(), r: { failed: true } };
      }
      if (box.isConnected) paint(S.signin.r);
    };
    if (!p.web_on) return null;
    if (S.signin && Date.now() - S.signin.at < 120000) paint(S.signin.r);
    else run();
    return box;
  }

  function webCard() {
    const o = S.o,
      w = o.web_status || {},
      p = o.prefs,
      relay = !!w.relay;
    const save = async (patch, msg) => {
      try {
        await call('prefs_set', { patch });
        await refresh();
        draw();
        if (msg) toast(msg);
      } catch (e) {
        toast(e.message, true);
      }
    };
    const addr = h('input', {
      type: 'text',
      id: 'webaddr',
      value: p.web_address || '',
      placeholder: 'https://dash.example.com',
      spellcheck: 'false',
      autocomplete: 'off',
    });
    const port = h('input', { type: 'number', id: 'webport', min: 1024, max: 65535, value: p.web_port || 47890 });
    const seg = (value, label) =>
      h(
        'button',
        {
          class: 'seg',
          type: 'button',
          'aria-pressed': String(relay === (value === 'relay')),
          onclick: () =>
            save(
              { web_link: value },
              value === 'relay' ? 'Phones now connect through Basic Ghost Labs.' : 'Phones now use your own link.',
            ),
        },
        label,
      );
    const status = !w.on
      ? h('p', { class: 'muted small' }, 'Switched off.')
      : w.error
        ? h('p', { class: 'msg bad' }, w.error)
        : relay
          ? w.link === 'online'
            ? h(
                'p',
                { class: 'msg good' },
                'Ready. Open ',
                h('a', { href: w.address, target: '_blank', rel: 'noopener' }, w.address),
                ' on your phone, or press Manage on the Good Boy hub (basicghostlabs.com/goodboy/dashboard).',
              )
            : h('p', { class: 'msg' }, w.link_note || 'Connecting…')
          : h(
              'p',
              { class: w.running ? 'msg good' : 'msg' },
              w.running ? `Running at ${w.address} (port ${w.port}).` : 'Starting…',
            );
    return h(
      'div',
      { class: 'card' },
      h('h2', {}, 'Phone and web'),
      h(
        'p',
        { class: 'muted' },
        'Opens this same dashboard in a browser and as an app on iPhone and Android. People sign in with Discord: you, and anyone with Manage Server in a server the bot is in (they only see their own servers).',
      ),
      h(
        'div',
        { class: 'list' },
        h(
          'div',
          {},
          h('label', { for: 'webon' }, 'Switch the web app on'),
          h('input', {
            type: 'checkbox',
            class: 'toggle',
            role: 'switch',
            id: 'webon',
            checked: p.web_on ? true : null,
            onchange: (e) => save({ web_on: e.target.checked }, e.target.checked ? 'Switched on.' : 'Switched off.'),
          }),
        ),
        h(
          'div',
          { class: 'field' },
          h('span', { class: 'label' }, 'How phones connect'),
          h(
            'div',
            { class: 'segs', role: 'group', 'aria-label': 'How phones connect' },
            seg('relay', 'Through Basic Ghost Labs (easiest)'),
            seg('own', 'My own link'),
          ),
          h(
            'span',
            { class: 'hint' },
            relay
              ? 'Nothing to set up: no Tailscale, no port forwarding, no Discord redirect. This computer calls out to Basic Ghost Labs, which only passes the dashboard along and keeps nothing.'
              : 'For a link you run yourself, such as Tailscale Funnel or Cloudflare Tunnel.',
          ),
        ),
        ...(relay
          ? []
          : [
              h(
                'div',
                { class: 'field' },
                h('label', { for: 'webaddr' }, 'The link people will open'),
                addr,
                h(
                  'span',
                  { class: 'hint' },
                  'The public https address that leads to this computer or web host, for example the one Tailscale Funnel or Cloudflare Tunnel gives you.',
                ),
              ),
              h('div', { class: 'field' }, h('label', { for: 'webport' }, 'Port on this computer'), port),
              h(
                'div',
                {},
                h('label', { for: 'weball' }, 'Listen to the whole network (turn on for a web host)'),
                h('input', {
                  type: 'checkbox',
                  class: 'toggle',
                  role: 'switch',
                  id: 'weball',
                  checked: p.web_all ? true : null,
                  onchange: (e) => save({ web_all: e.target.checked }),
                }),
              ),
              h(
                'div',
                { class: 'row' },
                h(
                  'button',
                  {
                    class: 'btn',
                    type: 'button',
                    onclick: (e) =>
                      busy(e.currentTarget, async () => {
                        await save({ web_address: addr.value, web_port: Number(port.value) }, 'Saved.');
                      }),
                  },
                  'Save',
                ),
              ),
            ]),
      ),
      status,
      relay ? null : signinBox(p),
      h(
        'details',
        { class: 'small' },
        h('summary', {}, relay ? 'How to use it' : 'How to set it up'),
        relay
          ? h(
              'ol',
              { class: 'howto' },
              h('li', {}, 'Switch the web app on (above). Keep this computer on and connected, like the bot itself.'),
              h(
                'li',
                {},
                'On your phone, open the link above, or sign in on the Good Boy hub and press Manage on your server.',
              ),
              h(
                'li',
                {},
                'iPhone: in Safari press Share, then Add to Home Screen. Android: in Chrome press the menu, then Install app (or Add to Home screen).',
              ),
            )
          : h(
              'ol',
              { class: 'howto' },
              h(
                'li',
                {},
                "Make a public https link that leads to this computer's port (above). With Tailscale Funnel: run  tailscale funnel " +
                  (p.web_port || 47890) +
                  '  and use the address it prints.',
              ),
              h(
                'li',
                {},
                'In the Discord Developer Portal open your bot, then OAuth2, and under Redirects add the link followed by /auth/callback (for example https://dash.example.com/auth/callback). Save.',
              ),
              h('li', {}, 'Make sure the client secret is saved above in Settings.'),
              h('li', {}, 'Open the link on your phone and sign in with Discord.'),
              h(
                'li',
                {},
                'iPhone: in Safari press Share, then Add to Home Screen. Android: in Chrome press the menu, then Install app (or Add to Home screen).',
              ),
            ),
      ),
    );
  }

  function pageBot() {
    const o = S.o;
    const seg = (value, label) =>
      h(
        'button',
        {
          class: 'seg',
          type: 'button',
          'aria-pressed': String(o.prefs.theme === value),
          onclick: async () => {
            try {
              await call('prefs_set', { patch: { theme: value } });
              await refresh();
              draw();
            } catch (e) {
              toast(e.message, true);
            }
          },
        },
        label,
      );
    return [
      h(
        'div',
        { class: 'head' },
        h(
          'h1',
          {},
          manyBots() ? `Settings for ${(S.bots.bots.find((b) => b.showing) || {}).name || 'this bot'}` : 'Settings',
        ),
        h(
          'p',
          { class: 'muted' },
          `Your bot's keys are kept in ${o.secret_store}. This app never shows them again once saved.`,
        ),
      ),
      botsCard(),
      secretCard({
        title: 'Bot token',
        kind: 'token',
        saved: o.token_saved,
        add: 'Add token',
        replace: 'Replace token',
        placeholder: 'Paste the token here',
        steps: o.token_saved ? 'reset' : 'token',
        about: "The bot's password. Good Boy needs it to connect to Discord.",
        onSave: async (token) => {
          const who = await call('token_save', { token });
          toast(
            who.restarted
              ? `Saved. ${who.name} restarted on the new token.`
              : `Saved. Discord recognizes it as ${who.name}.`,
          );
        },
        onTest: async () => {
          const who = await call('token_test', {});
          toast(`The saved token works. It belongs to ${who.name}.`);
        },
        onForget: async () => {
          await call('token_forget');
          toast('The token was removed and the bot was stopped.');
        },
        forgetAsk: 'This stops the bot. Your data stays.',
      }),
      secretCard({
        title: 'Client secret',
        kind: 'client secret',
        saved: o.secret_saved,
        add: 'Add client secret',
        replace: 'Replace client secret',
        placeholder: 'Paste the client secret here',
        steps: 'secret',
        about: 'Used for signing in with Discord on the phone and web dashboard. The bot runs without it.',
        onSave: async (secret) => {
          await call('secret_save', { secret });
          S.signin = null;
          toast('The client secret was saved.');
        },
        onForget: async () => {
          await call('secret_forget');
          toast('The client secret was removed.');
        },
        forgetAsk: 'Remove the saved client secret?',
      }),
      musicBotsCard(),
      licenceCard(),
      brandCard(),
      webCard(),
      h(
        'div',
        { class: 'card' },
        h('h2', {}, 'This app'),
        h(
          'div',
          { class: 'list' },
          h(
            'div',
            {},
            h('label', { for: 'autostart' }, 'Start the bot when this app opens'),
            h('input', {
              type: 'checkbox',
              class: 'toggle',
              role: 'switch',
              id: 'autostart',
              checked: o.prefs.start_with_app,
              onchange: async (e) => {
                try {
                  await call('prefs_set', { patch: { start_with_app: e.target.checked } });
                  await refresh();
                } catch (err) {
                  toast(err.message, true);
                }
              },
            }),
          ),
          h(
            'div',
            { class: 'setting' },
            h('label', { for: 'dismiss' }, 'Private messages go away'),
            h(
              'select',
              {
                id: 'dismiss',
                onchange: async (e) => {
                  try {
                    await call('prefs_set', { patch: { private_dismiss_seconds: Number(e.target.value) } });
                    await refresh();
                    toast('Saved');
                  } catch (err) {
                    toast(err.message, true);
                  }
                },
              },
              [
                [0, 'Never (they stay until Discord clears them)'],
                [60, 'After 1 minute of nobody touching them'],
                [120, 'After 2 minutes'],
                [180, 'After 3 minutes'],
                [300, 'After 5 minutes (the default)'],
                [600, 'After 10 minutes'],
              ].map(([v, l]) =>
                h('option', { value: v, selected: Number(o.prefs.private_dismiss_seconds ?? 180) === v }, l),
              ),
            ),
            h(
              'p',
              { class: 'muted small' },
              'Replies only the member can see (balance, forms, lists, game windows) are taken down after this long without anyone pressing anything on them. Pressing a button starts the wait again, and game windows have a Close button. Exports and transcripts stay.',
            ),
          ),
          h(
            'div',
            {},
            h(
              'span',
              { class: 'lbl' },
              'Animations',
              helpTip(
                'On: pages slide in, buttons bounce and paw prints trot across when you change page. Less: everything stays still. Your system\'s "reduce motion" choice is always followed.',
                'Animations',
              ),
            ),
            h(
              'div',
              { class: 'segs', role: 'group', 'aria-label': 'Animations' },
              ...[
                ['full', 'On'],
                ['less', 'Less'],
              ].map(([v, l]) =>
                h(
                  'button',
                  {
                    class: 'seg',
                    type: 'button',
                    'aria-pressed': String(motionNow() === v),
                    onclick: () => setMotion(v),
                  },
                  l,
                ),
              ),
            ),
          ),
        ),
      ),
      coloursCard(),
      h(
        'div',
        { class: 'card' },
        h('h2', {}, 'Your data'),
        h('p', { class: 'muted small path' }, o.data_folder),
        h(
          'div',
          { class: 'btns' },
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: (e) => busy(e.target, () => call('open', { what: 'data' })),
            },
            'Open folder',
          ),
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: (e) =>
                busy(e.target, async () => {
                  const d = new Date(),
                    p = (n) => String(n).padStart(2, '0');
                  const file = await call('backup_now', {
                    stamp: `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}`,
                  });
                  toast(`Backed up to ${file}`);
                }),
            },
            'Back up now',
          ),
          !window.GB.web
            ? h(
                'button',
                {
                  class: 'btn quiet',
                  type: 'button',
                  title: 'Use this if Good Boy shows old levels or coins instead of what Good Boy version 3 had',
                  onclick: (e) =>
                    confirmInline(
                      e.currentTarget,
                      'This puts the version 3 data here in place of what this app holds now. What is here now is kept in a dated folder, not deleted. The bot is stopped for a moment.',
                      'Copy it again',
                      async () => {
                        try {
                          await call('bot_stop');
                        } catch {
                          /* not running */
                        }
                        try {
                          const r = await call('v3_recopy');
                          toast(
                            r.kept
                              ? `Copied the version 3 data. The old data is kept in ${r.kept}`
                              : 'Copied the version 3 data.',
                          );
                        } catch (err) {
                          toast(err.message || String(err), true);
                        }
                        try {
                          await call('bot_start');
                        } catch {
                          /* the Home page says why */
                        }
                        await refresh();
                        draw();
                      },
                    ),
                },
                'Copy the version 3 data again',
              )
            : null,
          h(
            'button',
            {
              class: 'btn quiet',
              type: 'button',
              onclick: () => {
                S.topic = 'data';
                go('help');
              },
            },
            'About backups',
          ),
        ),
      ),
    ];
  }

  /** What changed in this version, from the change notes that come with the program. */
  /** Updates: what is installed, whether a newer Good Boy is out, and one button to install it. */
  function pageUpdates() {
    const box = h('div', { class: 'stack' });
    const mb = (n) => `${(n / 1048576).toFixed(0)} MB`;
    const paint = () => {
      const u = S.upd || {};
      const a = u.available;
      const can = !window.GB.web && u.can_install;
      const wentBack = S.wentBack || (u.rolled_back ? { ...u.rolled_back } : null);
      const bar =
        u.percent != null
          ? h(
              'div',
              {
                class: 'bar',
                role: 'progressbar',
                'aria-valuenow': String(u.percent),
                'aria-valuemin': '0',
                'aria-valuemax': '100',
              },
              h('i', { style: `width:${u.percent}%` }),
            )
          : null;
      const install = (e) =>
        busy(e.target, async () => {
          S.upd = { ...u, percent: 0 };
          paint();
          const t = setInterval(async () => {
            try {
              S.upd = await call('update_status');
              paint();
            } catch {
              /* closing */
            }
          }, 600);
          try {
            await call('update_install');
            toast('Updated. Good Boy is restarting.');
          } catch (err) {
            toast(err.message || String(err), true);
          } finally {
            clearInterval(t);
            try {
              S.upd = await call('update_status');
            } catch {
              /* closed */
            }
            paint();
          }
        });
      box.replaceChildren(
        h(
          'div',
          { class: 'card' },
          h('h2', {}, a ? `Good Boy ${a.version} is ready` : 'Good Boy is up to date'),
          h(
            'p',
            { class: 'muted' },
            a
              ? `You have ${u.current}. The update is ${mb(a.size)} at most (usually much less: only what changed is downloaded), is signed by Basic Ghost Labs and checked before it is used, and keeps your settings, data and token.`
              : `You have the newest version (${u.current}).`,
          ),
          a && a.notes
            ? h('details', {}, h('summary', {}, 'What is in it'), h('div', { class: 'notes' }, noteBlocks(a.notes)))
            : null,
          bar,
          h(
            'div',
            { class: 'btns' },
            a && can
              ? h(
                  'button',
                  { class: 'btn', type: 'button', disabled: u.percent != null, onclick: install },
                  'Update now',
                )
              : null,
            h(
              'button',
              {
                class: 'btn quiet',
                type: 'button',
                onclick: (e) =>
                  busy(e.target, async () => {
                    try {
                      S.upd = await call('update_check');
                    } catch (err) {
                      toast(err.message || String(err), true);
                    }
                    paint();
                  }),
              },
              'Check again',
            ),
          ),
          a && !can
            ? h(
                'p',
                { class: 'muted small' },
                window.GB.web
                  ? 'To update, open Good Boy on the computer that runs the bot and press Update now there.'
                  : 'This is a development build and does not update itself.',
              )
            : null,
          a && can
            ? h(
                'p',
                { class: 'muted small' },
                'The bot is stopped for a moment while it updates, and starts again by itself. If the new version does not start properly, the one you have now opens instead.',
              )
            : null,
        ),
        wentBack
          ? h(
              'div',
              { class: 'card' },
              h('h2', {}, `Back on ${wentBack.to}`),
              h(
                'p',
                { class: 'note warn' },
                `Good Boy ${wentBack.from} did not start properly on this computer, so the version before it opened instead. Your settings and data are as they were. ${wentBack.from} will not be installed again; a fixed version comes as a new update.`,
              ),
            )
          : null,
        can && u.previous && !a
          ? h(
              'div',
              { class: 'card' },
              h('h2', {}, 'Go back a version'),
              h(
                'p',
                { class: 'muted' },
                `If something is not right since the last update, you can go back to ${u.previous}. Good Boy restarts on it, keeps your settings and data, and skips this version from then on.`,
              ),
              h(
                'div',
                { class: 'btns' },
                h(
                  'button',
                  {
                    class: 'btn quiet',
                    type: 'button',
                    onclick: (e) =>
                      busy(e.target, async () => {
                        try {
                          await call('update_roll_back');
                          toast(`Going back to ${u.previous}. Good Boy is restarting.`);
                        } catch (err) {
                          toast(err.message || String(err), true);
                        }
                      }),
                  },
                  `Go back to ${u.previous}`,
                ),
              ),
            )
          : null,
        window.GB.web
          ? null
          : h(
              'div',
              { class: 'card' },
              h(
                'div',
                { class: 'row' },
                h(
                  'div',
                  {},
                  h('label', { for: 'autoupdate' }, 'Install updates by themselves'),
                  h(
                    'p',
                    { class: 'muted small' },
                    'The bot goes offline for a few seconds while the new version starts.',
                  ),
                ),
                h('input', {
                  type: 'checkbox',
                  class: 'toggle',
                  role: 'switch',
                  id: 'autoupdate',
                  checked: !S.o || !S.o.prefs || S.o.prefs.auto_update !== false,
                  onchange: async (e) => {
                    try {
                      await call('prefs_set', { patch: { auto_update: e.target.checked } });
                      await refresh();
                      paint();
                    } catch (err) {
                      toast(err.message, true);
                    }
                  },
                }),
              ),
            ),
        h('p', { class: 'muted small' }, 'Good Boy looks for updates a little after it opens, then every 30 minutes.'),
      );
    };
    paint();
    call('update_check').then(
      (r) => {
        S.upd = r;
        paint();
      },
      () => {
        /* the last answer stays */
      },
    );
    return [
      h(
        'div',
        { class: 'head' },
        h('h1', {}, 'Updates'),
        h('p', { class: 'muted' }, 'Keep Good Boy current without downloading anything.'),
      ),
      box,
    ];
  }
  // Release notes as page elements (never as HTML): paragraphs, headings, "- " lists, **bold** and `code`.
  // The version's own "# Good Boy x.y.z" title is left out, since the card already says which version it is.
  function noteInline(t) {
    return t
      .split(/(\*\*.+?\*\*|`[^`]+`)/)
      .filter(Boolean)
      .map((p) =>
        p.startsWith('**') && p.endsWith('**') && p.length > 4
          ? h('b', {}, noteInline(p.slice(2, -2)))
          : p.startsWith('`') && p.endsWith('`') && p.length > 2
            ? h('code', {}, p.slice(1, -1))
            : p,
      );
  }
  function noteBlocks(body) {
    const out = [];
    let list = null;
    // the short summary for the Discord news post sits between <!-- members --> and <!-- /members -->
    let summary = false;
    for (const raw of String(body || '').split('\n')) {
      const t = raw.trim();
      if (t.startsWith('<!--')) {
        if (/^<!--\s*members\s*-->$/.test(t)) summary = true;
        if (/^<!--\s*\/members\s*-->$/.test(t)) summary = false;
        continue;
      }
      if (summary) continue;
      if (!t) {
        list = null;
        continue;
      }
      if (/^[-*] /.test(t)) {
        if (!list) {
          list = h('ul', {});
          out.push(list);
        }
        list.append(h('li', {}, noteInline(t.slice(2))));
        continue;
      }
      list = null;
      const head = /^(#{1,4}) (.*)$/.exec(t);
      if (head && head[1].length === 1) continue;
      if (head) out.push(h('h3', { class: 'news-topic' }, noteInline(head[2])));
      else out.push(h('p', {}, noteInline(t)));
    }
    return out.length ? out : [h('p', { class: 'muted' }, 'No notes for this version.')];
  }
  // What's new. Each update's notes in CHANGELOG.md follow one layout (docs/WHATS-NEW-LAYOUT.md): capital-letter
  // sections of bullets with details under them. This page shows a banner, then each section as a colored card, with
  // FIXES folded away. Older notes, written as bold-title paragraphs, are read as one item per paragraph.
  const NEWS_HUES = ['#f5b83d', '#5aa9ff', '#62e0a8', '#c08bff', '#ff8a6b', '#5ce1e6', '#ffd54a'];
  /** One update's notes as parts: its name, tagline and color, and its sections of items. */
  function newsParts(body) {
    const p = { name: null, tagline: null, color: null, sections: [] };
    let sec = null,
      item = null,
      summary = false;
    const section = (title) => {
      sec = { title, items: [] };
      p.sections.push(sec);
      item = null;
    };
    for (const raw of String(body || '').split('\n')) {
      const t = raw.trim();
      const meta = /^<!--\s*(name|tagline|color):\s*(.+?)\s*-->$/i.exec(t);
      if (meta) {
        p[meta[1].toLowerCase()] = meta[2];
        continue;
      }
      if (t.startsWith('<!--')) {
        if (/^<!--\s*members\s*-->$/i.test(t)) summary = true;
        if (/^<!--\s*\/members\s*-->$/i.test(t)) summary = false;
        continue;
      }
      if (summary || !t) {
        if (!t && item && !/^\s*[-*] /.test(raw)) item = item.bullet ? item : null;
        continue;
      }
      const head = /^#{2,4} (.*)$/.exec(t);
      if (head) {
        section(head[1]);
        continue;
      }
      if (!sec) section(null);
      const pic = /^!\[([^\]]*)\]\(([^)\s]+)\)$/.exec(t);
      if (pic && item) {
        item.pic = { alt: pic[1], src: pic[2] };
        continue;
      }
      const sub = /^\s{2,}[-*] (.*)$/.exec(raw);
      if (sub && item) {
        item.subs.push(sub[1]);
        continue;
      }
      const bullet = /^[-*] (.*)$/.exec(t);
      if (bullet) {
        item = { text: bullet[1], subs: [], bullet: true };
        sec.items.push(item);
        continue;
      }
      // the old layout: a paragraph is one item; the lines after it belong to it
      if (item && !item.bullet && !t.startsWith('**')) item.text += ' ' + t;
      else {
        item = { text: t, subs: [], bullet: false };
        sec.items.push(item);
      }
    }
    p.sections = p.sections.filter((x) => x.items.length);
    return p;
  }
  const isFixes = (title) => /^(fixes|smaller fixes|bug fixes)$/i.test(title || '');
  const sectionName = (title) =>
    title && title === title.toUpperCase() ? title.charAt(0) + title.slice(1).toLowerCase() : title;
  function newsItem(it) {
    return h(
      'li',
      {},
      h('p', {}, noteInline(it.text.replace(/ -> /g, ' → '))),
      it.subs.length
        ? h(
            'ul',
            { class: 'nsubs' },
            it.subs.map((t) => h('li', {}, noteInline(t.replace(/ -> /g, ' → ')))),
          )
        : null,
      it.pic ? h('img', { class: 'npic', src: it.pic.src, alt: it.pic.alt, loading: 'lazy' }) : null,
    );
  }
  function newsSections(p, animate) {
    let hue = 0;
    return p.sections.map((sec, i) => {
      const list = h('ul', { class: 'nitems' }, sec.items.map(newsItem));
      if (isFixes(sec.title))
        return h(
          'details',
          { class: 'nfixes', style: `--i:${i}` },
          h('summary', {}, `Fixes (${sec.items.length})`),
          list,
        );
      return h(
        'section',
        { class: 'nsec' + (animate ? ' anim' : ''), style: `--i:${i};--h:${NEWS_HUES[hue++ % NEWS_HUES.length]}` },
        sec.title ? h('h3', { class: 'nsechead' }, sectionName(sec.title)) : null,
        list,
      );
    });
  }
  function pageWhatsNew() {
    const box = h('div', { class: 'stack big' }, h('p', { class: 'muted' }, 'Loading…'));
    call('whatsnew').then(
      (r) => {
        const [latest, ...older] = r.sections;
        if (!latest) return box.replaceChildren(h('p', { class: 'muted' }, 'No notes yet.'));
        const p = newsParts(latest.body);
        const count = (test) => p.sections.filter((x) => test(x.title)).reduce((a, x) => a + x.items.length, 0);
        const fixes = count(isFixes);
        const banner = h(
          'section',
          { class: 'nbanner', style: p.color ? `--nb:${p.color}` : null },
          h(
            'div',
            { class: 'nconfetti', 'aria-hidden': 'true' },
            Array.from({ length: 14 }, (_, k) => h('i', { style: `--k:${k}` })),
          ),
          h('span', { class: 'nver' }, `Version ${latest.title}`),
          h('h2', {}, p.name || `Good Boy ${latest.title}`),
          p.tagline ? h('p', {}, noteInline(p.tagline)) : null,
          h(
            'div',
            { class: 'nstats' },
            p.sections.filter((x) => x.title && !isFixes(x.title)).map((x) => h('span', {}, sectionName(x.title))),
            fixes ? h('span', {}, plural(fixes, 'fix', 'fixes')) : null,
          ),
        );
        box.replaceChildren(
          banner,
          h('div', { class: 'nsecs' }, newsSections(p, true)),
          older.length ? h('h2', { class: 'ntopic' }, 'Earlier updates') : null,
          ...older.map((s) => {
            const q = newsParts(s.body);
            const n = q.sections.reduce((a, x) => a + x.items.length, 0);
            return h(
              'details',
              { class: 'card nold' },
              h(
                'summary',
                {},
                h('b', {}, q.name ? `${s.title}: ${q.name}` : s.title),
                h('span', { class: 'muted small' }, plural(n, 'change', 'changes')),
              ),
              h('div', { class: 'nsecs' }, newsSections(q, false)),
            );
          }),
        );
      },
      (e) => box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e))),
    );
    return [
      h(
        'div',
        { class: 'head' },
        h('h1', {}, "What's new"),
        h(
          'p',
          { class: 'muted' },
          `You're on Good Boy ${(S.o && S.o.version) || ''}. Here's what came with each update.`,
        ),
      ),
      box,
    ];
  }
  /** The Commands guide: every command, its parts and what each box takes, written from the bot's own list. */
  function commandsGuide() {
    const box = h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Loading…'));
    const paint = (ref) => {
      const q = (S.cfind || '').trim().toLowerCase();
      const words = q.split(/\s+/).filter(Boolean);
      const hay = (c) =>
        JSON.stringify([
          c.name,
          c.path,
          c.about,
          c.note,
          c.subs.map((x) => [x.name, x.about]),
          c.options.map((o) => o.name),
        ]).toLowerCase();
      const opts = (list) =>
        list.length
          ? h(
              'ul',
              { class: 'cmdopts' },
              list.map((o) =>
                h(
                  'li',
                  {},
                  h('code', {}, o.name),
                  o.required ? '' : ' (optional)',
                  ' · ',
                  o.takes,
                  h('span', { class: 'muted' }, ' — ' + o.about),
                ),
              ),
            )
          : null;
      const card = (c) =>
        h(
          'details',
          { class: 'cmd', open: (words.length > 0 && ref.count < 8) || null },
          h(
            'summary',
            {},
            h('code', {}, c.path),
            ' ',
            h('span', { class: 'muted' }, c.about),
            c.staff ? h('span', { class: 'tag' }, 'Staff') : null,
          ),
          c.note ? h('p', {}, c.note) : null,
          opts(c.options),
          c.subs.length
            ? h(
                'div',
                {},
                h('b', {}, 'Parts'),
                h(
                  'ul',
                  { class: 'cmdsubs' },
                  c.subs.map((x) =>
                    h(
                      'li',
                      {},
                      h('code', {}, x.name),
                      ' · ',
                      x.about,
                      x.staff ? h('span', { class: 'tag' }, 'Staff') : null,
                      opts(x.options),
                    ),
                  ),
                ),
              )
            : null,
        );
      const sections = ref.modules
        .map((m) => ({
          m,
          list: m.commands.filter((c) => words.every((w) => hay(c).includes(w) || m.name.toLowerCase().includes(w))),
        }))
        .filter((x) => x.list.length);
      ref.count = sections.reduce((n, x) => n + x.list.length, 0);
      box.replaceChildren(
        h(
          'p',
          { class: 'muted small' },
          `${ref.count} ${ref.count === 1 ? 'command' : 'commands'}. In Discord, type /help command: and a name to see the same thing. Commands inside a group (like /server) are opened from the group's menu.`,
        ),
        ...(sections.length
          ? sections.map(({ m, list }) =>
              h(
                'div',
                { class: 'card' },
                h('h3', {}, m.name),
                h('p', { class: 'muted small' }, m.about),
                h('div', { class: 'stack' }, list.map(card)),
              ),
            )
          : [
              h(
                'div',
                { class: 'card empty' },
                h('h2', {}, 'Nothing matches that'),
                h('p', { class: 'muted' }, 'Try a command name or a word like "ban" or "picture".'),
              ),
            ]),
      );
    };
    const search = h('input', {
      type: 'search',
      id: 'cfind',
      value: S.cfind || '',
      placeholder: 'Find a command, e.g. ban, picture, music',
      'aria-label': 'Find a command',
    });
    (async () => {
      try {
        S.cref = S.cref || (await call('commands_guide'));
        paint(S.cref);
      } catch (e) {
        box.replaceChildren(h('p', { class: 'msg bad' }, e.message || String(e)));
      }
    })();
    search.addEventListener('input', () => {
      S.cfind = search.value;
      if (S.cref) paint(S.cref);
    });
    return [h('div', { class: 'field' }, search), box];
  }
  function pageHelp() {
    const guide = window.GBGuide;
    const textOf = (t) =>
      (t.title + ' ' + t.blocks.map((b) => (Array.isArray(b[1]) ? b[1].join(' ') : b[1])).join(' ')).toLowerCase();
    const q = S.find.trim().toLowerCase();
    const words = q.split(/\s+/);
    // topics whose title has the words come first
    const hits = q
      ? guide
          .filter((t) => words.every((w) => textOf(t).includes(w)))
          .sort(
            (a, b) =>
              words.filter((w) => b.title.toLowerCase().includes(w)).length -
              words.filter((w) => a.title.toLowerCase().includes(w)).length,
          )
      : guide;
    const topic = (!q && hits.find((t) => t.id === S.topic)) || hits.find((t) => t.id === S.picked) || hits[0];
    const block = (b) =>
      b[0] === 'p'
        ? h('p', {}, b[1])
        : b[0] === 'h'
          ? h('h3', {}, b[1])
          : b[0] === 'steps'
            ? h(
                'ol',
                {},
                b[1].map((x) => h('li', {}, x)),
              )
            : b[0] === 'list'
              ? h(
                  'ul',
                  {},
                  b[1].map((x) => h('li', {}, x)),
                )
              : b[0] === 'note'
                ? h('p', { class: 'note' }, b[1])
                : h('div', {}, h('button', { class: 'btn quiet', type: 'button', onclick: () => go(b[2]) }, b[1]));
    const search = h('input', {
      type: 'search',
      id: 'find',
      value: S.find,
      placeholder: 'Search the guide, e.g. reset token',
      'aria-label': 'Search the guide',
    });
    search.addEventListener('input', () => {
      S.find = search.value;
      S.picked = null;
      const at = search.selectionStart;
      draw();
      const again = document.getElementById('find');
      again.focus();
      again.setSelectionRange(at, at);
    });
    const tabs = h(
      'div',
      { class: 'seg', role: 'group', 'aria-label': 'Help section' },
      [
        ['guide', 'Guide'],
        ['commands', 'Commands'],
      ].map(([id, label]) =>
        h(
          'button',
          {
            type: 'button',
            'aria-pressed': String((S.helpTab || 'guide') === id),
            onclick: () => {
              S.helpTab = id;
              draw();
            },
          },
          label,
        ),
      ),
    );
    if (S.helpTab === 'commands')
      return [
        h(
          'div',
          { class: 'row' },
          h(
            'div',
            { class: 'head' },
            h('h1', {}, 'Help'),
            h('p', { class: 'muted' }, 'Every command, what its parts do and what each box takes.'),
          ),
          tabs,
        ),
        ...commandsGuide(),
      ];
    return [
      h(
        'div',
        { class: 'row' },
        h(
          'div',
          { class: 'head' },
          h('h1', {}, 'Help'),
          h('p', { class: 'muted' }, 'The guide to everything in this app.'),
          tabs,
        ),
        h(
          'div',
          { class: 'btns' },
          h('button', { class: 'btn quiet', type: 'button', onclick: () => window.GBTour.app(0) }, 'Show me around'),
          h(
            'button',
            { class: 'btn', type: 'button', onclick: () => window.GBTour.showcase(0) },
            'What can Good Boy do?',
          ),
        ),
      ),
      h('div', { class: 'field' }, search),
      topic
        ? h(
            'div',
            { class: 'guide' },
            h(
              'nav',
              { class: 'topics', 'aria-label': 'Guide topics' },
              hits.map((t) =>
                h(
                  'button',
                  {
                    type: 'button',
                    'aria-current': String(t.id === topic.id),
                    onclick: () => {
                      S.topic = t.id;
                      S.picked = t.id;
                      draw();
                    },
                  },
                  t.title,
                ),
              ),
            ),
            h('article', { class: 'article card' }, h('h2', {}, topic.title), topic.blocks.map(block)),
          )
        : h(
            'div',
            { class: 'card empty' },
            h('h2', {}, 'Nothing matches that'),
            h('p', { class: 'muted' }, 'Try fewer or different words, such as "token", "invite" or "backup".'),
          ),
    ];
  }

  // the same names and order as the Good Boy version 3 dashboard, so nobody has to learn a new map
  const PAGES = {
    home: ['Home', pageHome, ''],
    servers: ['Modules', pageServers, ''],
    panels: ['Panels', pagePanels, ''],
    tickets: ['Tickets', pageTickets, ''],
    server: ['Members', pageServer, ''],
    people: ['Member list', pagePeople, ''],
    inactive: ['Quiet members', pageInactive, ''],
    leavers: ['Who left', pageLeavers, ''],
    cases: ['Moderation', pageCases, ''],
    automod: ['AutoMod', pageAutomod, ''],
    economy: ['Economy', pageEconomy, ''],
    shop: ['Shop', pageShop, ''],
    rolemenus: ['Role menus', pageRoleMenus, ''],
    alerts: ['Social alerts', pageAlerts, ''],
    autoroles: ['Roles and counters', pageAutoRoles, ''],
    build: ['Build your own', pageBuild, ''],
    setup: ['Server setup', pageSetup, ''],
    images: ['Images', pageImages, ''],
    lists: ['Lists', pageLists, ''],
    commands: ['Commands', pageCommands, ''],
    permissions: ['Permissions', pagePermissions, ''],
    music: ['Music', pageMusic, ''],
    checkup: ['Check-up', pageCheckup, 'Bot'],
    switch: ['From version 3', pageSwitch, 'Bot'],
    activity: ['Logs', pageActivity, 'Bot'],
    updates: ['Updates', pageUpdates, 'Bot'],
    whatsnew: ["What's new", pageWhatsNew, 'Bot'],
    bot: ['Settings', pageBot, 'Bot'],
    help: ['Help', pageHelp, 'Bot'],
    access: ['Access', () => window.GBAccess.page(accessKit()), 'Bot'],
    support: ['Support', () => window.GBAccess.supportPage(accessKit()), 'Bot'],
  };
  // what the Access and Support pages (access.js) use from here
  const accessKit = () => ({ h, call, toast, busy, bot: (what) => window.GBApp.bot(what) });
  // The menu on the left, in sections that fold away so it never gets long. The section you are in stays open.
  const SECTIONS = [
    ['', ['home', 'servers']],
    ['People', ['server', 'tickets', 'music', 'rolemenus', 'autoroles', 'alerts', 'images']],
    ['Safety', ['cases', 'automod', 'permissions']],
    ['Money', ['economy', 'shop']],
    ['Tools', ['setup', 'panels', 'build', 'lists', 'commands']],
    ['Bot', ['support', 'checkup', 'switch', 'activity', 'updates', 'whatsnew', 'access', 'bot', 'help']],
  ];
  function navMenu(pages) {
    const known = SECTIONS.flatMap(([, ids]) => ids);
    const button = (id) =>
      h(
        'button',
        {
          class: PHONE_TABS.includes(id) ? 'nav keep' : 'nav',
          type: 'button',
          'data-page': id,
          'aria-current': id === (NAV_AS[S.page] || S.page) ? 'page' : null,
          onclick: () => go(id),
        },
        icon(id),
        PAGES[id][0],
      );
    const out = [];
    for (const [name, ids] of SECTIONS) {
      const shown = ids.filter((id) => pages.includes(id) && PAGES[id]);
      if (!shown.length) continue;
      if (!name) {
        out.push(...shown.map(button));
        continue;
      }
      out.push(
        h('div', { class: 'navgroup', role: 'presentation' }, name),
        h('div', { class: 'navsub' }, shown.map(button)),
      );
    }
    // pages that are in no section still get a place
    const rest = pages.filter((id) => PAGES[id] && !known.includes(id) && !NAV_AS[id]);
    if (rest.length) out.push(...rest.map(button));
    // on a phone the bar holds four pages and More, which opens the whole menu over the page
    const elsewhere = !PHONE_TABS.includes(NAV_AS[S.page] || S.page);
    out.push(
      h(
        'button',
        {
          class: 'nav more-btn',
          type: 'button',
          'aria-expanded': 'false',
          'aria-current': elsewhere ? 'page' : null,
          onclick: (e) => {
            const shell = e.currentTarget.closest('.shell');
            const open = !shell.classList.contains('sheet');
            shell.classList.toggle('sheet', open);
            e.currentTarget.setAttribute('aria-expanded', String(open));
            e.currentTarget.lastChild.textContent = open ? 'Close' : 'More';
          },
        },
        icon('more'),
        'More',
      ),
    );
    return out;
  }
  const PHONE_TABS = ['home', 'servers', 'tickets', 'server'];
  function go(page) {
    if (page !== S.page) S.enter = true;
    S.page = page;
    // the web app opens where you left it, also after signing in again
    if (window.GB.web) {
      try {
        localStorage.setItem('gb-web-page', page);
      } catch {
        /* not kept */
      }
    }
    draw();
    document.querySelector('.main')?.scrollTo(0, 0);
  }
  // What the right-click menu (menu.js) may do: move between pages, start and stop the bot, and change the look.
  window.GBApp = {
    go: (page) => {
      if (S.o && S.o.prefs.setup_done && visiblePages().includes(page)) go(page);
    },
    page: () => S.page,
    ready: () => !!(S.o && S.o.prefs.setup_done),
    title: (page) => (PAGES[page] || [page])[0],
    can: (page) => !!S.o && visiblePages().includes(page),
    owner: () => !window.GB.web || !!(S.o && S.o.web && S.o.web.owner),
    local: () => !window.GB.web,
    phase: () => (S.o ? S.o.live.phase : ''),
    tokenSaved: () => !!(S.o && S.o.token_saved),
    bot: async (what) => {
      try {
        await call(`bot_${what}`);
        toast(what === 'stop' ? 'Stopping the bot.' : what === 'start' ? 'Starting the bot.' : 'Restarting the bot.');
        await refresh();
        draw();
      } catch (e) {
        toast(e.message, true);
      }
    },
    reload: async () => {
      try {
        await refresh();
        draw();
        toast('Up to date.');
      } catch (e) {
        toast(e.message, true);
      }
    },
    dark: () => document.documentElement.dataset.theme !== 'light',
    look: lookNow,
    looks: () => LOOKS,
    setTheme: async (t) => {
      try {
        await call('prefs_set', { patch: { theme: t } });
        await refresh();
        draw();
      } catch (e) {
        toast(e.message, true);
      }
    },
    setLook,
    paid,
    coloursOn: () => !!(S.o && S.o.prefs.colours && S.o.prefs.colours.on && paid()),
    setColours: (on) => setColours({ on }, on ? 'Your colors are on.' : 'Back to the regular colors.'),
    colours: () => {
      go('bot');
      setTimeout(
        () => document.getElementById('own-colours')?.scrollIntoView({ behavior: 'smooth', block: 'center' }),
        60,
      );
    },
    openLink: (url) => window.open(url, '_blank', 'noopener'),
    caseItems: (el) => (S.page === 'cases' && S.caseMenu ? S.caseMenu(el) : []),
    toast,
  };
  // On the web some things stay on the computer (tokens, the move from version 3, this computer's settings), and only the
  // person who runs the bot sees the bot's own controls.
  function visiblePages() {
    // the move from version 3 happens by itself now, so its page is not in the menu
    // Access and Support are web pages: the owner's list of who else comes in, and a Basic Ghost Labs support visit
    const all = Object.keys(PAGES).filter((id) => !['switch', 'access', 'support'].includes(id));
    if (!window.GB.web) return all;
    if (S.o && S.o.web && S.o.web.support) return ['support', 'checkup', 'updates'];
    if (S.o && S.o.web && S.o.web.owner) all.push('access');
    // ticket staff who do not manage the server see the Tickets page and nothing else
    if (S.o && S.o.web && S.o.web.staff_only) return ['tickets'];
    const gone = ['bot', 'switch', ...(S.o.web && S.o.web.owner ? [] : ['checkup'])];
    return all.filter((id) => !gone.includes(id));
  }
  // Signing in happens once: opening the dashboard goes straight to Discord (which comes right back for someone who said yes
  // before), and the session then lasts. The button only shows if that just failed, so a problem never loops.
  const SIGNIN_TRY = 'gb-signin-try';
  function signinScreen() {
    clearTimeout(S.timer);
    let recent = false;
    try {
      recent = Date.now() - Number(sessionStorage.getItem(SIGNIN_TRY) || 0) < 60000;
    } catch {
      recent = true;
    }
    app.replaceChildren(
      h(
        'div',
        { class: 'wizard' },
        h(
          'div',
          { class: 'card signin' },
          h('img', { class: 'hello pup-logo', src: 'mascot.png', alt: '', width: 72, height: 72 }),
          h('h1', {}, 'Good Boy'),
          h(
            'p',
            { class: 'muted' },
            recent
              ? 'Sign in with Discord to manage your server. Only the person who runs the bot, people with Manage Server and people the owner lets in can come in.'
              : 'Taking you to Discord to sign in…',
          ),
          h(
            'a',
            {
              class: 'btn',
              href: '/auth/login',
              onclick: () => {
                try {
                  sessionStorage.setItem(SIGNIN_TRY, String(Date.now()));
                } catch {
                  /* fine */
                }
              },
            },
            'Sign in with Discord',
          ),
        ),
      ),
    );
    if (!recent) {
      try {
        sessionStorage.setItem(SIGNIN_TRY, String(Date.now()));
      } catch {
        /* fine */
      }
      location.replace('/auth/login');
    }
  }
  function draw() {
    if (!S.o.prefs.setup_done) return wizard();
    const pages = visiblePages();
    if (!pages.includes(S.page)) S.page = pages[0];
    const [dot, line] = stateLine(S.o.live);
    // every scrolling panel keeps its place when the page is rebuilt (the page, the sidebar, the music library and list)
    const SCROLLS = ['.main', '.side', '.gbm-main', '.gbm-lib-list'];
    const kept = SCROLLS.map((q) => [q, document.querySelector(q)?.scrollTop || 0]);
    const enter = !!S.enter;
    S.enter = false;
    app.replaceChildren(
      h(
        'div',
        { class: enter ? 'shell moved' : 'shell' },
        h(
          'nav',
          { class: 'side', 'aria-label': 'Pages' },
          h(
            'div',
            { class: 'brand' },
            h('img', { src: 'wordmark.png', alt: 'Good Boy', width: 200, height: 58, class: 'brand-wm' }),
            h('img', { src: 'mascot.png', alt: '', width: 40, height: 40, class: 'pup-logo' }),
            h('span', {}, 'Good Boy'),
          ),
          botPicker(),
          serverPicker(),
          navMenu(pages),
          h('span', { class: 'grow' }),
          h('div', { class: 'state' }, h('span', { class: `dot ${dot}` }), h('span', {}, line)),
          window.GB.web
            ? h(
                'button',
                {
                  class: 'nav signout',
                  type: 'button',
                  title: `Signed in as ${S.o.web ? S.o.web.name : ''}`,
                  onclick: async () => {
                    try {
                      await fetch('/auth/logout', {
                        method: 'POST',
                        credentials: 'same-origin',
                        headers: { 'x-gb': '1' },
                      });
                    } catch {
                      /* leave anyway */
                    }
                    location.reload();
                  },
                },
                'Sign out',
              )
            : null,
        ),
        h('main', { class: 'main' }, h('div', { class: enter ? 'page enter' : 'page' }, PAGES[S.page][1]())),
      ),
    );
    addHelps();
    if (enter) {
      // tiles and numbers come in one after another
      document
        .querySelectorAll('.page .tiles, .page .stats')
        .forEach((g) => [...g.children].forEach((c, i) => c.style.setProperty('--i', String(Math.min(i, 12)))));
      window.GBMotion && window.GBMotion.page();
      // on a phone the menu is a row along the bottom: bring the page you are on into view in it
      if (matchMedia('(max-width: 760px)').matches)
        document
          .querySelector('.side .nav[aria-current="page"]')
          ?.scrollIntoView({ block: 'nearest', inline: 'center' });
      // after it has come in, parts the page swaps in later just appear (a list refreshing never replays it)
      clearTimeout(S.enterTimer);
      S.enterTimer = setTimeout(() => {
        document.querySelector('.page.enter')?.classList.remove('enter');
        document.querySelector('.shell.moved')?.classList.remove('moved');
      }, 1100);
    }
    for (const [q, top] of kept) {
      const el = document.querySelector(q);
      if (el && top) el.scrollTop = top;
    }
    // the music panels are built a moment after the page, so they get their place back once they exist
    if (kept.some(([q, t]) => q.startsWith('.gbm') && t))
      requestAnimationFrame(() => {
        for (const [q, top] of kept) {
          const el = document.querySelector(q);
          if (el && top && !el.scrollTop) el.scrollTop = top;
        }
      });
  }
  // The status is kept fresh: quickly while starting, every 5 seconds otherwise. A page is only redrawn when
  // something changed and nobody is typing in it.
  async function tick() {
    // a phone in a pocket or a background tab does not keep asking (it catches up as soon as it is looked at again)
    if (document.hidden) {
      S.timer = setTimeout(tick, 1000);
      return;
    }
    const before = JSON.stringify(S.o.live);
    try {
      await refresh();
    } catch (e) {
      if (e.signin && window.GB.web) return signinScreen(); /* otherwise try again next time */
    }
    const changed = JSON.stringify(S.o.live) !== before;
    const typing = document.activeElement?.matches('input:not([type=checkbox]),select,textarea');
    // the music player keeps itself up to date, and rebuilding it would reset the list under the listener's finger
    if (S.o.prefs.setup_done && changed && !typing && S.page !== 'music') draw();
    S.timer = setTimeout(tick, S.o.live.phase === 'starting' ? 700 : 5000);
  }

  matchMedia('(prefers-color-scheme: light)').addEventListener('change', theme);
  window.GBTour.attach({
    go,
    openModule: (id) => {
      S.open = id;
      S.scrollOpen = true;
      go('servers');
    },
    done: () => {
      call('prefs_set', { patch: { toured: true } })
        .then(refresh)
        .catch(() => {});
    },
  });

  // Start-up: the boot animation follows the real steps, and the app is drawn underneath before it fades away.
  async function start() {
    const boot = window.GBBoot();
    const wait = (ms) => new Promise((r) => setTimeout(r, ms));
    boot.step('Opening your data', 0.25);
    try {
      await refresh();
    } catch (e) {
      if (e.signin) {
        boot.finish(true);
        return signinScreen();
      }
      boot.finish(false);
      app.replaceChildren(
        h(
          'div',
          { class: 'wizard' },
          h('div', { class: 'card' }, h('h1', {}, 'Good Boy could not open'), h('p', { class: 'msg bad' }, e.message)),
        ),
      );
      return;
    }
    if (window.GB.web) {
      try {
        sessionStorage.removeItem(SIGNIN_TRY);
        const last = localStorage.getItem('gb-web-page');
        if (last && PAGES[last]) S.page = last;
      } catch {
        /* fine */
      }
    }
    boot.step(`Loading ${plural(S.o.modules.length, 'module', 'modules')}`, 0.5);
    draw();
    // a new version that didn't start properly was replaced by the one before, by itself: say so once
    if (!window.GB.web) {
      call('update_notice').then(
        (n) => {
          if (!n) return;
          S.wentBack = n;
          toast(`Good Boy ${n.from} did not start properly, so you are back on ${n.to}. Nothing was lost.`, true);
        },
        () => {
          /* an older host */
        },
      );
    }
    // a bot that starts with the app: wait for it to come online (but never more than a few seconds)
    if (S.o.prefs.setup_done && S.o.token_saved && S.o.prefs.start_with_app) {
      boot.step('Connecting to Discord', 0.75);
      for (let k = 0; k < 24 && !boot.closed; k++) {
        if (S.o.live.phase === 'online' || S.o.live.phase === 'problem') break;
        await wait(250);
        try {
          await refresh();
        } catch {
          /* keep waiting */
        }
      }
      if (S.o.live.phase === 'online') boot.step('Online as', 1, S.o.live.name || 'your bot');
      else boot.step(S.o.live.phase === 'problem' ? 'The bot needs attention' : 'Still connecting', 1);
    } else {
      boot.step(S.o.prefs.setup_done ? 'Ready' : "Let's get you set up", 1);
    }
    S.enter = true;
    draw();
    await boot.finish(S.o.live.phase !== 'problem');
    S.timer = setTimeout(tick, 1000);
    // the tour is offered once, the first time the app opens after setting up
    if (S.o.prefs.setup_done && !S.o.prefs.toured) setTimeout(() => window.GBTour.offer(), 400);
  }
  start();
})();
