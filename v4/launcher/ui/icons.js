// Good Boy's own feature icons: one drawn badge for each module, used on the module tiles and module pages.
// Each icon is drawn on a 24 x 24 grid in two layers: the filled part wears the tile's category color (--ti) and the
// outline is drawn on top in the text color. window.GBIcons.badge(id) returns a fresh <svg>.
(function () {
  'use strict';
  const SVG = 'http://www.w3.org/2000/svg';
  /** A circle as path data, so every icon is only paths. */
  const c = (x, y, r) => `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0z`;
  // [filled part, outline]
  const ICONS = {
    moderation: ['M12 6l4.5 1.9V11c0 3-1.9 5.5-4.5 6.9z', 'M12 3l7 3v5c0 4.6-3 8.1-7 10-4-1.9-7-5.4-7-10V6z'],
    support: ['M8 10.5h4v3H8z', 'M4 7h16v3a2 2 0 0 0 0 4v3H4v-3a2 2 0 0 0 0-4z M15 7v2 M15 11v2 M15 15v2'],
    modmail: [c(19, 6, 3), 'M3 7h13 M21 11v7H3V7 M3 8l9 6 6-4'],
    altwatch: [c(10.5, 10.5, 3), `${c(10.5, 10.5, 6.5)} M15.4 15.4L21 21`],
    community: [
      'M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.9z',
      'M12 3.5l2.6 5.3 5.9.9-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.9z',
    ],
    'member-management': [c(9, 7, 3.5), `${c(9, 7, 4)} M2 21c0-4 3-6.5 7-6.5s7 2.5 7 6.5 M19 8v6 M16 11h6`],
    invites: [
      'M19 14l1 2 2 1-2 1-1 2-1-2-2-1 2-1z',
      'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1 M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1',
    ],
    confessions: ['M7 9h10v3H7z', 'M12 3a7 7 0 0 1 7 7v2a7 7 0 0 1-14 0v-2a7 7 0 0 1 7-7z M5 12h14 M9 17h6'],
    events: [
      'M4 9h16v3H4z',
      'M5 5h14a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z M8 3v4 M16 3v4 M4 9h16 M8 14l2.5 2.5L16 12',
    ],
    deadchat: [`${c(8, 10, 1.4)} ${c(12, 10, 1.4)} ${c(16, 10, 1.4)}`, 'M4 5h16v10H9.5L4 19.5z'],
    stats: ['M5 13h3v7H5z M10.5 8h3v12h-3z M16 4h3v16h-3z', 'M3 21h18'],
    achievements: [
      'M8 5h8v4a4 4 0 0 1-8 0z',
      'M7 4h10v5a5 5 0 0 1-10 0z M7 6H4.5a3 3 0 0 0 3 4.5 M17 6h2.5a3 3 0 0 1-3 4.5 M12 14v4 M8 21h8 M9 18h6',
    ],
    economy: [
      c(12, 12, 8.5),
      'M12 6.5v11 M14.6 9.6c-.5-1-1.5-1.6-2.6-1.6-1.4 0-2.6.8-2.6 2s1.2 1.7 2.6 2 2.6.8 2.6 2-1.2 2-2.6 2c-1.1 0-2.1-.6-2.6-1.6',
    ],
    fun: [
      `${c(8.5, 8.5, 1.5)} ${c(15.5, 15.5, 1.5)} ${c(12, 12, 1.5)} ${c(15.5, 8.5, 1.5)} ${c(8.5, 15.5, 1.5)}`,
      'M7 4h10a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z',
    ],
    games: [
      `${c(16, 11, 1.3)} ${c(18.3, 13.3, 1.3)}`,
      'M7 8h10a4 4 0 0 1 4 4v1.2a3 3 0 0 1-5.4 1.8L14.5 14h-5l-1.1 1A3 3 0 0 1 3 13.2V12a4 4 0 0 1 4-4z M8 10v4 M6 12h4',
    ],
    critters: [
      `${c(6, 10, 1.9)} ${c(9.5, 6, 1.9)} ${c(14.5, 6, 1.9)} ${c(18, 10, 1.9)} M12 11.5c3 0 5.5 3.5 5.5 5.6 0 1.8-1.5 2.4-3 2.4-1 0-1.6-.5-2.5-.5s-1.5.5-2.5.5c-1.5 0-3-.6-3-2.4 0-2.1 2.5-5.6 5.5-5.6z`,
      '',
    ],
    counting: ['M9.3 9h5.6v6H8.6z', 'M10 4L8 20 M17 4l-2 16 M4.5 9h16 M3.5 15h16'],
    roleplay: [
      'M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z',
      'M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z',
    ],
    giveaways: [
      'M12 7c-2-3.2-5.5-3.2-5.5-1.2S9.7 7 12 7c2.3 0 5.5 1 5.5-1.2S14 3.8 12 7z',
      'M4 10h16v10H4z M3 7h18v3H3z M12 7v13',
    ],
    eclipseid: [`${c(8, 10.5, 2)} M4.8 16.5c.5-2 1.7-3 3.2-3s2.7 1 3.2 3z`, 'M3 5h18v14H3z M13.5 10h5 M13.5 14h4'],
    family: [
      'M12 17.5s-3.2-1.9-3.2-4.2a1.7 1.7 0 0 1 3.2-.9 1.7 1.7 0 0 1 3.2.9c0 2.3-3.2 4.2-3.2 4.2z',
      'M3 11l9-7 9 7 M5.5 9.5V20h13V9.5',
    ],
    plural: [
      'M5 8h3a2 2 0 1 1 4 0h3v3a2 2 0 1 1 0 4v3h-3a2 2 0 1 0-4 0H5v-3a2 2 0 1 0 0-4z',
      'M5 8h3a2 2 0 1 1 4 0h3v3a2 2 0 1 1 0 4v3h-3a2 2 0 1 0-4 0H5v-3a2 2 0 1 0 0-4z',
    ],
    partyfinder: ['M15.5 8.5l-2 5-5 2 2-5z', `${c(12, 12, 9)}`],
    quotes: ['M5 14c0-4 2-7 5-8v2c-1.5.8-2.5 2.2-2.5 4H10v6H5z M14 14c0-4 2-7 5-8v2c-1.5.8-2.5 2.2-2.5 4H19v6h-5z', ''],
    timezones: ['M12 3a9 9 0 0 1 9 9h-9z', `${c(12, 12, 9)} M12 7v5l3.5 2`],
    roles: [c(7.8, 7.8, 1.9), 'M3 12.5V4h8.5l9.5 9.5-8 8z'],
    tags: ['M15 3l4 4h-4z', 'M5 3h10l4 4v14H5z M15 3v4h4 M8 12h8 M8 16h6'],
    messages: ['M6 10l7-5v14l-7-5z', 'M3 10v4h3l7 5V5L6 10z M16.5 9a4 4 0 0 1 0 6 M19 6.5a8 8 0 0 1 0 11'],
    engagement: ['M4 11h16v3H4z', 'M4 11h16v9H4z M8 11V4h8v7 M10 7.5l1.5 1.5 3-3'],
    botnews: ['M7 7.5h7v3H7z', 'M4 5h13v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z M17 9h3v10a2 2 0 0 1-2 2 M7 14h7 M7 17h5'],
    music: [`${c(6, 18, 3)} ${c(17, 16, 3)}`, 'M9 18V5l11-2v13'],
    voice: [
      'M10 6a2 2 0 0 1 4 0v6a2 2 0 0 1-4 0z',
      'M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v3 M8 21h8',
    ],
    tempvoice: ['M4 9h4l5-4v14l-5-4H4z', 'M4 9h4l5-4v14l-5-4H4z M16.5 9a4 4 0 0 1 0 6 M19 6.5a8 8 0 0 1 0 11'],
    integrations: ['M7 9h10v2a5 5 0 0 1-10 0z', 'M9 3v5 M15 3v5 M6 8h12v3a6 6 0 0 1-12 0z M12 17v4'],
    clips: ['M10 13v5l4.2-2.5z', 'M3 10h18v10H3z M3 10l1.6-4.7L20.5 4l.5 4'],
    reminders: [c(18.5, 5, 2.5), 'M6 16v-5a6 6 0 0 1 9-5.2 M18 10.5V16l2 2H4l2-2 M10 21h4'],
    utility: ['M10 12h4v3h-4z', 'M3 9h18v10H3z M8 9V6h8v3 M3 13.5h7 M14 13.5h7'],
    backup: ['M12 10l3.2 3.2H13V17h-2v-3.8H8.8z', 'M7 18a5 5 0 1 1 1.1-9.9A6 6 0 0 1 19.4 10 4 4 0 0 1 18 18z'],
    gallery: [`M3 18l5-5 4 4 3-3 6 6H3z ${c(16, 9, 1.8)}`, 'M3 5h18v14H3z'],
    logs: ['M6 3h12v3.5H6z', 'M6 3h12v18H6z M9 10h6 M9 13.5h6 M9 17h4'],
  };
  const FALLBACK = [c(12, 12, 4), 'M12 3l9 9-9 9-9-9z'];
  function badge(id) {
    const [fill, line] = ICONS[id] || FALLBACK;
    const svg = document.createElementNS(SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    svg.setAttribute('class', 'gbi');
    if (fill) {
      const p = document.createElementNS(SVG, 'path');
      p.setAttribute('d', fill);
      p.setAttribute('class', 'gbi-fill');
      svg.append(p);
    }
    if (line) {
      const p = document.createElementNS(SVG, 'path');
      p.setAttribute('d', line);
      p.setAttribute('class', 'gbi-line');
      svg.append(p);
    }
    return svg;
  }
  window.GBIcons = { badge, ids: Object.keys(ICONS) };
})();
