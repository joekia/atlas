'use strict';
/* Start Atlas right away; when the fonts arrive, measure again. */
(function () {
  if ('scrollRestoration' in history) history.scrollRestoration = 'manual';
  window.Atlas.boot();
  document.fonts?.ready?.then(() => { window.Atlas.emit?.('fonts'); ScrollTrigger.refresh(); });
})();
