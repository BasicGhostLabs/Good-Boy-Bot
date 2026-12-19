// The Good Boy theme's moving parts, the same ones as Good Boy's pages on the website: when the app opens, the start-up
// screen dissolves into chunky pixels while a line of yellow paw prints trots across; going to another page sends a
// short trot of paws along the top. Drawn on one canvas that removes itself, never in the way of a click, and skipped
// in the other looks and for anyone who asked for less motion.
'use strict';
(function () {
  const PAW = '#ffd84a';
  const on = () =>
    document.documentElement.dataset.look === 'goodboy' &&
    document.documentElement.dataset.motion !== 'less' &&
    !matchMedia('(prefers-reduced-motion: reduce)').matches;

  function layer() {
    const cv = document.createElement('canvas');
    const dpr = Math.min(2, window.devicePixelRatio || 1),
      w = innerWidth,
      h = innerHeight;
    cv.width = Math.round(w * dpr);
    cv.height = Math.round(h * dpr);
    cv.setAttribute('aria-hidden', 'true');
    cv.className = 'gb-motion';
    document.body.append(cv);
    const g = cv.getContext('2d');
    g.scale(dpr, dpr);
    return { cv, g, w, h };
  }

  function paw(g, x, y, a, flip, size) {
    g.save();
    g.translate(x, y);
    g.rotate(flip ? 0.25 : -0.05);
    g.scale(size, size);
    g.globalAlpha = a;
    g.fillStyle = PAW;
    g.beginPath();
    g.ellipse(0, 6, 11, 9, 0, 0, 7);
    g.fill();
    for (const [tx, ty] of [
      [-11, -6],
      [-4, -12],
      [4, -12],
      [11, -6],
    ]) {
      g.beginPath();
      g.ellipse(tx, ty, 4.2, 5.2, 0, 0, 7);
      g.fill();
    }
    g.restore();
  }

  /** Paw prints that fade in one after another along a line, then fade out. Returns false once all are gone. */
  function trot(paws, elapsed, g) {
    let any = false;
    for (let p = 0; p < paws.length; p++) {
      const e = elapsed - paws[p].at;
      if (e < 0) {
        any = true;
        continue;
      }
      const a = e < 120 ? e / 120 : Math.max(0, 1 - (e - 120) / 520);
      if (a > 0) {
        any = true;
        paw(g, paws[p].x, paws[p].y, a * paws[p].alpha, p % 2, paws[p].size);
      }
    }
    return any;
  }

  /** The start-up screen (in the color `from`) breaks into pixels in a random order, drifting left to right with the paws. */
  function dissolve(from) {
    if (!on()) return false;
    const { cv, g, w, h } = layer();
    const size = w < 600 ? 18 : 24,
      cols = Math.ceil(w / size),
      rows = Math.ceil(h / size),
      n = cols * rows,
      order = new Float32Array(n);
    for (let i = 0; i < n; i++) order[i] = Math.random() * 0.75 + ((i % cols) / cols) * 0.25;
    const steps = Math.max(5, Math.round(w / 160)),
      paws = [];
    for (let p = 0; p < steps; p++)
      paws.push({ x: (p + 0.5) * (w / steps), y: h * 0.55 + (p % 2 ? -26 : 26), at: p * 70, size: 1, alpha: 1 });
    const start = performance.now(),
      dur = 620;
    function frame(t) {
      const el = t - start,
        k = el / dur;
      g.clearRect(0, 0, w, h);
      g.fillStyle = from;
      for (let i = 0; i < n; i++)
        if (order[i] > k) g.fillRect((i % cols) * size, ((i / cols) | 0) * size, size + 0.5, size + 0.5);
      const more = trot(paws, el, g) || k < 1;
      if (more && el < 2500) requestAnimationFrame(frame);
      else cv.remove();
    }
    requestAnimationFrame(frame);
    return true;
  }

  /** Going to another page: a short trot of small paws across the top of the page. */
  let busy = null;
  function page() {
    if (!on()) return;
    if (busy) busy.remove();
    const main = document.querySelector('.main');
    const box = main ? main.getBoundingClientRect() : { left: 0, top: 0, width: innerWidth };
    const { cv, g } = layer();
    busy = cv;
    const steps = Math.max(4, Math.min(9, Math.round(box.width / 150))),
      paws = [];
    for (let p = 0; p < steps; p++)
      paws.push({
        x: box.left + 40 + p * ((box.width - 80) / Math.max(1, steps - 1)),
        y: box.top + 16 + (p % 2 ? 0 : 9),
        at: p * 55,
        size: 0.55,
        alpha: 0.55,
      });
    const start = performance.now();
    function frame(t) {
      const el = t - start;
      g.clearRect(0, 0, cv.width, cv.height);
      if (trot(paws, el, g) && el < 2000 && cv.isConnected) requestAnimationFrame(frame);
      else {
        cv.remove();
        if (busy === cv) busy = null;
      }
    }
    requestAnimationFrame(frame);
  }

  window.GBMotion = { dissolve, page, on };
})();
