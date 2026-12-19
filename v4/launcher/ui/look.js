// Which look the program wears: the Good Boy theme (default), the pixel look or the classic look; and whether things move
// less. Kept on this device. Runs before the page is drawn, so it never flashes another look first.
(function () {
  var look = 'goodboy',
    motion = '';
  try {
    var kept = localStorage.getItem('gb-look');
    if (kept === 'pixel' || kept === 'classic') look = kept;
    if (localStorage.getItem('gb-motion') === 'less') motion = 'less';
  } catch (e) {
    /* the default */
  }
  document.documentElement.dataset.look = look;
  if (motion) document.documentElement.dataset.motion = motion;
})();
