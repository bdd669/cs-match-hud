(() => {
  'use strict';

  const header = document.querySelector('#site-header');
  const year = document.querySelector('#year');
  const menuButton = document.querySelector('.menu-toggle');
  const menu = document.querySelector('#mobile-menu');
  const desktop = window.matchMedia('(min-width: 48rem)');

  if (year) year.textContent = String(new Date().getFullYear());

  const updateHeader = () => {
    header?.classList.toggle('is-scrolled', window.scrollY > 0);
  };

  updateHeader();
  window.addEventListener('scroll', updateHeader, { passive: true });

  if (menuButton && menu) {
    const closeMenu = (restoreFocus = false) => {
      menu.hidden = true;
      menuButton.setAttribute('aria-expanded', 'false');
      menuButton.setAttribute('aria-label', '打开导航菜单');
      if (restoreFocus) menuButton.focus();
    };
    menuButton.addEventListener('click', () => {
      const expanded = menuButton.getAttribute('aria-expanded') === 'true';
      menu.hidden = expanded;
      menuButton.setAttribute('aria-expanded', String(!expanded));
      menuButton.setAttribute('aria-label', expanded ? '打开导航菜单' : '关闭导航菜单');
    });
    menu.addEventListener('click', (event) => {
      const link = event.target.closest('a');
      if (!link) return;
      closeMenu();
      // Keep focus with the destination instead of inside a hidden menu.
      if (link.hash && link.origin === window.location.origin) {
        const target = document.getElementById(link.hash.slice(1));
        if (target) {
          target.setAttribute('tabindex', '-1');
          target.focus({ preventScroll: true });
          target.addEventListener('blur', () => target.removeAttribute('tabindex'), { once: true });
        }
      } else {
        menuButton.focus({ preventScroll: true });
      }
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && !menu.hidden) closeMenu(true);
    });
    document.addEventListener('click', (event) => {
      if (!menu.hidden && !header.contains(event.target)) closeMenu();
    });
    document.addEventListener('focusin', (event) => {
      if (!menu.hidden && !header.contains(event.target)) closeMenu();
    });
    desktop.addEventListener('change', () => {
      if (desktop.matches) closeMenu();
    });
    menuButton.hidden = false;
    document.documentElement.classList.add('js-ready');
  }
})();
