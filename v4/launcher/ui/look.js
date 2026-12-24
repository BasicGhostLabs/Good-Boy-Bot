// The program wears the Good Boy theme (the only look; a supporter's own colors go over it), and things can move
// less. Kept on this device. Runs before the page is drawn, so it never flashes another look first.
(function () {
  var look = 'goodboy',
    motion = '';
  try {
    localStorage.removeItem('gb-look'); // the pixel and classic looks were retired
    if (localStorage.getItem('gb-motion') === 'less') motion = 'less';
  } catch (e) {
    /* the default */
  }
  document.documentElement.dataset.look = look;
  if (motion) document.documentElement.dataset.motion = motion;
})();
