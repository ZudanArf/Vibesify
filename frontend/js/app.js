// Vibesify v3.1 Client Enhancements + Zero-Lag Persistent 5-Pane iOS Carousel

(function () {
  // 1. Theme Management
  const THEME_KEY = 'vibesify_theme';
  function applyTheme(theme) {
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem(THEME_KEY, theme);
    const sunIcon = document.getElementById('icon-sun');
    const moonIcon = document.getElementById('icon-moon');
    if (sunIcon && moonIcon) {
      sunIcon.style.display = theme === 'dark' ? 'block' : 'none';
      moonIcon.style.display = theme === 'light' ? 'block' : 'none';
    }
  }
  applyTheme(localStorage.getItem(THEME_KEY) || 'dark');

  window.toggleVibesifyTheme = function () {
    const current = document.documentElement.getAttribute('data-theme') || 'dark';
    applyTheme(current === 'dark' ? 'light' : 'dark');
  };

  // 2. Ambient Video Power & Toggle Control
  const BG_VIDEO_KEY = 'vibesify_bg_video';
  function applyBgVideoState(enabled) {
    document.body.classList.toggle('bg-video-muted', !enabled);
    localStorage.setItem(BG_VIDEO_KEY, enabled ? 'on' : 'off');
    const video = document.getElementById('ambient-bg-video');
    const btn = document.getElementById('bg-visual-toggle');
    if (btn) btn.style.opacity = enabled ? '1' : '0.45';
    if (!video) return;
    if (enabled && !document.hidden) {
      video.play().catch(() => { });
    } else {
      video.pause();
    }
  }

  const prefersReducedMotion = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const savedBgVideo = localStorage.getItem(BG_VIDEO_KEY);
  applyBgVideoState(savedBgVideo ? savedBgVideo === 'on' : !prefersReducedMotion);

  window.toggleBgVisual = function () {
    const isMuted = document.body.classList.contains('bg-video-muted');
    applyBgVideoState(isMuted);
    window.showVibeToast(isMuted ? 'Ambient video enabled' : 'Ambient video paused');
  };

  document.addEventListener('visibilitychange', () => {
    const video = document.getElementById('ambient-bg-video');
    if (!video) return;
    if (document.hidden || document.body.classList.contains('bg-video-muted')) {
      video.pause();
    } else {
      video.play().catch(() => { });
    }
  });

  // 3. Persistent 5-Pane Zero-Lag Pre-Warmed iOS Carousel
  const PRIMARY_TABS = ['/', '/explore', '/playlist', '/vibebot', '/vibe-clash'];
  const SLIDE_CURVE = 'transform 0.32s cubic-bezier(0.22, 1, 0.36, 1)';
  const SNAP_CURVE = 'transform 0.28s cubic-bezier(0.22, 1, 0.36, 1)';

  function routeKey(pathname) {
    if (!pathname || pathname === '/') return '/';
    for (const prefix of ['/explore', '/playlist', '/vibebot', '/vibe-clash', '/share', '/profile', '/u']) {
      if (pathname.startsWith(prefix)) return prefix === '/u' ? '/profile' : prefix;
    }
    return '/';
  }

  const viewport = document.getElementById('ios-pager-viewport');
  const track = document.getElementById('ios-pager-track');
  const subpageSheet = document.getElementById('ios-subpage-sheet');
  const slotElements = Array.from(document.querySelectorAll('#ios-pager-track > .pager-slot'));

  let initialIdx = viewport ? parseInt(viewport.getAttribute('data-active-tab') || '0', 10) : 0;
  let activeTabIdx = initialIdx >= 0 ? initialIdx : 0;
  let subpageOpen = initialIdx < 0;
  let hasPrimaryHistory = initialIdx >= 0;
  let subpageClearTimer = null;
  let currentRouteUrl = window.location.pathname + window.location.search;
  let activeSlideCleanup = null;
  let navSerial = 0;
  const slotUrls = PRIMARY_TABS.map((p, idx) => (idx === activeTabIdx && !subpageOpen ? currentRouteUrl : p));
  const slotTitles = {};
  const slotDirty = [false, false, false, false, false];

  if (initialIdx >= 0) {
    slotTitles[initialIdx] = document.title;
  }

  function resetAllSlotStates(winnerIdx) {
    slotElements.forEach((s, idx) => {
      s.style.transition = 'none';
      s.style.transform = 'translate3d(0%, 0, 0)';
      s.classList.remove('is-sliding', 'is-sliding-out');
      if (idx === winnerIdx && !subpageOpen) {
        s.classList.add('is-active');
      } else {
        s.classList.remove('is-active');
      }
    });
  }

  function positionNavPill(animate = true, explicitPath = null) {
    const container = document.getElementById('navbar-links');
    const pill = document.getElementById('nav-sliding-pill');
    if (!container || !pill) return;

    const key = routeKey(explicitPath || window.location.pathname);
    const links = Array.from(container.querySelectorAll('.nav-link[data-nav-tab]'));
    let active = null;

    links.forEach((link) => {
      const tab = link.getAttribute('data-nav-tab');
      const isMatch = tab === '/' ? key === '/' : key === tab;
      link.classList.toggle('nav-link--active', isMatch);
      if (isMatch) active = link;
    });

    if (!active) {
      pill.style.opacity = '0';
      return;
    }

    if (!animate) {
      pill.style.transition = 'none';
    } else {
      pill.style.transition = '';
    }

    pill.style.width = `${active.offsetWidth}px`;
    pill.style.transform = `translate3d(${active.offsetLeft}px, 0, 0)`;
    pill.style.opacity = '1';
    container.classList.add('pill-ready');

    if (!animate) {
      pill.getBoundingClientRect();
      pill.style.transition = '';
    }

    document.querySelectorAll('#mobile-drawer .nav-link[data-nav-tab]').forEach((link) => {
      const tab = link.getAttribute('data-nav-tab');
      const isMatch = tab === '/' ? key === '/' : key === tab;
      link.classList.toggle('nav-link--active', isMatch);
    });
  }

  requestAnimationFrame(() => positionNavPill(false));
  window.addEventListener('load', () => positionNavPill(false));
  window.addEventListener('resize', () => positionNavPill(false));

  function updateMainId(activePaneEl) {
    document.querySelectorAll('#app-main').forEach((el) => {
      if (el !== activePaneEl) el.removeAttribute('id');
    });
    if (activePaneEl) activePaneEl.id = 'app-main';
  }

  async function fetchParsedPage(url) {
    const resp = await fetch(url, {
      credentials: 'same-origin',
      headers: { 'X-Requested-With': 'vibesify-pager' },
    });
    if (!resp.ok) throw new Error('HTTP ' + resp.status);
    const text = await resp.text();
    const doc = new DOMParser().parseFromString(text, 'text/html');
    const fetchedMain = doc.getElementById('app-main');
    if (!fetchedMain) throw new Error('Missing #app-main');
    return {
      innerHTML: fetchedMain.innerHTML,
      title: doc.title || document.title,
    };
  }

  async function loadIntoSlot(idx, urlToFetch) {
    const slot = slotElements[idx];
    if (!slot) return null;
    slotDirty[idx] = false;
    const data = await fetchParsedPage(urlToFetch);
    let pane = slot.querySelector('.app-main');
    if (!pane) {
      pane = document.createElement('section');
      pane.className = 'app-main';
      slot.appendChild(pane);
    }
    slot.setAttribute('data-hydrated', 'true');
    slot.setAttribute('data-loaded', 'true');
    pane.setAttribute('data-page-path', urlToFetch);
    pane.innerHTML = data.innerHTML;
    slotUrls[idx] = urlToFetch;
    slotTitles[idx] = data.title;
    if (window.htmx) window.htmx.process(pane);
    initPageWidgets(pane);
    return pane;
  }

  async function hydrateSiblingSlots() {
    for (let i = 0; i < PRIMARY_TABS.length; i++) {
      const slot = slotElements[i];
      if (!slot || slot.getAttribute('data-loaded') === 'true') continue;
      try {
        await loadIntoSlot(i, PRIMARY_TABS[i]);
      } catch (_err) {
        // Ignore transient prefetch failure
      }
    }
  }
  setTimeout(hydrateSiblingSlots, 80);

  async function refreshStaleSiblingSlots() {
    const jobs = [];
    for (let i = 0; i < PRIMARY_TABS.length; i++) {
      if (i === 3 || (!subpageOpen && i === activeTabIdx)) continue;
      slotDirty[i] = true;
      jobs.push(loadIntoSlot(i, slotUrls[i] || PRIMARY_TABS[i]).catch(() => {}));
    }
    await Promise.all(jobs);
  }

  function animateStackedSlide(fromIdx, toIdx) {
    const fromSlot = slotElements[fromIdx];
    const toSlot = slotElements[toIdx];
    if (!fromSlot || !toSlot || fromIdx === toIdx) return;

    if (activeSlideCleanup) activeSlideCleanup();

    const dir = toIdx > fromIdx ? 1 : -1;
    slotElements.forEach((s, idx) => {
      if (idx !== fromIdx && idx !== toIdx) {
        s.classList.remove('is-active', 'is-sliding', 'is-sliding-out');
        s.style.transition = 'none';
        s.style.transform = 'translate3d(0%, 0, 0)';
      }
    });

    fromSlot.style.transition = 'none';
    fromSlot.style.transform = 'translate3d(0%, 0, 0)';
    fromSlot.classList.remove('is-active', 'is-sliding');
    fromSlot.classList.add('is-sliding-out');

    toSlot.style.transition = 'none';
    toSlot.style.transform = `translate3d(${dir * 100}%, 0, 0)`;
    toSlot.classList.remove('is-sliding', 'is-sliding-out');
    toSlot.classList.add('is-active');

    // Commit start transform on isolated contain:layout layer so animation begins on Frame 1
    window.getComputedStyle(toSlot).getPropertyValue('transform');

    fromSlot.style.transition = SLIDE_CURVE;
    toSlot.style.transition = SLIDE_CURVE;
    fromSlot.style.transform = `translate3d(${-dir * 100}%, 0, 0)`;
    toSlot.style.transform = 'translate3d(0%, 0, 0)';

    let finished = false;
    const cleanup = () => {
      if (finished) return;
      finished = true;
      clearTimeout(timerId);
      resetAllSlotStates(toIdx);
      if (activeSlideCleanup === cleanup) activeSlideCleanup = null;
    };
    activeSlideCleanup = cleanup;
    const timerId = setTimeout(cleanup, 340);
  }

  async function navigateTabSmooth(urlStr, pushHistory = true, forceReload = false) {
    if (!viewport || !track) {
      window.location.href = urlStr;
      return;
    }

    const targetUrl = new URL(urlStr, window.location.origin);
    const destKey = targetUrl.pathname + targetUrl.search;
    const baseKey = routeKey(targetUrl.pathname);
    const targetIdx = PRIMARY_TABS.indexOf(baseKey);

    const drawer = document.getElementById('mobile-drawer');
    if (drawer) drawer.classList.remove('is-open');

    if (!forceReload && destKey === currentRouteUrl && pushHistory) {
      const curPane = subpageOpen
        ? subpageSheet && subpageSheet.querySelector('.app-main')
        : slotElements[activeTabIdx] && slotElements[activeTabIdx].querySelector('.app-main');
      if (curPane) curPane.scrollTo({ top: 0, behavior: 'smooth' });
      return;
    }

    const mySerial = ++navSerial;
    if (pushHistory && destKey !== currentRouteUrl) {
      history.pushState({ vibesifyUrl: destKey }, '', destKey);
    }
    currentRouteUrl = destKey;

    if (targetIdx >= 0) {
      hasPrimaryHistory = true;
      const slot = slotElements[targetIdx];
      const needsLoad =
        forceReload ||
        slotDirty[targetIdx] ||
        !slot ||
        slot.getAttribute('data-loaded') !== 'true' ||
        (targetUrl.search && slotUrls[targetIdx] !== destKey) ||
        (!targetUrl.search && slotUrls[targetIdx] !== baseKey && slotUrls[targetIdx].includes('?'));

      if (needsLoad) {
        try {
          await loadIntoSlot(targetIdx, destKey);
        } catch (_err) {
          window.location.href = destKey;
          return;
        }
      }
      if (mySerial !== navSerial) return;

      const prevIdx = activeTabIdx;
      activeTabIdx = targetIdx;

      const pane = slot.querySelector('.app-main');
      updateMainId(pane);
      if (slotTitles[targetIdx]) document.title = slotTitles[targetIdx];

      const redirectInput = document.getElementById('signin-redirect-to');
      if (redirectInput) redirectInput.value = targetUrl.pathname;

      positionNavPill(true, targetUrl.pathname);

      if (subpageOpen && subpageSheet) {
        clearTimeout(subpageClearTimer);
        subpageSheet.style.transform = '';
        subpageSheet.classList.remove('is-open');
        subpageSheet.setAttribute('aria-hidden', 'true');
        subpageOpen = false;
        resetAllSlotStates(targetIdx);
        subpageClearTimer = setTimeout(() => {
          if (!subpageOpen && subpageSheet) {
            subpageSheet.innerHTML = '';
          }
        }, 400);
      } else if (prevIdx !== targetIdx) {
        animateStackedSlide(prevIdx, targetIdx);
      } else {
        resetAllSlotStates(targetIdx);
      }
      return;
    }

    // Secondary subpages (/share, /profile/...) present smoothly from bottom to top
    if (!subpageSheet) {
      window.location.href = destKey;
      return;
    }

    try {
      const data = await fetchParsedPage(destKey);
      if (mySerial !== navSerial) return;
      clearTimeout(subpageClearTimer);
      subpageSheet.style.transform = '';
      const wasOpen = subpageOpen;
      let pane = subpageSheet.querySelector('.app-main');
      if (!pane) {
        pane = document.createElement('section');
        pane.className = 'app-main';
        subpageSheet.appendChild(pane);
      }
      subpageSheet.setAttribute('data-hydrated', 'true');
      pane.setAttribute('data-page-path', destKey);
      pane.innerHTML = data.innerHTML;
      pane.scrollTop = 0;
      document.title = data.title;
      updateMainId(pane);
      if (window.htmx) window.htmx.process(pane);
      initPageWidgets(pane);

      if (!wasOpen) {
        subpageSheet.classList.remove('is-open');
        window.getComputedStyle(subpageSheet).getPropertyValue('transform');
        subpageSheet.setAttribute('aria-hidden', 'false');
        subpageSheet.classList.add('is-open');
      } else {
        pane.classList.remove('is-sheet-step');
        window.getComputedStyle(pane).getPropertyValue('transform');
        pane.classList.add('is-sheet-step');
      }
      subpageOpen = true;
      positionNavPill(true, targetUrl.pathname);
    } catch (_err) {
      window.location.href = destKey;
    }
  }

  window.closeSubpageSheet = function () {
    if (hasPrimaryHistory && window.history.length > 1) {
      window.history.back();
    } else {
      navigateTabSmooth(slotUrls[activeTabIdx] || PRIMARY_TABS[activeTabIdx] || '/', true);
    }
  };

  // Interactive 1:1 Touch Swipe + Trackpad Horizontal Swipe + Alt+Arrows
  (function initSwipePager() {
    let startX = 0;
    let startY = 0;
    let currentDx = 0;
    let startTime = 0;
    let tracking = false;
    let horizontalLocked = false;
    let dragNeighborIdx = -1;
    let dragDir = 0;

    document.addEventListener(
      'touchstart',
      (e) => {
        if (e.touches.length !== 1 || subpageOpen || !track || !viewport) {
          tracking = false;
          return;
        }
        const targetEl = e.target instanceof Element ? e.target : null;
        if (targetEl && targetEl.closest('.trending-rail, .prompt-chips, input, textarea, select, .mcard-tracklist, .modal-panel')) {
          tracking = false;
          return;
        }
        startX = e.touches[0].clientX;
        startY = e.touches[0].clientY;
        currentDx = 0;
        startTime = Date.now();
        tracking = true;
        horizontalLocked = false;
        dragNeighborIdx = -1;
        dragDir = 0;
      },
      { passive: true }
    );

    document.addEventListener(
      'touchmove',
      (e) => {
        if (!tracking || e.touches.length !== 1 || !track || !viewport) return;
        let dx = e.touches[0].clientX - startX;
        const dy = e.touches[0].clientY - startY;

        if (!horizontalLocked) {
          if (Math.abs(dy) > 14 && Math.abs(dy) > Math.abs(dx)) {
            tracking = false;
            return;
          }
          if (Math.abs(dx) > 14 && Math.abs(dx) > Math.abs(dy) * 1.25) {
            if (activeSlideCleanup) activeSlideCleanup();
            horizontalLocked = true;
            startX = e.touches[0].clientX;
            startTime = Date.now();
            dx = 0;
          }
        }

        if (!horizontalLocked) return;
        e.preventDefault();
        currentDx = dx;

        const dir = dx < 0 ? 1 : dx > 0 ? -1 : 0;
        const candidateIdx = activeTabIdx + dir;
        const hasNeighbor = dir !== 0 && candidateIdx >= 0 && candidateIdx < PRIMARY_TABS.length;
        const curSlot = slotElements[activeTabIdx];
        const vw = viewport.clientWidth || window.innerWidth;

        if (dir !== dragDir) {
          if (dragNeighborIdx >= 0 && slotElements[dragNeighborIdx]) {
            const oldN = slotElements[dragNeighborIdx];
            oldN.classList.remove('is-sliding');
            oldN.style.transition = 'none';
            oldN.style.transform = 'translate3d(0%, 0, 0)';
          }
          dragDir = dir;
          dragNeighborIdx = hasNeighbor ? candidateIdx : -1;
        }

        if (hasNeighbor) {
          const nSlot = slotElements[candidateIdx];
          if (curSlot) {
            curSlot.style.transition = 'none';
            curSlot.style.transform = `translate3d(${dx}px, 0, 0)`;
          }
          if (nSlot && nSlot.getAttribute('data-loaded') === 'true') {
            nSlot.classList.add('is-sliding');
            nSlot.style.transition = 'none';
            nSlot.style.transform = `translate3d(${dir * vw + dx}px, 0, 0)`;
          }
        } else if (curSlot) {
          curSlot.style.transition = 'none';
          curSlot.style.transform = `translate3d(${dx * 0.24}px, 0, 0)`;
        }
      },
      { passive: false }
    );

    function finishTouch(e) {
      if (!tracking) return;
      tracking = false;
      if (!horizontalLocked || !track || !viewport) return;
      horizontalLocked = false;

      const vw = viewport.clientWidth || window.innerWidth;
      const dt = Math.max(16, Date.now() - startTime);
      const vx = currentDx / dt;
      const curSlot = slotElements[activeTabIdx];
      const nSlot = dragNeighborIdx >= 0 ? slotElements[dragNeighborIdx] : null;

      let commitIdx = activeTabIdx;
      const passedThreshold = Math.abs(currentDx) > vw * 0.2 || (Math.abs(vx) > 0.34 && Math.abs(currentDx) > 32);

      if (e.type === 'touchend' && passedThreshold && nSlot && nSlot.getAttribute('data-loaded') === 'true') {
        commitIdx = dragNeighborIdx;
      }

      let finished = false;
      let timerId = null;

      if (commitIdx !== activeTabIdx && nSlot) {
        const committedDir = dragDir;
        activeTabIdx = commitIdx;
        const destUrl = slotUrls[commitIdx] || PRIMARY_TABS[commitIdx];
        currentRouteUrl = destUrl;
        history.pushState({ vibesifyUrl: destUrl }, '', destUrl);
        if (slotTitles[commitIdx]) document.title = slotTitles[commitIdx];
        updateMainId(nSlot.querySelector('.app-main'));
        positionNavPill(true, PRIMARY_TABS[commitIdx]);

        if (curSlot) {
          curSlot.style.transition = SNAP_CURVE;
          curSlot.style.transform = `translate3d(${-committedDir * 100}%, 0, 0)`;
        }
        nSlot.style.transition = SNAP_CURVE;
        nSlot.style.transform = 'translate3d(0%, 0, 0)';

        const cleanupCommit = () => {
          if (finished) return;
          finished = true;
          if (timerId) clearTimeout(timerId);
          resetAllSlotStates(commitIdx);
          if (activeSlideCleanup === cleanupCommit) activeSlideCleanup = null;
        };
        activeSlideCleanup = cleanupCommit;
        timerId = setTimeout(cleanupCommit, 340);
      } else {
        const revertDir = dragDir;
        if (curSlot) {
          curSlot.style.transition = SNAP_CURVE;
          curSlot.style.transform = 'translate3d(0%, 0, 0)';
        }
        if (nSlot) {
          nSlot.style.transition = SNAP_CURVE;
          nSlot.style.transform = `translate3d(${revertDir * 100}%, 0, 0)`;
        }

        const cleanupRevert = () => {
          if (finished) return;
          finished = true;
          if (timerId) clearTimeout(timerId);
          resetAllSlotStates(activeTabIdx);
          if (activeSlideCleanup === cleanupRevert) activeSlideCleanup = null;
        };
        activeSlideCleanup = cleanupRevert;
        timerId = setTimeout(cleanupRevert, 340);
      }

      dragNeighborIdx = -1;
      dragDir = 0;
    }

    document.addEventListener('touchend', finishTouch, { passive: true });
    document.addEventListener('touchcancel', finishTouch, { passive: true });

    // Laptop Trackpad Two-Finger Horizontal Swipe Support
    let wheelAccum = 0;
    let wheelResetTimer = null;
    let wheelCooldownUntil = 0;

    document.addEventListener(
      'wheel',
      (e) => {
        if (e.ctrlKey || subpageOpen || Date.now() < wheelCooldownUntil) return;
        const targetEl = e.target instanceof Element ? e.target : null;
        if (targetEl && targetEl.closest('.trending-rail, .prompt-chips, .modal-panel, .mcard-tracklist')) return;
        if (Math.abs(e.deltaX) <= Math.abs(e.deltaY) * 1.45 || Math.abs(e.deltaX) < 3) return;

        wheelAccum += e.deltaX;
        clearTimeout(wheelResetTimer);
        wheelResetTimer = setTimeout(() => {
          wheelAccum = 0;
        }, 160);

        if (Math.abs(wheelAccum) >= 65) {
          const nextIdx = activeTabIdx + (wheelAccum > 0 ? 1 : -1);
          wheelAccum = 0;
          if (nextIdx >= 0 && nextIdx < PRIMARY_TABS.length) {
            wheelCooldownUntil = Date.now() + 520;
            navigateTabSmooth(slotUrls[nextIdx] || PRIMARY_TABS[nextIdx], true);
          }
        }
      },
      { passive: true }
    );

    // Keyboard Alt + Left/Right tab switching & Escape closes active subpage sheet
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && subpageOpen) {
        const signinModal = document.getElementById('signin-modal');
        const dynModal = document.getElementById('modal-root');
        const modalVisible = (signinModal && signinModal.style.display === 'grid') || (dynModal && dynModal.children.length > 0);
        if (!modalVisible) {
          e.preventDefault();
          window.closeSubpageSheet();
          return;
        }
      }
      if (!e.altKey || subpageOpen || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
      const nextIdx = e.key === 'ArrowRight' ? activeTabIdx + 1 : activeTabIdx - 1;
      if (nextIdx >= 0 && nextIdx < PRIMARY_TABS.length) {
        e.preventDefault();
        navigateTabSmooth(slotUrls[nextIdx] || PRIMARY_TABS[nextIdx], true);
      }
    });
  })();

  // Intercept internal link clicks for instant zero-lag slide transitions
  document.addEventListener('click', (e) => {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const targetEl = e.target instanceof Element ? e.target : null;
    const anchor = targetEl ? targetEl.closest('a[href]') : null;
    if (!anchor) return;
    const href = anchor.getAttribute('href');
    if (!href || !href.startsWith('/')) return;
    if (anchor.hasAttribute('target') || anchor.hasAttribute('download')) return;
    if (anchor.hasAttribute('hx-get') || anchor.hasAttribute('hx-post')) return;

    e.preventDefault();
    navigateTabSmooth(href, true, anchor.hasAttribute('data-reload-subpage'));
  });

  window.addEventListener('popstate', () => {
    navigateTabSmooth(window.location.pathname + window.location.search, false);
  });

  // Sync comment counts, animate auth step transitions, & refresh stale sibling panes on HTMX mutations
  let pendingAuthOutgoing = null;
  let pendingAuthOldHeight = 0;

  document.body.addEventListener('htmx:beforeSwap', (evt) => {
    const target = evt.detail && evt.detail.target;
    if (target && target.id === 'auth-modal-viewport') {
      pendingAuthOldHeight = target.getBoundingClientRect().height;
      const curStep = target.querySelector('.auth-step-pane');
      if (curStep) {
        const clone = curStep.cloneNode(true);
        clone.removeAttribute('id');
        clone.querySelectorAll('[id]').forEach((el) => el.removeAttribute('id'));
        clone.classList.add('is-leaving');
        pendingAuthOutgoing = clone;
      }
    }
  });

  document.body.addEventListener('htmx:afterSwap', (evt) => {
    const target = evt.detail && evt.detail.target;
    if (target && target.id === 'modal-root') {
      const syncEl = target.querySelector('[data-comment-sync-id]');
      if (syncEl) {
        const fid = syncEl.getAttribute('data-comment-sync-id');
        const cnt = syncEl.getAttribute('data-comment-sync-count');
        document.querySelectorAll(`.comment-count-badge[data-comment-count="${fid}"]`).forEach((b) => {
          b.textContent = cnt;
        });
      }
    }
    if (target && target.id === 'auth-modal-viewport') {
      const newStep = target.querySelector('.auth-step-pane');
      const newH = newStep ? newStep.getBoundingClientRect().height : target.getBoundingClientRect().height;
      if (pendingAuthOutgoing) {
        const ghost = pendingAuthOutgoing;
        pendingAuthOutgoing = null;
        target.appendChild(ghost);
        setTimeout(() => ghost.remove(), 290);
      }
      if (pendingAuthOldHeight > 0 && newH > 0) {
        target.style.height = `${pendingAuthOldHeight}px`;
        window.getComputedStyle(target).getPropertyValue('height');
        target.style.height = `${newH}px`;
        setTimeout(() => {
          target.style.height = '';
        }, 340);
      }
      pendingAuthOldHeight = 0;
    }
  });

  document.body.addEventListener('htmx:afterRequest', (evt) => {
    const cfg = evt.detail && evt.detail.requestConfig;
    const verb = cfg && cfg.verb ? cfg.verb.toUpperCase() : '';
    const path = (cfg && cfg.path) || '';
    if (verb && verb !== 'GET' && evt.detail.successful && !path.startsWith('/htmx/vibebot/')) {
      for (let i = 0; i < PRIMARY_TABS.length; i++) {
        if (i !== 3 && (subpageOpen || i !== activeTabIdx)) {
          slotDirty[i] = true;
        }
      }
      refreshStaleSiblingSlots();
    }
  });

  // Smooth modal completion for Sign In -> Setup -> Profile without hard page flash
  async function syncNavbarAndSlotsAfterAuth() {
    try {
      const resp = await fetch('/', { credentials: 'same-origin' });
      if (!resp.ok) return;
      const html = await resp.text();
      const doc = new DOMParser().parseFromString(html, 'text/html');
      const freshActions = doc.querySelector('.navbar-actions');
      const liveActions = document.querySelector('.navbar-actions');
      if (freshActions && liveActions) {
        liveActions.innerHTML = freshActions.innerHTML;
        if (window.htmx) window.htmx.process(liveActions);
        applyTheme(localStorage.getItem(THEME_KEY) || 'dark');
        const bgMuted = document.body.classList.contains('bg-video-muted');
        const bgBtn = document.getElementById('bg-visual-toggle');
        if (bgBtn) bgBtn.style.opacity = bgMuted ? '0.45' : '1';
      }
      for (let i = 0; i < PRIMARY_TABS.length; i++) {
        loadIntoSlot(i, slotUrls[i] || PRIMARY_TABS[i]).catch(() => {});
      }
    } catch (_err) {
      // Ignore transient sync error
    }
  }

  document.body.addEventListener('vibesify:authComplete', async (evt) => {
    const redirectTo = (evt.detail && evt.detail.redirectTo) || '/';
    window.closeSignInModal();
    const setupGate = document.getElementById('setup-gate-modal');
    if (setupGate) {
      setupGate.classList.add('is-closing');
      setTimeout(() => setupGate.remove(), 230);
    }
    await syncNavbarAndSlotsAfterAuth();
    setTimeout(() => {
      navigateTabSmooth(redirectTo, true, true);
    }, 140);
  });

  // 4. Mobile Drawer & Modals
  window.toggleMobileNav = function () {
    const drawer = document.getElementById('mobile-drawer');
    if (drawer) drawer.classList.toggle('is-open');
  };
  let signinCloseTimer = null;
  window.openSignInModal = function () {
    const modal = document.getElementById('signin-modal');
    if (!modal) return;
    clearTimeout(signinCloseTimer);
    modal.classList.remove('is-closing');
    modal.style.display = 'grid';
  };
  window.closeSignInModal = function () {
    const modal = document.getElementById('signin-modal');
    if (!modal || modal.style.display === 'none') return;
    clearTimeout(signinCloseTimer);
    modal.classList.add('is-closing');
    signinCloseTimer = setTimeout(() => {
      modal.style.display = 'none';
      modal.classList.remove('is-closing');
    }, 220);
  };
  window.closeDynamicModal = function () {
    const root = document.getElementById('modal-root');
    if (!root) return;
    const bd = root.querySelector('.modal-backdrop');
    if (bd) {
      bd.classList.add('is-closing');
      setTimeout(() => { root.innerHTML = ''; }, 210);
    } else {
      root.innerHTML = '';
    }
  };

  // 5. Toast Notification System
  window.showVibeToast = function (message) {
    const stack = document.getElementById('toast-stack');
    if (!stack || !message) return;
    const el = document.createElement('div');
    el.className = 'toast-item';
    el.textContent = message;
    stack.appendChild(el);
    setTimeout(() => {
      el.style.opacity = '0';
      el.style.transition = 'opacity 0.25s ease';
      setTimeout(() => el.remove(), 260);
    }, 2600);
  };

  document.body.addEventListener('vibesify:toast', function (evt) {
    if (evt.detail && evt.detail.message) window.showVibeToast(evt.detail.message);
  });

  document.body.addEventListener('htmx:responseError', function (evt) {
    const detail = evt.detail || {};
    const xhr = detail.xhr;
    if (!xhr) return;
    if (xhr.status === 401) {
      window.openSignInModal();
      window.showVibeToast('Sign in first to interact.');
      return;
    }
    try {
      const parsed = JSON.parse(xhr.responseText);
      if (parsed.error) window.showVibeToast(parsed.error);
    } catch (_err) {
      window.showVibeToast('Request failed. Please try again.');
    }
  });

  // 6. Playlist Card Track Accordion (Smooth grid-template-rows slide + relative DOM targeting)
  window.toggleCardTracks = function (feedId, btnEl) {
    const card = btnEl.closest('.mcard');
    const panel = card ? card.querySelector('.mcard-tracklist') : null;
    if (!panel) return;
    const willOpen = !panel.classList.contains('is-open');

    const scope = card.closest('.app-main') || document;
    scope.querySelectorAll('.mcard-tracklist.is-open').forEach((other) => {
      if (other !== panel) other.classList.remove('is-open');
    });
    scope.querySelectorAll('.mcard-expand.is-expanded').forEach((otherBtn) => {
      if (otherBtn !== btnEl) {
        otherBtn.classList.remove('is-expanded');
        const otherLabel = otherBtn.querySelector('.expand-label');
        if (otherLabel) {
          const count = otherBtn.getAttribute('data-count') || '0';
          otherLabel.textContent = `Show Tracks (${count})`;
        }
      }
    });

    panel.classList.toggle('is-open', willOpen);
    btnEl.classList.toggle('is-expanded', willOpen);
    const label = btnEl.querySelector('.expand-label');
    if (label) {
      const count = btnEl.getAttribute('data-count') || '0';
      label.textContent = willOpen ? 'Hide Tracks' : `Show Tracks (${count})`;
    }

    if (willOpen && panel.getAttribute('data-needs-fetch') === 'true') {
      panel.setAttribute('data-needs-fetch', 'false');
      const bodyTarget = panel.querySelector('[data-tracklist-body]') || panel;
      if (window.htmx) {
        window.htmx.ajax('POST', `/htmx/feed/${feedId}/tracks`, { target: bodyTarget, swap: 'innerHTML' });
      }
    }
  };

  // 7. Floating Reaction Picker (Vector SVGs + Relative Card Target)
  const REACTIONS = [
    { key: 'fire', label: 'Fire', color: '#f97316', svg: '<path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/>' },
    { key: 'heart', label: 'Love', color: '#a855f7', svg: '<path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/>' },
    { key: 'music', label: 'Vibe', color: '#1db954', svg: '<path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/>' },
    { key: 'sparkles', label: 'Peak', color: '#eab308', svg: '<path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/>' },
    { key: 'headphones', label: 'Replay', color: '#3b82f6', svg: '<path d="M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 18 0v7a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3"/>' },
    { key: 'bolt', label: 'Heavy', color: '#ec4899', svg: '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>' },
  ];

  let activePicker = null;
  function removePicker() {
    if (activePicker) { activePicker.remove(); activePicker = null; }
  }
  document.addEventListener('mousedown', (e) => {
    const targetNode = e.target instanceof Node ? e.target : null;
    const targetEl = e.target instanceof Element ? e.target : null;
    if (activePicker && targetNode && !activePicker.contains(targetNode) && (!targetEl || !targetEl.closest('.react-trigger-btn'))) {
      removePicker();
    }
  });

  window.openReactionPicker = function (feedId, btnEl) {
    if (activePicker && activePicker.dataset.feedId === feedId) { removePicker(); return; }
    removePicker();

    const targetWrap = btnEl.closest('.mcard-wrap');
    const rect = btnEl.getBoundingClientRect();
    const picker = document.createElement('div');
    picker.className = 'reaction-picker-portal';
    picker.dataset.feedId = feedId;

    REACTIONS.forEach((item) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'reaction-icon-btn';
      b.title = item.label;
      b.style.color = item.color;
      b.innerHTML = `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${item.svg}</svg>`;
      b.onclick = function () {
        removePicker();
        if (window.htmx && targetWrap) {
          window.htmx.ajax('POST', `/htmx/feed/${feedId}/react`, {
            target: targetWrap,
            swap: 'outerHTML',
            values: { emoji: item.key },
          });
        }
      };
      picker.appendChild(b);
    });

    document.body.appendChild(picker);
    const pickerRect = picker.getBoundingClientRect();
    let left = rect.left + rect.width / 2 - pickerRect.width / 2;
    left = Math.max(10, Math.min(left, window.innerWidth - pickerRect.width - 10));
    let top = rect.top - pickerRect.height - 8;
    if (top < 10) top = rect.bottom + 8;

    picker.style.left = left + 'px';
    picker.style.top = top + 'px';
    activePicker = picker;
  };

  // 8. Explore Filter, Search History, Share & VibeBot/VibeClash Helpers
  const HISTORY_KEY = 'vibesify_search_history';
  function readSearchHistory() {
    try {
      const parsed = JSON.parse(localStorage.getItem(HISTORY_KEY) || '[]');
      return Array.isArray(parsed) ? parsed.filter((x) => typeof x === 'string') : [];
    } catch (_err) {
      return [];
    }
  }
  window.renderSearchHistory = function (root = document) {
    const strip = root.querySelector ? root.querySelector('#search-history-strip') : document.getElementById('search-history-strip');
    if (!strip) return;
    const items = readSearchHistory();
    strip.innerHTML = '';
    if (!items.length) return;

    const heading = document.createElement('span');
    heading.style.cssText = 'font-size:0.72rem;color:var(--muted);font-weight:700;text-transform:uppercase;letter-spacing:0.05em;';
    heading.textContent = 'Recent:';
    strip.appendChild(heading);

    items.forEach((term) => {
      const chip = document.createElement('span');
      chip.className = 'history-chip';
      chip.textContent = term + ' ';
      chip.addEventListener('click', () => window.applySearchTerm(term));

      const rm = document.createElement('button');
      rm.type = 'button';
      rm.textContent = '×';
      rm.style.cssText = 'border:none;background:none;color:var(--muted);cursor:pointer;padding:0';
      rm.addEventListener('click', (ev) => {
        ev.stopPropagation();
        window.removeSearchHistory(term);
      });
      chip.appendChild(rm);
      strip.appendChild(chip);
    });

    const clearBtn = document.createElement('button');
    clearBtn.type = 'button';
    clearBtn.textContent = 'Clear';
    clearBtn.style.cssText = 'border:none;background:none;color:#f87171;font-size:0.74rem;cursor:pointer;margin-left:auto;';
    clearBtn.addEventListener('click', () => window.clearSearchHistory());
    strip.appendChild(clearBtn);
  };
  window.saveSearchTerm = function (term) {
    const clean = (term || '').trim();
    if (!clean) return;
    const items = [clean, ...readSearchHistory().filter((x) => x !== clean)].slice(0, 8);
    localStorage.setItem(HISTORY_KEY, JSON.stringify(items));
    window.renderSearchHistory();
  };
  window.applySearchTerm = function (term) {
    const input = document.getElementById('explore-search-input');
    if (!input) return;
    input.value = term;
    if (window.htmx) window.htmx.trigger(input, 'search');
  };
  window.removeSearchHistory = function (term) {
    const items = readSearchHistory().filter((x) => x !== term);
    localStorage.setItem(HISTORY_KEY, JSON.stringify(items));
    window.renderSearchHistory();
  };
  window.clearSearchHistory = function () {
    localStorage.setItem(HISTORY_KEY, '[]');
    window.renderSearchHistory();
  };

  window.setExploreFilter = function (kind, value, btn) {
    const input = document.getElementById('filter-' + kind);
    if (input) input.value = value;
    const parent = btn.parentElement;
    if (parent) {
      Array.from(parent.querySelectorAll('.pill-btn')).forEach((b) => {
        const handler = b.getAttribute('onclick') || '';
        if (handler.includes(`'${kind}'`)) b.classList.remove('is-active');
      });
    }
    btn.classList.add('is-active');
    if (window.htmx) window.htmx.trigger('#explore-search-input', 'search');
  };

  window.fillSampleUrl = function (url) {
    const inp = document.getElementById('share-url-input');
    if (inp) inp.value = url;
  };

  window.pickClashTarget = function (username) {
    const inp = document.getElementById('clash-target-input');
    if (inp) inp.value = username;
  };

  const LANG_KEY = 'vibesify_ai_lang';
  window.getAiLang = function () { return localStorage.getItem(LANG_KEY) || 'EN'; };
  window.setAiLang = function (lang) {
    localStorage.setItem(LANG_KEY, lang);
    document.querySelectorAll('.lang-btn[data-lang]').forEach((btn) => {
      btn.classList.toggle('is-active', btn.dataset.lang === lang);
    });
    document.querySelectorAll('.ai-lang-input').forEach((hidden) => {
      hidden.value = lang;
    });
  };

  window.submitVibeBotForm = function (evt) {
    const input = document.getElementById('vibebot-input');
    const messages = document.getElementById('vibebot-messages');
    const historyField = document.getElementById('vibebot-history-json');
    if (!input || !messages) return;
    const text = input.value.trim();
    if (!text) { evt.preventDefault(); return; }

    const hist = [];
    messages.querySelectorAll('[data-chat-role]').forEach((el) => {
      hist.push({ role: el.dataset.chatRole, content: el.dataset.chatText || '' });
    });
    if (historyField) historyField.value = JSON.stringify(hist.slice(-8));

    const row = document.createElement('div');
    row.className = 'chat-bubble-row chat-bubble-row--user';
    row.dataset.chatRole = 'user';
    row.dataset.chatText = text;
    row.innerHTML = `<div class="chat-bubble">${escapeHtml(text)}</div>`;
    messages.appendChild(row);
    messages.scrollTop = messages.scrollHeight;
  };
  window.afterVibeBotReply = function () {
    const messages = document.getElementById('vibebot-messages');
    if (messages) messages.scrollTop = messages.scrollHeight;
  };
  window.usePromptChip = function (text) {
    const input = document.getElementById('vibebot-input');
    const form = document.getElementById('vibebot-form');
    if (!input || !form) return;
    input.value = text;
    if (window.htmx) window.htmx.trigger(form, 'submit');
  };
  window.clearVibeBotChat = function () {
    const messages = document.getElementById('vibebot-messages');
    if (!messages) return;
    const first = messages.firstElementChild;
    messages.innerHTML = '';
    if (first) messages.appendChild(first);
  };
  function escapeHtml(str) {
    const div = document.createElement('div');
    div.textContent = str;
    return div.innerHTML;
  }

  function initPageWidgets(scope = document) {
    window.renderSearchHistory(scope);
    window.setAiLang(window.getAiLang());

    const rail = scope.querySelector ? scope.querySelector('#trending-rail') : document.getElementById('trending-rail');
    if (rail && !rail.dataset.wheelBound) {
      rail.dataset.wheelBound = 'true';
      rail.addEventListener(
        'wheel',
        function (e) {
          if (rail.querySelector('.mcard-tracklist.is-open')) return;
          if (e.deltaY !== 0 && !e.shiftKey) {
            const atLeft = rail.scrollLeft <= 0 && e.deltaY < 0;
            const atRight = Math.abs(rail.scrollWidth - rail.clientWidth - rail.scrollLeft) <= 1 && e.deltaY > 0;
            if (!atLeft && !atRight) {
              e.preventDefault();
              rail.scrollLeft += e.deltaY;
            }
          }
        },
        { passive: false }
      );
    }

    const clashForm = scope.querySelector ? scope.querySelector('#vibeclash-form') : document.getElementById('vibeclash-form');
    const clashInp = scope.querySelector ? scope.querySelector('#clash-target-input') : document.getElementById('clash-target-input');
    if (
      clashForm &&
      clashInp &&
      clashForm.dataset.signedIn === 'true' &&
      clashInp.value.trim() &&
      !clashForm.dataset.autoSubmitted &&
      window.htmx
    ) {
      clashForm.dataset.autoSubmitted = 'true';
      setTimeout(() => window.htmx.trigger(clashForm, 'submit'), 80);
    }
  }
  initPageWidgets(document);
})();
