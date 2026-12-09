import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen as tauriListen, TauriEvent } from '@tauri-apps/api/event';
import { Icons } from './icons.js';

// Guard Tauri event subscriptions so browser-only previews degrade cleanly.
function listen(eventName, handler) {
  if (typeof window === 'undefined' || !window.__TAURI_INTERNALS__) {
    return Promise.resolve(() => {});
  }
  return tauriListen(eventName, handler).catch((err) => {
    console.warn(`Event listener failed for ${eventName}:`, err);
    return () => {};
  });
}

let wallpapers = [];
let installingItems = [];
let activeWallpaper = null;
let isPlaying = false;
let stagePreviewPaused = false;
let stageVideoReady = false;
let currentVolume = 0;
let currentMuted = true;
let currentSpeed = 1.0;
let currentQuality = 5;
let currentFps = 30;
let currentFillMode = 2;
let currentPanX = 0.0;
let currentPanY = 0.0;
let currentPausePolicy = 0;
let currentPauseDetection = 'individual';
let currentMainDisplayId = 0;
let currentInactiveBlur = false;
let currentInactiveBlack = false;
let currentRestartOnResume = false;
let currentBlurStrength = 32;
let currentBackendKey = 'kde';
let displays = [];
let searchQuery = '';
let currentSort = 'recent';
let pendingDeleteId = null;
let syncDebounceTimer = null;
let qualitySwitchTimer = null;
let triggerCloseFlowRef = null;

const QUALITY_PROFILES = {
  5: {
    badge: 'Q5',
    title: 'Q5: Native',
    desc: 'Plays untouched original files at native resolution, frame rate, and bitrate.',
  },
  4: {
    badge: 'Q4',
    title: 'Q4: 4K (max 2160p)',
    desc: 'High-definition 4K encoding (CRF 18, never upscales above source height).',
  },
  3: {
    badge: 'Q3',
    title: 'Q3: 1440p (max 1440p)',
    desc: 'Quad HD 1440p encoding (CRF 21). Balanced for 1440p monitors.',
  },
  2: {
    badge: 'Q2',
    title: 'Q2: 1080p (max 1080p)',
    desc: 'Full HD 1080p encoding (CRF 24) with low GPU overhead.',
  },
  1: {
    badge: 'Q1',
    title: 'Q1: 720p (max 720p)',
    desc: 'Downscaled 720p encoding (CRF 28) for minimum power draw on battery.',
  },
};

const POLICY_SHORT_LABELS = {
  0: 'Never',
  1: 'Fullscreen',
  2: 'Maximized',
  3: 'Any window',
  4: 'On battery',
};

const POLICY_LONG_LABELS = {
  0: 'Never pause (always play)',
  1: 'Fullscreen game or app',
  2: 'Maximized window',
  3: 'Any open window',
  4: 'On battery power',
};

const SCOPE_DESCRIPTIONS = {
  individual: 'Each monitor pauses independently when a window covers that screen.',
  main: 'All monitors pause and resume together based on activity on your main display.',
  all: 'Any matching window on any connected monitor pauses playback across all screens.',
};

const BACKEND_INFO = {
  kde_mpv: {
    short: 'Plasma MPV',
    title: 'KDE Plasma 6 (MPV Native)',
    desc: 'Embeds libmpv inside PlasmaShell underneath desktop icons with VA-API acceleration.',
  },
  kde: {
    short: 'Reborn',
    title: 'KDE Plasma 6 (Reborn)',
    desc: 'Runs QtMultimedia inside PlasmaShell beneath desktop icons.',
  },
  mpv: {
    short: 'mpvpaper',
    title: 'Standalone mpvpaper',
    desc: 'Runs on a Wayland layer-shell surface with zero-copy scanout. Covers desktop icons on Plasma.',
  },
};

const DEFAULT_THUMB_SVG =
  'data:image/svg+xml;utf8,<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180" viewBox="0 0 320 180" fill="%23151517"><rect width="320" height="180" fill="%23151517"/><rect x="100" y="50" width="120" height="80" rx="8" fill="%231F1F22"/><polygon points="152,78 152,102 174,90" fill="%23A1A1AA"/></svg>';

const prefersReducedMotion = () =>
  typeof window !== 'undefined' &&
  window.matchMedia &&
  window.matchMedia('(prefers-reduced-motion: reduce)').matches;

const tabBtns = document.querySelectorAll('.nav-tab');
const tabContents = {
  library: document.getElementById('tab-library'),
  displays: document.getElementById('tab-displays'),
  settings: document.getElementById('tab-settings'),
};

const mainContent = document.getElementById('main-content');
const windowDropOverlay = document.getElementById('window-drop-overlay');

const stageThumb = document.getElementById('stage-thumb');
const stageVideo = document.getElementById('stage-video');
const btnStagePreviewToggle = document.getElementById('btn-stage-preview-toggle');
const stageTitle = document.getElementById('stage-title');
const stageTelemetry = document.getElementById('stage-telemetry');
const btnStagePlay = document.getElementById('btn-stage-play');
const iconStagePlay = document.getElementById('icon-stage-play');
const labelStagePlay = document.getElementById('label-stage-play');
const btnStageStop = document.getElementById('btn-stage-stop');
const btnStageConfigure = document.getElementById('btn-stage-configure');
const stageEffectReadout = document.getElementById('stage-effect-readout');
const stageBlurRow = document.getElementById('stage-blur-row');
const stageBlurSlider = document.getElementById('stage-blur-slider');
const stageBlurVal = document.getElementById('stage-blur-val');
const stageBackendLabel = document.getElementById('stage-backend-label');
const stageQualityLabel = document.getElementById('stage-quality-label');
const stagePolicyLabel = document.getElementById('stage-policy-label');
const descFpsCap = document.getElementById('desc-fps-cap');

const libraryGrid = document.getElementById('library-grid');
const displaysList = document.getElementById('displays-list');
const displaysScopeDesc = document.getElementById('displays-scope-desc');
const searchLibraryInput = document.getElementById('search-library');
const selectLibrarySort = document.getElementById('select-library-sort');
const btnClearSearch = document.getElementById('btn-clear-search');
const btnOpenFolder = document.getElementById('btn-open-folder');
const btnOpenFolderSettings = document.getElementById('btn-open-folder-settings');
const btnClearCache = document.getElementById('btn-clear-cache');
const playerInfoJump = document.getElementById('player-info-jump');

const modalDeleteConfirm = document.getElementById('modal-delete-confirm');
const modalDeleteDesc = document.getElementById('modal-delete-desc');
const btnConfirmDelete = document.getElementById('btn-confirm-delete');
const btnCancelDelete = document.getElementById('btn-cancel-delete');
const btnCancelDeleteX = document.getElementById('btn-cancel-delete-x');
const modalStopConfirm = document.getElementById('modal-stop-confirm');

const nowPlayingThumb = document.getElementById('now-playing-thumb');
const nowPlayingTitle = document.getElementById('now-playing-title');
const nowPlayingSub = document.getElementById('now-playing-sub');
const btnTogglePlay = document.getElementById('btn-toggle-play');
const btnStopWp = document.getElementById('btn-stop-wp');
const selectSpeed = document.getElementById('select-speed');
const sliderQuality = document.getElementById('slider-quality');
const labelQualityVal = document.getElementById('label-quality-val');
const selectSizing = document.getElementById('select-sizing');
const selectPanX = document.getElementById('select-pan-x');
const selectPanY = document.getElementById('select-pan-y');
const btnResetPan = document.getElementById('btn-reset-pan');
const playerTimeDisplay = document.getElementById('player-time-display');
const playerQualityPill = document.getElementById('player-quality-pill');
const btnSizingToggle = document.getElementById('btn-sizing-toggle');
const sizingPopoverMenu = document.getElementById('sizing-popover-menu');
const sizingPopoverContainer = document.getElementById('sizing-popover-container');

const settingQualityTitle = document.getElementById('setting-quality-title');
const settingQualityDesc = document.getElementById('setting-quality-desc');
const settingFpsSelect = document.getElementById('setting-fps-select');
const settingPausePolicy = document.getElementById('setting-pause-policy');
const settingPauseScope = document.getElementById('setting-pause-scope');
const selectMainDisplayTop = document.getElementById('select-main-display-top');
const mainDisplayHint = document.getElementById('main-display-hint');
const hintMainDisplayName = document.getElementById('hint-main-display-name');
const linkConfigureDisplays = document.getElementById('link-configure-displays');
const btnResetDesktop = document.getElementById('btn-reset-desktop');
const btnCompressActive = document.getElementById('btn-compress-active');
const btnCompressAll = document.getElementById('btn-compress-all');
const cachingProgressContainer = document.getElementById('caching-progress-container');
const cachingProgressBar = document.getElementById('caching-progress-bar');
const cachingProgressCount = document.getElementById('caching-progress-count');
const cachingProgressDetail = document.getElementById('caching-progress-detail');
const cachingProgressTitle = document.getElementById('caching-progress-title');
const btnCancelCaching = document.getElementById('btn-cancel-caching');
const chkHardwareAccel = document.getElementById('chk-hardware-accel');
const chkInactiveBlur = document.getElementById('chk-inactive-blur');
const chkInactiveBlack = document.getElementById('chk-inactive-black');
const rowBlurStrength = document.getElementById('row-blur-strength');
const rngBlurStrength = document.getElementById('rng-blur-strength');
const lblBlurStrength = document.getElementById('lbl-blur-strength');
const chkRestartOnResume = document.getElementById('chk-restart-on-resume');
const settingBackend = document.getElementById('setting-backend');
const chkAutostart = document.getElementById('chk-autostart');
const chkStartMinimized = document.getElementById('chk-start-minimized');
const chkDebugWindow = document.getElementById('chk-debug-window');
const btnOpenDebugModal = document.getElementById('btn-open-debug-modal');
const modalDebugDiagnostics = document.getElementById('modal-debug-diagnostics');
const btnCloseDebugModal = document.getElementById('btn-close-debug-modal');
const btnCloseDebugModalX = document.getElementById('btn-close-debug-modal-x');
const btnRefreshDebugLogs = document.getElementById('btn-refresh-debug-logs');
const btnCopyDebugLogs = document.getElementById('btn-copy-debug-logs');
const debugDiagnosticsSummary = document.getElementById('debug-diagnostics-summary');
const debugLogsOutput = document.getElementById('debug-logs-output');

const btnImport = document.getElementById('btn-import');
const btnImportFolder = document.getElementById('btn-import-folder');

const modalCloseControls = document.getElementById('modal-close-controls');
const btnCloseDialogCancel = document.getElementById('btn-close-dialog-cancel');
const btnDialogCancelFooter = document.getElementById('btn-dialog-cancel-footer');
const btnOptTray = document.getElementById('btn-opt-tray');
const btnOptMinimize = document.getElementById('btn-opt-minimize');
const btnOptQuit = document.getElementById('btn-opt-quit');
const chkRememberCloseAction = document.getElementById('chk-remember-close-action');
const settingCloseBehavior = document.getElementById('setting-close-behavior');
const btnResetClosePref = document.getElementById('btn-reset-close-pref');

const modalBatchImport = document.getElementById('modal-batch-import');
const modalBatchStatus = document.getElementById('modal-batch-status');
const batchProgressLabel = document.getElementById('batch-progress-label');
const batchProgressPct = document.getElementById('batch-progress-pct');
const batchProgressFill = document.getElementById('batch-progress-fill');
const batchProgressCounts = document.getElementById('batch-progress-counts');
const batchSpinner = document.getElementById('batch-spinner');
const batchStatusText = document.getElementById('batch-status-text');
const btnBatchClose = document.getElementById('btn-batch-close');

function escapeHtml(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function showToast(message, type = 'info') {
  const container = document.getElementById('toast-container');
  if (!container) return;
  const toast = document.createElement('div');
  toast.className = `toast toast-${type}`;

  let iconSvg = Icons.info;
  if (type === 'success') iconSvg = Icons.check;
  else if (type === 'error') iconSvg = Icons.x;

  toast.innerHTML = `<span class="toast-icon">${iconSvg}</span><span>${escapeHtml(message)}</span>`;
  container.appendChild(toast);

  requestAnimationFrame(() => toast.classList.add('show'));

  setTimeout(() => {
    toast.classList.remove('show');
    setTimeout(() => toast.remove(), 250);
  }, 3200);
}

function getThumbnail(wp) {
  if (!wp) return DEFAULT_THUMB_SVG;
  if (wp.thumbnail_data && wp.thumbnail_data.length > 0) {
    return wp.thumbnail_data;
  }
  if (wp.thumbnail_path) {
    if (
      wp.thumbnail_path.startsWith('http://') ||
      wp.thumbnail_path.startsWith('https://') ||
      wp.thumbnail_path.startsWith('data:')
    ) {
      return wp.thumbnail_path;
    }
    return convertFileSrc(wp.thumbnail_path);
  }
  return DEFAULT_THUMB_SVG;
}

function formatDuration(secs) {
  if (!secs || Number.isNaN(secs) || secs <= 0) return '0:00';
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, '0')}`;
}

function formatNowPlayingSub(wp, playing) {
  if (!wp) return 'Select a wallpaper to play';
  const fmt = (wp.format || 'MP4').toUpperCase();
  const res = wp.resolution || 'HD';
  return playing ? `Playing (${fmt} / ${res})` : `Paused (${fmt} / ${res})`;
}

function updatePlayButtonUi(playing) {
  if (btnTogglePlay) {
    btnTogglePlay.innerHTML = playing ? Icons.pause : Icons.play;
    btnTogglePlay.setAttribute('aria-label', playing ? 'Pause wallpaper' : 'Play wallpaper');
    btnTogglePlay.title = playing ? 'Pause (Space)' : 'Play (Space)';
  }
  if (iconStagePlay) {
    iconStagePlay.innerHTML = playing ? Icons.pause : Icons.play;
  }
  if (labelStagePlay) {
    labelStagePlay.textContent = playing ? 'Pause' : 'Play';
  }
}

function updateStagePreviewToggleUi() {
  if (!btnStagePreviewToggle) return;
  if (!activeWallpaper || !stageVideoReady) {
    btnStagePreviewToggle.classList.add('hidden');
    return;
  }
  btnStagePreviewToggle.classList.remove('hidden');
  const paused = stagePreviewPaused || (stageVideo ? stageVideo.paused : true);
  btnStagePreviewToggle.textContent = paused ? 'Resume preview' : 'Pause preview';
  btnStagePreviewToggle.setAttribute(
    'aria-label',
    paused ? 'Resume preview motion' : 'Pause preview motion'
  );
}

function updateStagePreviewMedia() {
  if (!stageVideo || !btnStagePreviewToggle) return;

  if (!activeWallpaper || !activeWallpaper.file_path) {
    stageVideoReady = false;
    stageVideo.pause();
    stageVideo.classList.remove('is-ready');
    stageVideo.removeAttribute('src');
    stageVideo.dataset.activeSrc = '';
    stageVideo.load();
    updateStagePreviewToggleUi();
    return;
  }

  const nextSrc = convertFileSrc(activeWallpaper.file_path);
  if (stageVideo.dataset.activeSrc !== nextSrc) {
    stageVideoReady = false;
    stageVideo.classList.remove('is-ready');
    stageVideo.dataset.activeSrc = nextSrc;
    stageVideo.src = nextSrc;
    stageVideo.load();
    if (prefersReducedMotion()) {
      stagePreviewPaused = true;
    }
  }

  if (stagePreviewPaused) {
    stageVideo.pause();
    updateStagePreviewToggleUi();
    return;
  }

  const playPromise = stageVideo.play();
  if (playPromise && typeof playPromise.then === 'function') {
    playPromise
      .then(() => {
        stageVideoReady = true;
        stageVideo.classList.add('is-ready');
        updateStagePreviewToggleUi();
      })
      .catch(() => {
        stageVideoReady = false;
        stageVideo.classList.remove('is-ready');
        updateStagePreviewToggleUi();
      });
  }
}

function updateFpsCapDescription() {
  if (!descFpsCap) return;
  if (currentBackendKey === 'kde_mpv' || currentBackendKey === 'mpv') {
    descFpsCap.textContent = 'Caps live desktop playback frame rate and newly encoded Q1-Q4 variants.';
  } else {
    descFpsCap.textContent =
      'QtMultimedia plays files at their encoded rate. Applies when encoding Q1-Q4 variants, or switch to MPV Native for live capping.';
  }
}

function updateStageDeck() {
  if (stageQualityLabel) {
    const profile = QUALITY_PROFILES[currentQuality] || QUALITY_PROFILES[5];
    const isUncachedActive =
      activeWallpaper &&
      currentQuality < 5 &&
      !(activeWallpaper.cached_qualities || [5]).includes(currentQuality);
    stageQualityLabel.textContent = isUncachedActive ? `${profile.badge} (uncached)` : profile.badge;
  }
  if (stagePolicyLabel) {
    stagePolicyLabel.textContent = POLICY_SHORT_LABELS[currentPausePolicy] || 'Custom';
  }
  if (stageBackendLabel) {
    const info = BACKEND_INFO[currentBackendKey] || BACKEND_INFO.kde;
    stageBackendLabel.textContent = info.short;
  }

  if (!activeWallpaper) {
    if (stageThumb) {
      stageThumb.src = '/icons/128x128.png';
      stageThumb.classList.add('is-placeholder');
    }
    if (stageTitle) stageTitle.textContent = 'No wallpaper running';
    if (stageTelemetry) {
      stageTelemetry.textContent =
        'Select a video below or drop files anywhere in this window.';
    }
    updateStagePreviewMedia();
    return;
  }

  if (stageThumb) {
    stageThumb.src = getThumbnail(activeWallpaper);
    stageThumb.classList.remove('is-placeholder');
  }
  if (stageTitle) stageTitle.textContent = activeWallpaper.title;
  if (stageTelemetry) {
    const fmt = (activeWallpaper.format || 'MP4').toUpperCase();
    const res = activeWallpaper.resolution || 'HD';
    const dur = formatDuration(activeWallpaper.duration_secs);
    const fpsText = currentFps ? `${currentFps} FPS` : 'Native FPS';
    const stateLabel = isPlaying ? 'Playing' : 'Paused';
    stageTelemetry.textContent = `${stateLabel}  /  ${res}  /  ${fmt}  /  ${dur}  /  ${fpsText}`;
  }
  updateStagePreviewMedia();
}

function formatInactiveEffectSummary() {
  const parts = [];
  if (currentInactiveBlur) parts.push(`Blur (${currentBlurStrength}px)`);
  if (currentInactiveBlack) parts.push('Black');
  if (parts.length === 0) parts.push('Keep frame');
  if (currentRestartOnResume) parts.push('Restart');
  return parts.join(' + ');
}

function updateEffectControlsUi() {
  if (stageEffectReadout) stageEffectReadout.textContent = formatInactiveEffectSummary();

  const toggleStates = {
    blur: currentInactiveBlur,
    black: currentInactiveBlack,
    restart: currentRestartOnResume,
  };

  document.querySelectorAll('[data-toggle-effect]').forEach((btn) => {
    const key = btn.dataset.toggleEffect;
    const isOn = Boolean(toggleStates[key]);
    btn.classList.toggle('active', isOn);
    btn.setAttribute('aria-pressed', String(isOn));
  });

  if (chkInactiveBlur) chkInactiveBlur.checked = currentInactiveBlur;
  if (chkInactiveBlack) chkInactiveBlack.checked = currentInactiveBlack;
  if (chkRestartOnResume) chkRestartOnResume.checked = currentRestartOnResume;

  if (stageBlurRow) stageBlurRow.classList.toggle('hidden', !currentInactiveBlur);
  if (rowBlurStrength) rowBlurStrength.classList.toggle('hidden', !currentInactiveBlur);

  if (stageBlurSlider) stageBlurSlider.value = String(currentBlurStrength);
  if (rngBlurStrength) rngBlurStrength.value = String(currentBlurStrength);
  if (stageBlurVal) stageBlurVal.textContent = `${currentBlurStrength}px`;
  if (lblBlurStrength) lblBlurStrength.textContent = `${currentBlurStrength}px`;
}

function setInactiveBehavior(key, nextValue, shouldSync = true) {
  if (key === 'blur') currentInactiveBlur = Boolean(nextValue);
  else if (key === 'black') currentInactiveBlack = Boolean(nextValue);
  else if (key === 'restart') currentRestartOnResume = Boolean(nextValue);
  else return;

  updateEffectControlsUi();
  if (shouldSync) {
    syncPerformanceSettings();
    const labelMap = {
      blur: currentInactiveBlur ? `Soft blur enabled (${currentBlurStrength}px)` : 'Soft blur disabled',
      black: currentInactiveBlack ? 'Fade to black enabled' : 'Fade to black disabled',
      restart: currentRestartOnResume ? 'Restart from 0:00 on resume enabled' : 'Restart on resume disabled',
    };
    showToast(labelMap[key], 'info');
  }
}

function setBlurStrength(value, immediateSync = false) {
  const clamped = Math.max(1, Math.min(64, parseInt(value, 10) || 32));
  currentBlurStrength = clamped;
  updateEffectControlsUi();
  if (immediateSync) {
    if (syncDebounceTimer) clearTimeout(syncDebounceTimer);
    syncPerformanceSettings();
  } else {
    schedulePerformanceSync(120);
  }
}

function updateScopeControlsUi() {
  if (settingPauseScope) {
    settingPauseScope.value = currentPauseDetection;
  }
  document.querySelectorAll('.scope-segmented [data-scope-mode]').forEach((btn) => {
    const selected = btn.dataset.scopeMode === currentPauseDetection;
    btn.classList.toggle('active', selected);
    btn.setAttribute('aria-checked', String(selected));
  });
  if (displaysScopeDesc) {
    displaysScopeDesc.textContent =
      SCOPE_DESCRIPTIONS[currentPauseDetection] || SCOPE_DESCRIPTIONS.individual;
  }
  updateMainDisplayHint();
}

function renderStaticIcons() {
  const setIcon = (id, iconHtml) => {
    const el = document.getElementById(id);
    if (el) el.innerHTML = iconHtml;
  };

  setIcon('icon-drop-overlay', Icons.upload);
  setIcon('icon-import-slot', Icons.plus);
  setIcon('icon-import-folder-slot', Icons.folderPlus);
  setIcon('modal-batch-icon', Icons.folderPlus);
  setIcon('modal-debug-icon', Icons.terminal);
  setIcon('icon-folder-slot', Icons.folder);
  setIcon('icon-folder-settings-slot', Icons.folder);
  setIcon('icon-reset-desktop-slot', Icons.rotateCcw);
  setIcon('icon-debug-logs-slot', Icons.terminal);
  setIcon('icon-adjust-slot', Icons.sliders);
  setIcon('icon-clear-search-slot', Icons.x);
  setIcon('icon-tab-library', Icons.library);
  setIcon('icon-tab-displays', Icons.displays);
  setIcon('icon-tab-settings', Icons.settings);
  setIcon('icon-search-slot', Icons.search);
  setIcon('icon-compress-active-slot', Icons.optimize);
  setIcon('icon-compress-all-slot', Icons.gauge);
  setIcon('caching-progress-spinner', Icons.spinner);
  setIcon('icon-stage-stop', Icons.stop);
  setIcon('icon-stage-settings', Icons.sliders);
  setIcon('icon-win-min', Icons.winMin);
  setIcon('icon-win-max', Icons.winMax);
  setIcon('icon-win-close', Icons.winClose);

  updatePlayButtonUi(false);
  if (btnStopWp) btnStopWp.innerHTML = Icons.stop;
}

async function init() {
  renderStaticIcons();
  setupTabs();
  setupSettingsNav();
  setupSearch();
  setupLibraryGridDelegation();
  setupDisplaysDelegation();
  setupStageControls();
  setupMediaControls();
  setupGeometryControls();
  setupPerformanceControls();
  setupImportAndDrop();
  setupWindowControls();
  setupKeyboardShortcuts();
  setupStorageControls();
  setupAutostartControls();
  setupAppMenuControls();
  setupBackendControls();
  setupPlayerInfoJump();
  setupDeleteModal();

  updateEffectControlsUi();
  updateQualityUi(currentQuality);
  updateScopeControlsUi();
  updateFpsCapDescription();
  updateStageDeck();
  checkVariantCacheState();

  await refreshDisplays();
  await loadPerformanceSettings();
  await loadLibrary();
  await refreshCacheStats();
}

function switchTab(targetTab) {
  tabBtns.forEach((btn) => {
    const active = btn.getAttribute('data-tab') === targetTab;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-selected', String(active));
  });

  Object.keys(tabContents).forEach((tab) => {
    if (tabContents[tab]) {
      tabContents[tab].classList.toggle('hidden', tab !== targetTab);
    }
  });

  if (mainContent) mainContent.scrollTop = 0;

  if (targetTab === 'displays') {
    refreshDisplays();
  } else if (targetTab === 'settings') {
    refreshCacheStats();
  }
}

function setupTabs() {
  tabBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      switchTab(btn.getAttribute('data-tab'));
    });
  });
}

function setupSettingsNav() {
  const navItems = document.querySelectorAll('.settings-nav-item[data-scroll-target]');
  if (navItems.length === 0) return;

  const setActiveNav = (targetId) => {
    navItems.forEach((item) => {
      item.classList.toggle('active', item.dataset.scrollTarget === targetId);
    });
  };

  navItems.forEach((item) => {
    item.addEventListener('click', () => {
      const targetId = item.dataset.scrollTarget;
      const targetEl = document.getElementById(targetId);
      setActiveNav(targetId);
      if (targetEl) {
        targetEl.scrollIntoView({ behavior: prefersReducedMotion() ? 'auto' : 'smooth', block: 'start' });
      }
    });
  });

  if (mainContent && typeof IntersectionObserver !== 'undefined') {
    const bands = document.querySelectorAll('.settings-band[id]');
    const observer = new IntersectionObserver(
      (entries) => {
        const visible = entries
          .filter((entry) => entry.isIntersecting)
          .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
        if (visible.length > 0) {
          setActiveNav(visible[0].target.id);
        }
      },
      { root: mainContent, rootMargin: '-12% 0px -65% 0px', threshold: 0.05 }
    );
    bands.forEach((band) => observer.observe(band));
  }
}

function setupStageControls() {
  if (stageVideo) {
    stageVideo.addEventListener('loadeddata', () => {
      stageVideoReady = true;
      stageVideo.classList.add('is-ready');
      updateStagePreviewToggleUi();
    });
    stageVideo.addEventListener('playing', () => {
      stageVideoReady = true;
      stageVideo.classList.add('is-ready');
      updateStagePreviewToggleUi();
    });
    stageVideo.addEventListener('pause', () => {
      updateStagePreviewToggleUi();
    });
    stageVideo.addEventListener('error', () => {
      stageVideoReady = false;
      stageVideo.classList.remove('is-ready');
      updateStagePreviewToggleUi();
    });
  }

  if (stageThumb) {
    stageThumb.addEventListener('error', () => {
      if (stageThumb.src !== DEFAULT_THUMB_SVG) {
        stageThumb.src = DEFAULT_THUMB_SVG;
      }
    });
  }

  btnStagePreviewToggle?.addEventListener('click', () => {
    if (!stageVideo || !activeWallpaper) return;
    stagePreviewPaused = !stagePreviewPaused;
    if (stagePreviewPaused) {
      stageVideo.pause();
      updateStagePreviewToggleUi();
    } else {
      const playPromise = stageVideo.play();
      if (playPromise && typeof playPromise.then === 'function') {
        playPromise
          .then(() => {
            stageVideoReady = true;
            stageVideo.classList.add('is-ready');
            updateStagePreviewToggleUi();
          })
          .catch(() => {
            stagePreviewPaused = true;
            updateStagePreviewToggleUi();
          });
      }
    }
  });

  btnStagePlay?.addEventListener('click', () => {
    btnTogglePlay?.click();
  });

  btnStageStop?.addEventListener('click', () => {
    btnStopWp?.click();
  });

  btnStageConfigure?.addEventListener('click', () => {
    switchTab('settings');
  });
}

function setupSearch() {
  if (searchLibraryInput) {
    searchLibraryInput.addEventListener('input', (e) => {
      searchQuery = e.target.value.toLowerCase().trim();
      if (btnClearSearch) {
        btnClearSearch.classList.toggle('hidden', e.target.value.length === 0);
      }
      renderLibrary();
    });
  }

  if (btnClearSearch) {
    btnClearSearch.addEventListener('click', () => {
      if (searchLibraryInput) {
        searchLibraryInput.value = '';
        searchQuery = '';
        searchLibraryInput.focus();
      }
      btnClearSearch.classList.add('hidden');
      renderLibrary();
    });
  }

  if (selectLibrarySort) {
    selectLibrarySort.addEventListener('change', (e) => {
      currentSort = e.target.value;
      localStorage.setItem('library_sort', currentSort);
      renderLibrary();
    });
  }
}

function getMainDisplayName() {
  const found = displays.find((d) => d.id === currentMainDisplayId);
  return found ? found.name : `Display ${currentMainDisplayId + 1}`;
}

function updateMainDisplayHint() {
  if (!mainDisplayHint || !hintMainDisplayName) return;
  const isMain = currentPauseDetection === 'main';
  mainDisplayHint.classList.toggle('hidden', !isMain);
  if (isMain) {
    hintMainDisplayName.textContent = getMainDisplayName();
  }
}

async function refreshDisplays() {
  try {
    displays = await invoke('get_monitors');

    const primary = displays.find((d) => d.is_main);
    if (primary && localStorage.getItem('main_display_id') === null && currentMainDisplayId === 0) {
      currentMainDisplayId = primary.id;
    }

    renderDisplays();
    updateMainDisplayHint();
  } catch (e) {
    console.error('Failed to get monitors:', e);
    if (displaysList) {
      displaysList.innerHTML = `
        <div class="state-panel state-panel-error">
          <div class="state-panel-title">Could not detect displays</div>
          <p class="state-panel-sub">${escapeHtml(String(e))}</p>
          <div class="state-panel-actions">
            <button type="button" class="btn btn-surface btn-sm" data-action="retry-displays">Retry Detection</button>
          </div>
        </div>
      `;
    }
  }
}

function setupDisplaysDelegation() {
  if (displaysList) {
    displaysList.addEventListener('click', async (e) => {
      const btn = e.target.closest('button[data-action]');
      if (!btn) return;
      const action = btn.dataset.action;
      if (action === 'retry-displays') {
        await refreshDisplays();
        return;
      }
      const screenId = parseInt(btn.dataset.screenId, 10);
      if (Number.isNaN(screenId)) return;
      if (action === 'set-main') {
        await setAsMainDisplay(screenId);
      } else if (action === 'apply-display') {
        await applyToDisplay(screenId);
      }
    });
  }

  document.querySelectorAll('.scope-segmented [data-scope-mode]').forEach((btn) => {
    btn.addEventListener('click', async () => {
      const nextMode = btn.dataset.scopeMode;
      if (!nextMode || nextMode === currentPauseDetection) return;
      currentPauseDetection = nextMode;
      updateScopeControlsUi();
      await syncPerformanceSettings();
      const label =
        nextMode === 'main'
          ? `Main display (${getMainDisplayName()})`
          : nextMode === 'individual'
          ? 'Individual screens'
          : 'All screens';
      showToast(`Window scope set to ${label}`, 'info');
    });
  });
}

function renderDisplays() {
  if (!displaysList) return;

  if (selectMainDisplayTop) {
    selectMainDisplayTop.innerHTML = displays
      .map((d) => {
        const suffix = d.id === currentMainDisplayId ? ' (Main)' : '';
        return `<option value="${d.id}" ${d.id === currentMainDisplayId ? 'selected' : ''}>${escapeHtml(d.name)} (${escapeHtml(d.resolution)})${suffix}</option>`;
      })
      .join('');
  }

  if (displays.length === 0) {
    displaysList.innerHTML = `
      <div class="state-panel">
        <div class="state-panel-title">No active displays reported</div>
        <p class="state-panel-sub">Verify your Plasma or Wayland session is running and retry.</p>
        <div class="state-panel-actions">
          <button type="button" class="btn btn-surface btn-sm" data-action="retry-displays">Refresh Displays</button>
        </div>
      </div>
    `;
    return;
  }

  displaysList.innerHTML = displays
    .map((d) => {
      const isMain = d.id === currentMainDisplayId;
      return `
      <div class="monitor-card ${isMain ? 'is-main' : ''}">
        <div class="monitor-silhouette">
          <div class="monitor-bezel">
            <div class="monitor-bezel-top">
              <span class="monitor-connector">${escapeHtml(d.name)}</span>
              ${isMain ? '<span class="monitor-main-label">Main</span>' : `<span class="mono-readout">ID ${d.id}</span>`}
            </div>
            <div class="monitor-res-big">${escapeHtml(d.resolution)}</div>
            <div class="monitor-bezel-foot">
              <span>Output #${d.id}</span>
              <span>${isMain ? 'Window tracker' : 'Secondary output'}</span>
            </div>
          </div>
          <div class="monitor-stand-neck" aria-hidden="true"></div>
          <div class="monitor-stand-base" aria-hidden="true"></div>
        </div>
        <div class="monitor-actions">
          ${
            !isMain
              ? `<button type="button" class="btn btn-surface" data-action="set-main" data-screen-id="${d.id}">Set as Main</button>`
              : `<button type="button" class="btn btn-surface" disabled>Main Source</button>`
          }
          <button type="button" class="btn btn-primary" data-action="apply-display" data-screen-id="${d.id}">
            Apply Active
          </button>
        </div>
      </div>
    `;
    })
    .join('');
}

async function setAsMainDisplay(screenId) {
  currentMainDisplayId = screenId;
  const target = displays.find((d) => d.id === screenId);
  const targetName = target ? target.name : `Display ${screenId}`;

  try {
    await invoke('set_main_display', { displayId: screenId });
  } catch (err) {
    console.warn('Backend set_main_display error:', err);
  }
  localStorage.setItem('main_display_id', screenId.toString());
  renderDisplays();
  updateMainDisplayHint();
  showToast(`"${targetName}" set as main display source`, 'success');
}

async function applyToDisplay(screenId) {
  if (!activeWallpaper) {
    showToast('Select a wallpaper in your library first', 'info');
    return;
  }
  await applyWallpaper(activeWallpaper, screenId);
  showToast(`Applied "${activeWallpaper.title}" to display ${screenId}`, 'success');
}

function updateActivePlayerBadge(wp) {
  if (playerTimeDisplay) {
    playerTimeDisplay.textContent = wp && wp.duration_secs ? formatDuration(wp.duration_secs) : '0:00';
  }
  if (playerQualityPill) {
    const profile = QUALITY_PROFILES[currentQuality] || QUALITY_PROFILES[5];
    playerQualityPill.textContent = profile.badge;
  }
}

async function loadLibrary() {
  try {
    wallpapers = await invoke('get_wallpapers');
    try {
      const active = await invoke('get_active_wallpaper');
      if (active) {
        activeWallpaper = active;
        nowPlayingThumb.src = getThumbnail(active);
        nowPlayingTitle.textContent = active.title;
        const s = await invoke('get_performance_settings');
        const isPaused = s ? Boolean(s.is_paused) : false;
        isPlaying = !isPaused;
        nowPlayingSub.textContent = formatNowPlayingSub(active, isPlaying);
        updatePlayButtonUi(isPlaying);
        updateActivePlayerBadge(active);
      } else {
        activeWallpaper = null;
        updateActivePlayerBadge(null);
      }
    } catch (_) {}
    updateStageDeck();
    renderLibrary();
    checkVariantCacheState();
  } catch (e) {
    console.error('Failed to load wallpapers:', e);
    if (libraryGrid) {
      libraryGrid.innerHTML = `
        <div class="state-panel state-panel-error">
          <div class="state-panel-title">Failed to load wallpaper library</div>
          <p class="state-panel-sub">${escapeHtml(String(e))}</p>
          <div class="state-panel-actions">
            <button type="button" class="btn btn-surface btn-sm" data-action="retry-library">Retry</button>
          </div>
        </div>
      `;
    }
  }
}

function setupLibraryGridDelegation() {
  if (!libraryGrid) return;

  libraryGrid.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-action]');
    if (!btn) return;
    e.stopPropagation();

    const action = btn.dataset.action;
    const id = btn.dataset.id;
    if (action === 'retry-library') {
      loadLibrary();
    } else if (action === 'empty-import-files' && btnImport) {
      btnImport.click();
    } else if (action === 'empty-import-folder' && btnImportFolder) {
      btnImportFolder.click();
    } else if (action === 'clear-search' && btnClearSearch) {
      btnClearSearch.click();
    } else if (action === 'apply' && id) {
      handleApplyById(id);
    } else if (action === 'optimize' && id) {
      handleOptimizeById(id);
    } else if (action === 'delete' && id) {
      showDeleteConfirm(id);
    }
  });

  libraryGrid.addEventListener('dblclick', (e) => {
    const titleEl = e.target.closest('.card-title.editable');
    if (titleEl && titleEl.dataset.id) {
      e.stopPropagation();
      startInlineRename(titleEl.dataset.id);
      return;
    }
    const card = e.target.closest('.card[data-id]');
    if (card && !e.target.closest('button, input')) {
      handleApplyById(card.dataset.id);
    }
  });
}

function renderLibrary() {
  if (!libraryGrid) return;
  const combined = [...installingItems, ...wallpapers];
  const filtered = combined.filter((wp) => {
    if (!searchQuery) return true;
    return wp.title.toLowerCase().includes(searchQuery);
  });

  if (filtered.length === 0) {
    libraryGrid.innerHTML = `
      <div class="state-panel">
        <div class="state-panel-title">
          ${searchQuery ? 'No matching wallpapers found' : 'Your wallpaper library is empty'}
        </div>
        <p class="state-panel-sub">
          ${
            searchQuery
              ? 'Try another title or clear the search filter.'
              : 'Drop video files or a folder anywhere into this window, or pick files from disk.'
          }
        </p>
        <div class="state-panel-actions">
          ${
            searchQuery
              ? `<button type="button" class="btn btn-surface btn-sm" data-action="clear-search">Clear Filter</button>`
              : `<button type="button" class="btn btn-primary" data-action="empty-import-files">${Icons.plus} Select Files</button>
                 <button type="button" class="btn btn-surface" data-action="empty-import-folder">${Icons.folderPlus} Select Folder</button>`
          }
        </div>
      </div>
    `;
    return;
  }

  const sorted = [...filtered];
  if (currentSort === 'title-asc') {
    sorted.sort((a, b) => a.title.localeCompare(b.title));
  } else if (currentSort === 'title-desc') {
    sorted.sort((a, b) => b.title.localeCompare(a.title));
  } else if (currentSort === 'duration') {
    sorted.sort((a, b) => (b.duration_secs || 0) - (a.duration_secs || 0));
  } else if (currentSort === 'res') {
    const parseRes = (r) => {
      const parts = (r || '').split('x').map((n) => parseInt(n, 10) || 0);
      return (parts[0] || 0) * (parts[1] || 1);
    };
    sorted.sort((a, b) => parseRes(b.resolution) - parseRes(a.resolution));
  }

  libraryGrid.innerHTML = sorted
    .map((wp) => {
      const safeId = escapeHtml(wp.id);
      const safeTitle = escapeHtml(wp.title);
      const safeRes = escapeHtml(wp.resolution || 'HD');
      const safeFmt = escapeHtml((wp.format || 'MP4').toUpperCase());
      const thumbSrc = escapeHtml(getThumbnail(wp));
      const isInstalling = wp.isInstalling === true;
      const isActive = activeWallpaper && activeWallpaper.id === wp.id;

      if (isInstalling) {
        return `
        <div class="card" id="wp-card-${safeId}">
          <div class="card-thumbnail-wrapper is-installing" id="thumb-wrapper-${safeId}">
            <img src="${thumbSrc}" width="320" height="180" class="card-thumb" id="thumb-img-${safeId}" alt="${safeTitle}" />
            <div class="loading-bar-wrapper">
              <div class="loading-bar-line"></div>
            </div>
          </div>
          <div class="card-body">
            <div class="card-title">${safeTitle}</div>
            <div class="card-meta">Importing and extracting preview...</div>
            <div class="card-footer">
              <button type="button" class="btn btn-primary" disabled>
                ${Icons.spinner} Importing
              </button>
            </div>
          </div>
        </div>
      `;
      }

      const isCachedForLevel = (wp.cached_qualities || [5]).includes(currentQuality);
      const cachedVariants = (wp.cached_qualities || [5]).map((q) => `Q${q}`).join(' ');
      const videoUrl = escapeHtml(convertFileSrc(wp.file_path));

      return `
      <div class="card ${isActive ? 'active-wallpaper' : ''}" id="wp-card-${safeId}" data-id="${safeId}" title="Double-click card to apply">
        <div class="card-thumbnail-wrapper" id="thumb-wrapper-${safeId}">
          <img src="${thumbSrc}" width="320" height="180" class="card-thumb" id="thumb-img-${safeId}" alt="${safeTitle}" />
          <video class="card-video-preview" id="video-preview-${safeId}" data-src="${videoUrl}" width="320" height="180" muted loop playsinline preload="none"></video>
        </div>
        <div class="card-body">
          <div class="card-title editable" id="wp-title-${safeId}" data-id="${safeId}" title="Double-click title to rename">
            ${safeTitle}
          </div>
          <div class="card-meta">${safeRes} / ${safeFmt} / ${Math.round(wp.duration_secs || 0)}s / ${escapeHtml(cachedVariants)}</div>
          <div class="card-footer">
            <button type="button" class="btn ${isActive ? 'btn-active-state' : 'btn-surface'}" data-action="apply" data-id="${safeId}">
              ${isActive ? `${Icons.check} Active` : `${Icons.play} Apply`}
            </button>
            <div class="card-actions">
              <button type="button" class="btn btn-icon ${!isCachedForLevel ? 'btn-optimize-ready' : ''}" id="btn-opt-${safeId}" data-action="optimize" data-id="${safeId}" title="${!isCachedForLevel ? `Cache Q${currentQuality} variant` : `Q${currentQuality} cached`}" aria-label="${!isCachedForLevel ? `Cache Q${currentQuality} variant for ${safeTitle}` : `Q${currentQuality} variant cached for ${safeTitle}`}">
                ${Icons.optimize}
              </button>
              <button type="button" class="btn btn-icon" data-action="delete" data-id="${safeId}" title="Delete wallpaper" aria-label="Delete ${safeTitle}">
                ${Icons.trash}
              </button>
            </div>
          </div>
        </div>
      </div>
    `;
    })
    .join('');

  libraryGrid.querySelectorAll('.card-thumb').forEach((img) => {
    img.addEventListener('error', () => {
      if (img.src !== DEFAULT_THUMB_SVG) img.src = DEFAULT_THUMB_SVG;
    });
  });

  libraryGrid.querySelectorAll('.card').forEach((card) => {
    const video = card.querySelector('.card-video-preview');
    if (!video) return;

    video.addEventListener('error', () => {
      video.style.display = 'none';
    });

    card.addEventListener('mouseenter', () => {
      if (prefersReducedMotion()) return;
      if (!video.src && video.dataset.src) {
        video.src = video.dataset.src;
        video.load();
      }
      const playPromise = video.play();
      if (playPromise && typeof playPromise.then === 'function') {
        playPromise
          .then(() => video.classList.add('is-ready'))
          .catch(() => {});
      }
    });

    card.addEventListener('mouseleave', () => {
      video.classList.remove('is-ready');
      if (video.src) {
        video.pause();
        video.currentTime = 0;
      }
    });
  });
}

function startInlineRename(id) {
  const wp = wallpapers.find((w) => w.id === id);
  if (!wp) return;
  const titleEl = document.getElementById(`wp-title-${id}`);
  if (!titleEl || titleEl.querySelector('input')) return;

  const currentTitle = wp.title;
  const input = document.createElement('input');
  input.type = 'text';
  input.className = 'rename-input';
  input.id = `rename-input-${id}`;
  input.value = currentTitle;
  input.spellcheck = false;
  input.setAttribute('aria-label', 'Rename wallpaper');
  titleEl.textContent = '';
  titleEl.appendChild(input);

  input.focus();
  input.select();

  let committed = false;
  const finish = async (save) => {
    if (committed) return;
    committed = true;
    const newTitle = input.value.trim();
    if (save && newTitle && newTitle !== currentTitle) {
      try {
        const updated = await invoke('rename_wallpaper', { id, newTitle });
        wp.title = updated.title;
        titleEl.textContent = updated.title;
        if (activeWallpaper && activeWallpaper.id === id) {
          activeWallpaper.title = updated.title;
          nowPlayingTitle.textContent = updated.title;
          updateStageDeck();
        }
        showToast(`Renamed to "${updated.title}"`, 'info');
      } catch (err) {
        showToast(`Failed to rename: ${err}`, 'error');
        titleEl.textContent = currentTitle;
      }
    } else {
      titleEl.textContent = currentTitle;
    }
  };

  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      finish(true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      finish(false);
    }
  });

  input.addEventListener('blur', () => finish(true));
}

async function handleApplyById(id) {
  const wp = wallpapers.find((w) => w.id === id);
  if (wp) {
    await applyWallpaper(wp, null);
    showToast(`Applied "${wp.title}" to desktop`, 'success');
  }
}

async function handleOptimizeById(id) {
  const wp = wallpapers.find((w) => w.id === id);
  if (!wp) return;

  const cardThumbWrapper = document.getElementById(`thumb-wrapper-${id}`);
  if (cardThumbWrapper) {
    cardThumbWrapper.classList.add('is-installing');
    const loadingLine = document.createElement('div');
    loadingLine.className = 'loading-bar-wrapper';
    loadingLine.innerHTML = '<div class="loading-bar-line"></div>';
    cardThumbWrapper.appendChild(loadingLine);
  }

  try {
    const updated = await invoke('compress_wallpaper', {
      id,
      qualityLevel: currentQuality,
      targetFps: currentFps,
      forceReencode: true,
    });
    const idx = wallpapers.findIndex((w) => w.id === id);
    if (idx !== -1) wallpapers[idx] = updated;
    if (activeWallpaper && activeWallpaper.id === id) {
      activeWallpaper = updated;
      nowPlayingSub.textContent = formatNowPlayingSub(updated, isPlaying);
      updateStageDeck();
    }

    checkVariantCacheState();
    showToast(`Cached Q${currentQuality} for "${updated.title}"`, 'success');
    await refreshCacheStats();

    if (cardThumbWrapper) {
      const img = document.getElementById(`thumb-img-${id}`);
      if (img) img.src = getThumbnail(updated);
      cardThumbWrapper.classList.remove('is-installing');
      cardThumbWrapper.querySelector('.loading-bar-wrapper')?.remove();
    }
    setTimeout(() => renderLibrary(), 400);
  } catch (err) {
    showToast('Caching error: ' + err, 'error');
    if (cardThumbWrapper) {
      cardThumbWrapper.classList.remove('is-installing');
      cardThumbWrapper.querySelector('.loading-bar-wrapper')?.remove();
    }
  }
}

async function applyWallpaper(wp, screenId) {
  try {
    let targetWp = wp;
    if (currentQuality < 5 && (wp.cached_qualities || []).includes(currentQuality)) {
      try {
        // applyNow: false prevents firing two consecutive backend reloads.
        const switched = await invoke('switch_wallpaper_quality', {
          id: wp.id,
          qualityLevel: currentQuality,
          applyNow: false,
        });
        if (switched) {
          targetWp = switched;
          const idx = wallpapers.findIndex((w) => w.id === switched.id);
          if (idx !== -1) wallpapers[idx] = switched;
        }
      } catch (_) {}
    }

    await invoke('apply_wallpaper', {
      wallpaper: targetWp,
      screen: screenId !== null && screenId !== undefined ? screenId : null,
    });
    activeWallpaper = targetWp;
    isPlaying = true;

    nowPlayingThumb.src = getThumbnail(targetWp);
    nowPlayingTitle.textContent = targetWp.title;
    nowPlayingSub.textContent = formatNowPlayingSub(targetWp, true);
    updatePlayButtonUi(true);
    updateActivePlayerBadge(targetWp);
    updateStageDeck();

    checkVariantCacheState();
    renderLibrary();
  } catch (e) {
    showToast('Failed to set wallpaper: ' + e, 'error');
  }
}

function closeSizingPopover() {
  if (!sizingPopoverMenu || !btnSizingToggle) return;
  sizingPopoverMenu.classList.add('hidden');
  btnSizingToggle.classList.remove('active');
  btnSizingToggle.setAttribute('aria-expanded', 'false');
}

function setupMediaControls() {
  btnTogglePlay.addEventListener('click', async () => {
    if (!activeWallpaper) {
      if (wallpapers.length > 0) {
        await applyWallpaper(wallpapers[0], null);
      } else {
        showToast('Import a video to start playback', 'info');
      }
      return;
    }

    const nextPlaying = !isPlaying;
    isPlaying = nextPlaying;
    updatePlayButtonUi(nextPlaying);
    nowPlayingSub.textContent = formatNowPlayingSub(activeWallpaper, nextPlaying);
    updateStageDeck();
    renderLibrary();

    try {
      await invoke('set_playback_state', {
        isPaused: !nextPlaying,
        volume: currentVolume,
        isMuted: currentMuted,
        speed: parseFloat(selectSpeed.value) || currentSpeed,
      });
    } catch (e) {
      isPlaying = !nextPlaying;
      updatePlayButtonUi(isPlaying);
      nowPlayingSub.textContent = formatNowPlayingSub(activeWallpaper, isPlaying);
      updateStageDeck();
      renderLibrary();
      showToast('Failed to toggle playback: ' + e, 'error');
    }
  });

  const btnCancelStop = document.getElementById('btn-cancel-stop');
  const btnCancelStopX = document.getElementById('btn-cancel-stop-x');
  const btnConfirmStop = document.getElementById('btn-confirm-stop');

  const hideStopDialog = () => {
    if (modalStopConfirm) modalStopConfirm.classList.add('hidden');
  };

  btnCancelStop?.addEventListener('click', hideStopDialog);
  btnCancelStopX?.addEventListener('click', hideStopDialog);
  modalStopConfirm?.addEventListener('click', (e) => {
    if (e.target === modalStopConfirm) hideStopDialog();
  });

  btnConfirmStop?.addEventListener('click', async () => {
    hideStopDialog();
    try {
      await invoke('stop_wallpaper');
      activeWallpaper = null;
      isPlaying = false;
      nowPlayingThumb.src = '/icons/128x128.png';
      nowPlayingTitle.textContent = 'No Wallpaper Active';
      nowPlayingSub.textContent = 'Desktop restored to static wallpaper';
      updatePlayButtonUi(false);
      updateActivePlayerBadge(null);
      updateStageDeck();
      checkVariantCacheState();
      renderLibrary();
      showToast('Wallpaper stopped and desktop restored', 'info');
    } catch (e) {
      showToast('Failed to stop wallpaper: ' + e, 'error');
    }
  });

  btnStopWp.addEventListener('click', () => {
    if (modalStopConfirm) modalStopConfirm.classList.remove('hidden');
  });

  selectSpeed.addEventListener('change', async (e) => {
    currentSpeed = parseFloat(e.target.value) || 1.0;
    try {
      await invoke('set_playback_state', {
        isPaused: !isPlaying,
        volume: currentVolume,
        isMuted: currentMuted,
        speed: currentSpeed,
      });
      showToast(`Playback speed set to ${currentSpeed}x`, 'info');
    } catch (err) {
      showToast('Failed to set speed: ' + err, 'error');
    }
  });

  sliderQuality.addEventListener('input', (e) => {
    onQualityChanged(parseInt(e.target.value, 10), false);
  });
  sliderQuality.addEventListener('change', (e) => {
    const val = parseInt(e.target.value, 10);
    const profile = QUALITY_PROFILES[val] || QUALITY_PROFILES[5];
    showToast(`Quality profile set to ${profile.badge}`, 'info');
  });

  if (btnSizingToggle && sizingPopoverMenu) {
    btnSizingToggle.addEventListener('click', (e) => {
      e.stopPropagation();
      const isNowHidden = sizingPopoverMenu.classList.toggle('hidden');
      btnSizingToggle.classList.toggle('active', !isNowHidden);
      btnSizingToggle.setAttribute('aria-expanded', String(!isNowHidden));
    });

    document.addEventListener('click', (e) => {
      if (sizingPopoverContainer && !sizingPopoverContainer.contains(e.target)) {
        closeSizingPopover();
      }
    });
  }
}

function setPanSelectValue(selectEl, numVal) {
  if (!selectEl) return;
  const rounded = Math.round(numVal * 100);
  const str = rounded.toString();
  const existing = Array.from(selectEl.options).find((opt) => opt.value === str);
  if (existing) {
    selectEl.value = str;
  } else {
    const label = rounded > 0 ? `+${rounded}` : `${rounded}`;
    selectEl.add(new Option(label, str, true, true));
    selectEl.value = str;
  }
}

function setSpeedSelectValue(selectEl, speedVal) {
  if (!selectEl) return;
  const existing = Array.from(selectEl.options).find(
    (opt) => Math.abs(parseFloat(opt.value) - speedVal) < 0.001
  );
  if (existing) {
    selectEl.value = existing.value;
  } else {
    const str = speedVal.toString();
    selectEl.add(new Option(`${speedVal}x`, str, true, true));
    selectEl.value = str;
  }
}

function setupGeometryControls() {
  selectSizing.addEventListener('change', async (e) => {
    currentFillMode = parseInt(e.target.value, 10);
    await syncGeometry();
    const modes = ['Stretch', 'Fit Aspect', 'Fill / Zoom', 'Center'];
    showToast(`Display sizing set to ${modes[currentFillMode] || 'Custom'}`, 'info');
  });

  selectPanX.addEventListener('change', async (e) => {
    currentPanX = parseInt(e.target.value, 10) / 100.0;
    await syncGeometry();
  });

  selectPanY.addEventListener('change', async (e) => {
    currentPanY = parseInt(e.target.value, 10) / 100.0;
    await syncGeometry();
  });

  btnResetPan.addEventListener('click', async () => {
    currentPanX = 0.0;
    currentPanY = 0.0;
    selectPanX.value = '0';
    selectPanY.value = '0';
    await syncGeometry();
    showToast('Pan offset reset to center (0, 0)', 'info');
  });
}

async function syncGeometry() {
  try {
    await invoke('set_video_geometry', {
      fillMode: currentFillMode,
      panX: currentPanX,
      panY: currentPanY,
    });
  } catch (err) {
    showToast('Failed to update sizing: ' + err, 'error');
  }
}

function schedulePerformanceSync(delayMs = 120) {
  if (syncDebounceTimer) clearTimeout(syncDebounceTimer);
  syncDebounceTimer = setTimeout(() => {
    syncDebounceTimer = null;
    syncPerformanceSettings();
  }, delayMs);
}

function updateQualityUi(val) {
  const profile = QUALITY_PROFILES[val] || QUALITY_PROFILES[5];
  const isUncachedActive =
    activeWallpaper &&
    val < 5 &&
    !(activeWallpaper.cached_qualities || [5]).includes(val);

  if (sliderQuality) sliderQuality.value = String(val);
  if (labelQualityVal) labelQualityVal.textContent = profile.badge;
  if (playerQualityPill) playerQualityPill.textContent = profile.badge;
  if (stageQualityLabel) {
    stageQualityLabel.textContent = isUncachedActive ? `${profile.badge} (uncached)` : profile.badge;
  }
  if (settingQualityTitle) settingQualityTitle.textContent = profile.title;
  if (settingQualityDesc) {
    settingQualityDesc.textContent = isUncachedActive
      ? `${profile.desc} Not cached for the active wallpaper yet, currently playing source.`
      : profile.desc;
  }

  document.querySelectorAll('.q-step[data-quality]').forEach((btn) => {
    const selected = parseInt(btn.dataset.quality, 10) === val;
    btn.classList.toggle('active', selected);
    btn.setAttribute('aria-checked', String(selected));
  });
}

function onQualityChanged(val, announce = true) {
  currentQuality = val;
  updateQualityUi(val);
  checkVariantCacheState();

  if (announce) {
    const profile = QUALITY_PROFILES[val] || QUALITY_PROFILES[5];
    showToast(`Quality profile set to ${profile.badge}`, 'info');
  }

  if (qualitySwitchTimer) clearTimeout(qualitySwitchTimer);
  qualitySwitchTimer = setTimeout(async () => {
    qualitySwitchTimer = null;
    const isCachedActive =
      activeWallpaper && (activeWallpaper.cached_qualities || [5]).includes(currentQuality);

    if (isCachedActive) {
      try {
        const updated = await invoke('switch_wallpaper_quality', {
          id: activeWallpaper.id,
          qualityLevel: currentQuality,
          applyNow: true,
        });
        activeWallpaper = updated;
        const idx = wallpapers.findIndex((w) => w.id === updated.id);
        if (idx !== -1) wallpapers[idx] = updated;
        nowPlayingSub.textContent = formatNowPlayingSub(updated, isPlaying);
        updateStageDeck();
        checkVariantCacheState();
      } catch (e) {
        console.error('Failed to switch to cached variant:', e);
      }
    } else {
      await syncPerformanceSettings();
    }
  }, 150);
}

function setupPerformanceControls() {
  document.querySelectorAll('[data-toggle-effect]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const key = btn.dataset.toggleEffect;
      const currentVal =
        key === 'blur'
          ? currentInactiveBlur
          : key === 'black'
          ? currentInactiveBlack
          : currentRestartOnResume;
      setInactiveBehavior(key, !currentVal, true);
    });
  });

  chkInactiveBlur?.addEventListener('change', (e) => {
    setInactiveBehavior('blur', e.target.checked, true);
  });

  chkInactiveBlack?.addEventListener('change', (e) => {
    setInactiveBehavior('black', e.target.checked, true);
  });

  if (stageBlurSlider) {
    stageBlurSlider.addEventListener('input', (e) => setBlurStrength(e.target.value, false));
    stageBlurSlider.addEventListener('change', (e) => setBlurStrength(e.target.value, true));
  }
  if (rngBlurStrength) {
    rngBlurStrength.addEventListener('input', (e) => setBlurStrength(e.target.value, false));
    rngBlurStrength.addEventListener('change', (e) => setBlurStrength(e.target.value, true));
  }

  document.querySelectorAll('.q-step[data-quality]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const level = parseInt(btn.dataset.quality, 10);
      if (!Number.isNaN(level) && level !== currentQuality) {
        onQualityChanged(level, true);
      }
    });
  });

  settingFpsSelect.addEventListener('change', async (e) => {
    currentFps = parseInt(e.target.value, 10);
    updateStageDeck();
    await syncPerformanceSettings();
    showToast(`Frame rate cap set to ${currentFps === 0 ? 'Source native rate' : `${currentFps} FPS`}`, 'info');
  });

  settingPausePolicy.addEventListener('change', async (e) => {
    currentPausePolicy = parseInt(e.target.value, 10);
    updateStageDeck();
    await syncPerformanceSettings();
    showToast('Automatic pause rule saved', 'info');
  });

  chkHardwareAccel.addEventListener('change', async () => {
    await syncPerformanceSettings();
    showToast(`Hardware decoding ${chkHardwareAccel.checked ? 'enabled' : 'disabled'}`, 'info');
  });

  chkRestartOnResume?.addEventListener('change', (e) => {
    setInactiveBehavior('restart', e.target.checked, true);
  });

  settingPauseScope?.addEventListener('change', async () => {
    currentPauseDetection = settingPauseScope.value;
    updateScopeControlsUi();
    await syncPerformanceSettings();
    const label =
      currentPauseDetection === 'main'
        ? `Main display (${getMainDisplayName()})`
        : currentPauseDetection === 'individual'
        ? 'Individual screens'
        : 'All screens';
    showToast(`Window scope set to ${label}`, 'info');
  });

  selectMainDisplayTop?.addEventListener('change', async (e) => {
    await setAsMainDisplay(parseInt(e.target.value, 10));
  });

  linkConfigureDisplays?.addEventListener('click', () => {
    switchTab('displays');
  });

  btnResetDesktop?.addEventListener('click', async () => {
    try {
      await invoke('reset_desktop_wallpaper');
      activeWallpaper = null;
      isPlaying = false;
      nowPlayingThumb.src = '/icons/128x128.png';
      nowPlayingTitle.textContent = 'No Wallpaper Active';
      nowPlayingSub.textContent = 'Desktop restored to static wallpaper';
      updatePlayButtonUi(false);
      updateActivePlayerBadge(null);
      updateStageDeck();
      checkVariantCacheState();
      renderLibrary();
      showToast('Desktop reset to static wallpaper', 'success');
    } catch (err) {
      showToast('Failed to reset desktop: ' + err, 'error');
    }
  });

  function updateCachingProgressUI(payload) {
    if (!payload) return;
    if (cachingProgressContainer) cachingProgressContainer.classList.remove('hidden');
    if (cachingProgressBar) cachingProgressBar.style.width = `${payload.percent}%`;
    if (cachingProgressCount) cachingProgressCount.textContent = `${payload.current} / ${payload.total}`;
    if (cachingProgressDetail) {
      cachingProgressDetail.textContent =
        payload.status || `Encoding "${payload.title}" (Q${currentQuality}, ${payload.percent}%)...`;
    }
  }

  btnCompressActive.addEventListener('click', async () => {
    if (!activeWallpaper) {
      showToast('Play or select a wallpaper first to cache a variant', 'info');
      return;
    }
    btnCompressActive.disabled = true;
    const origHtml = btnCompressActive.innerHTML;
    btnCompressActive.innerHTML = `${Icons.spinner} <span>Encoding Q${currentQuality}...</span>`;

    try {
      const updated = await invoke('compress_wallpaper', {
        id: activeWallpaper.id,
        qualityLevel: currentQuality,
        targetFps: currentFps,
        forceReencode: true,
      });
      activeWallpaper = updated;
      const idx = wallpapers.findIndex((w) => w.id === updated.id);
      if (idx !== -1) wallpapers[idx] = updated;

      checkVariantCacheState();
      renderLibrary();
      showToast(`Cached Q${currentQuality} for "${activeWallpaper.title}"`, 'success');
      await refreshCacheStats();
    } catch (err) {
      showToast('Compression error: ' + err, 'error');
    } finally {
      btnCompressActive.disabled = false;
      btnCompressActive.innerHTML = origHtml;
      checkVariantCacheState();
    }
  });

  btnCompressAll.addEventListener('click', async () => {
    if (wallpapers.length === 0) {
      showToast('No wallpapers in library to cache', 'info');
      return;
    }
    if (currentQuality === 5) {
      showToast('Native Q5 uses original source files directly', 'info');
      return;
    }

    const uncachedCount = wallpapers.filter(
      (w) => !(w.cached_qualities || [5]).includes(currentQuality)
    ).length;

    if (uncachedCount === 0) {
      showToast(`All library items already have Q${currentQuality} cached`, 'info');
      return;
    }

    btnCompressAll.disabled = true;
    const origHtml = btnCompressAll.innerHTML;
    btnCompressAll.innerHTML = `${Icons.spinner} <span>Encoding...</span>`;

    if (cachingProgressContainer) {
      cachingProgressContainer.classList.remove('hidden');
      if (cachingProgressBar) cachingProgressBar.style.width = '0%';
      if (cachingProgressCount) cachingProgressCount.textContent = `0 / ${uncachedCount}`;
      if (cachingProgressTitle) cachingProgressTitle.textContent = `Caching Q${currentQuality} variants...`;
      if (cachingProgressDetail) cachingProgressDetail.textContent = 'Starting parallel transcoding workers...';
      if (btnCancelCaching) btnCancelCaching.disabled = false;
    }

    try {
      const res = await invoke('compress_all_wallpapers', {
        qualityLevel: currentQuality,
        targetFps: currentFps,
      });

      wallpapers = await invoke('get_wallpapers');
      if (activeWallpaper) {
        const foundActive = wallpapers.find((w) => w.id === activeWallpaper.id);
        if (foundActive) activeWallpaper = foundActive;
      }

      checkVariantCacheState();
      renderLibrary();
      await refreshCacheStats();

      if (res && res.cancelled) {
        showToast(`Batch caching cancelled (${res.success_count} finished)`, 'info');
      } else {
        showToast(`Cached Q${currentQuality} for ${res.success_count} wallpaper(s)`, 'success');
      }
    } catch (err) {
      showToast('Batch caching error: ' + err, 'error');
    } finally {
      if (cachingProgressBar) cachingProgressBar.style.width = '100%';
      if (cachingProgressCount) cachingProgressCount.textContent = `${uncachedCount} / ${uncachedCount}`;
      if (cachingProgressDetail) cachingProgressDetail.textContent = 'Batch encoding complete.';
      btnCompressAll.disabled = false;
      btnCompressAll.innerHTML = origHtml;
      checkVariantCacheState();
      setTimeout(() => {
        if (cachingProgressContainer) cachingProgressContainer.classList.add('hidden');
      }, 2500);
    }
  });

  btnCancelCaching?.addEventListener('click', async () => {
    try {
      await invoke('cancel_batch_compression');
      if (cachingProgressDetail) {
        cachingProgressDetail.textContent = 'Cancellation requested, draining workers...';
      }
      btnCancelCaching.disabled = true;
    } catch (err) {
      console.error('Failed to cancel batch compression:', err);
    }
  });

  listen('caching-progress', (event) => updateCachingProgressUI(event.payload));

  listen('wallpaper-cached', (event) => {
    const payload = event.payload;
    if (!payload) return;
    const wp = wallpapers.find((w) => w.id === payload.id);
    if (wp) {
      if (!wp.cached_qualities) wp.cached_qualities = [5];
      if (!wp.cached_qualities.includes(payload.quality_level)) {
        wp.cached_qualities.push(payload.quality_level);
        wp.cached_qualities.sort();
      }
    }
    checkVariantCacheState();
  });

  listen('wallpaper-playback-changed', (event) => {
    const payload = event.payload;
    if (!payload) return;
    isPlaying = !payload.is_paused;
    updatePlayButtonUi(isPlaying);
    if (activeWallpaper) {
      nowPlayingSub.textContent = formatNowPlayingSub(activeWallpaper, isPlaying);
      updateActivePlayerBadge(activeWallpaper);
    }
    updateStageDeck();
    renderLibrary();
  });

  listen('wallpaper-stopped', () => {
    activeWallpaper = null;
    isPlaying = false;
    nowPlayingThumb.src = '/icons/128x128.png';
    nowPlayingTitle.textContent = 'No Wallpaper Active';
    nowPlayingSub.textContent = 'Desktop restored to static wallpaper';
    updatePlayButtonUi(false);
    updateActivePlayerBadge(null);
    updateStageDeck();
    checkVariantCacheState();
    renderLibrary();
  });

  chkDebugWindow?.addEventListener('change', async (e) => {
    const enabled = e.target.checked;
    try {
      await invoke('set_debug_enabled', { enabled });
      showToast(
        enabled ? 'Desktop debug overlay enabled' : 'Desktop debug overlay disabled',
        'info'
      );
    } catch (err) {
      chkDebugWindow.checked = !enabled;
      showToast('Failed to toggle debug overlay: ' + err, 'error');
    }
  });

  const hideDebugModal = () => {
    if (modalDebugDiagnostics) modalDebugDiagnostics.classList.add('hidden');
  };

  const loadDebugDiagnostics = async () => {
    if (!debugDiagnosticsSummary || !debugLogsOutput) return;
    try {
      debugLogsOutput.textContent = 'Fetching engine logs...';
      const [backend, logs] = await Promise.all([
        invoke('get_wallpaper_backend').catch(() => currentBackendKey),
        invoke('get_engine_logs').catch((e) => 'Failed to query logs: ' + e),
      ]);

      const inactiveEffect = formatInactiveEffectSummary();

      const backendInfo = BACKEND_INFO[backend] || { title: backend };

      const items = [
        { label: 'Active Backend', value: backendInfo.title },
        { label: 'Playback Status', value: isPlaying ? 'Playing' : 'Paused / Idle' },
        { label: 'Active Wallpaper', value: activeWallpaper ? activeWallpaper.title : 'None' },
        { label: 'Pause Rule', value: POLICY_LONG_LABELS[currentPausePolicy] || String(currentPausePolicy) },
        { label: 'Window Scope', value: currentPauseDetection },
        { label: 'Inactive Effect', value: inactiveEffect },
        { label: 'Hardware Decode', value: chkHardwareAccel?.checked ? 'Enabled (VA-API)' : 'Software' },
        { label: 'Frame Rate Cap', value: currentFps ? `${currentFps} FPS` : 'Source native' },
      ];

      debugDiagnosticsSummary.innerHTML = items
        .map(
          (it) => `
        <div class="diagnostics-item">
          <div class="diagnostics-item-label">${escapeHtml(it.label)}</div>
          <div class="diagnostics-item-value">${escapeHtml(it.value)}</div>
        </div>
      `
        )
        .join('');

      debugLogsOutput.textContent = logs || 'No recent engine logs found.';
      debugLogsOutput.scrollTop = debugLogsOutput.scrollHeight;
    } catch (err) {
      debugLogsOutput.textContent = 'Error loading diagnostics: ' + err;
    }
  };

  btnOpenDebugModal?.addEventListener('click', () => {
    if (modalDebugDiagnostics) {
      modalDebugDiagnostics.classList.remove('hidden');
      loadDebugDiagnostics();
    }
  });

  btnCloseDebugModal?.addEventListener('click', hideDebugModal);
  btnCloseDebugModalX?.addEventListener('click', hideDebugModal);
  modalDebugDiagnostics?.addEventListener('click', (e) => {
    if (e.target === modalDebugDiagnostics) hideDebugModal();
  });
  btnRefreshDebugLogs?.addEventListener('click', loadDebugDiagnostics);
  btnCopyDebugLogs?.addEventListener('click', async () => {
    if (!debugLogsOutput) return;
    try {
      await navigator.clipboard.writeText(debugLogsOutput.textContent);
      showToast('Diagnostics logs copied to clipboard', 'success');
    } catch (_) {
      showToast('Failed to copy logs to clipboard', 'error');
    }
  });
}

function updateLibraryOptimizeButtons() {
  wallpapers.forEach((wp) => {
    const isCachedForLevel = (wp.cached_qualities || [5]).includes(currentQuality);
    const optBtn = document.getElementById(`btn-opt-${wp.id}`);
    if (!optBtn) return;
    optBtn.classList.toggle('btn-optimize-ready', !isCachedForLevel);
    optBtn.setAttribute(
      'title',
      !isCachedForLevel ? `Cache Q${currentQuality} variant` : `Q${currentQuality} cached`
    );
  });
}

function checkVariantCacheState() {
  const isNative = currentQuality === 5;

  if (btnCompressActive) {
    const labelSpan = btnCompressActive.querySelector('span:last-child');
    btnCompressActive.classList.remove('btn-optimize-ready', 'btn-primary');
    btnCompressActive.classList.add('btn-surface');

    if (isNative) {
      btnCompressActive.disabled = true;
      if (labelSpan) labelSpan.textContent = 'Q5 uses original source';
    } else if (!activeWallpaper) {
      btnCompressActive.disabled = true;
      if (labelSpan) labelSpan.textContent = `Cache Active Q${currentQuality}`;
    } else {
      btnCompressActive.disabled = false;
      const isCached = (activeWallpaper.cached_qualities || [5]).includes(currentQuality);
      if (!isCached) {
        btnCompressActive.classList.remove('btn-surface');
        btnCompressActive.classList.add('btn-primary');
        if (labelSpan) labelSpan.textContent = `Cache Active Q${currentQuality}`;
      } else {
        if (labelSpan) labelSpan.textContent = `Re-encode Active Q${currentQuality}`;
      }
    }
  }

  const uncachedCount = wallpapers.filter(
    (w) => !(w.cached_qualities || [5]).includes(currentQuality)
  ).length;
  if (btnCompressAll) {
    const labelSpanAll = btnCompressAll.querySelector('span:last-child');
    btnCompressAll.classList.toggle('btn-optimize-ready', !isNative && uncachedCount > 0);
    btnCompressAll.disabled = isNative || wallpapers.length === 0 || uncachedCount === 0;
    if (labelSpanAll) {
      if (isNative) {
        labelSpanAll.textContent = 'Library Q5 uses source files';
      } else if (uncachedCount > 0) {
        labelSpanAll.textContent = `Cache Library (${uncachedCount} pending Q${currentQuality})`;
      } else {
        labelSpanAll.textContent = `All Library Cached (Q${currentQuality})`;
      }
    }
  }

  updateQualityUi(currentQuality);
  updateLibraryOptimizeButtons();
}

async function loadPerformanceSettings() {
  try {
    const s = await invoke('get_performance_settings');
    currentQuality = s.quality_level || 5;
    currentFps = s.target_fps !== undefined ? s.target_fps : 30;
    currentFillMode = s.fill_mode !== undefined ? s.fill_mode : 2;
    currentPanX = s.pan_x !== undefined ? s.pan_x : 0.0;
    currentPanY = s.pan_y !== undefined ? s.pan_y : 0.0;
    currentPausePolicy = s.pause_policy !== undefined ? s.pause_policy : 0;
    currentSpeed = s.speed !== undefined ? s.speed : 1.0;
    currentVolume = s.volume !== undefined ? s.volume : 0;
    currentMuted = s.is_muted !== undefined ? s.is_muted : true;

    updateQualityUi(currentQuality);

    settingFpsSelect.value = currentFps.toString();
    settingPausePolicy.value = currentPausePolicy.toString();
    selectSizing.value = currentFillMode.toString();
    setPanSelectValue(selectPanX, currentPanX);
    setPanSelectValue(selectPanY, currentPanY);
    setSpeedSelectValue(selectSpeed, currentSpeed);
    chkHardwareAccel.checked = Boolean(s.hardware_accel);

    currentBlurStrength = s.blur_strength !== undefined ? s.blur_strength : 32;
    currentInactiveBlack = Boolean(s.inactive_black_screen);
    currentInactiveBlur = Boolean(s.inactive_blur);
    currentRestartOnResume = Boolean(s.restart_on_resume);
    updateEffectControlsUi();

    if (chkStartMinimized && s.start_minimized !== undefined) {
      chkStartMinimized.checked = Boolean(s.start_minimized);
    }
    if (chkDebugWindow && s.debug_enabled !== undefined) {
      chkDebugWindow.checked = Boolean(s.debug_enabled);
    }
    if (s.main_display_id !== undefined) {
      currentMainDisplayId = s.main_display_id;
    } else {
      const savedMain = localStorage.getItem('main_display_id');
      if (savedMain !== null) currentMainDisplayId = parseInt(savedMain, 10);
    }

    if (s.pause_detection_mode) {
      currentPauseDetection = s.pause_detection_mode;
    } else if (s.pause_per_monitor !== undefined) {
      currentPauseDetection = s.pause_per_monitor ? 'individual' : 'all';
    }
    updateScopeControlsUi();

    const savedSort = localStorage.getItem('library_sort') || 'recent';
    currentSort = savedSort;
    if (selectLibrarySort) selectLibrarySort.value = savedSort;

    updateStageDeck();
  } catch (e) {
    console.error('Failed to load performance settings:', e);
  }
}

async function syncPerformanceSettings() {
  try {
    await invoke('update_performance_settings', {
      qualityLevel: currentQuality,
      targetFps: currentFps,
      pauseOnFullscreen: currentPausePolicy !== 0,
      pausePolicy: currentPausePolicy,
      hardwareAccel: chkHardwareAccel.checked,
      inactiveBlackScreen: currentInactiveBlack,
      inactiveBlur: currentInactiveBlur,
      blurStrength: currentBlurStrength,
      restartOnResume: currentRestartOnResume,
      pausePerMonitor: currentPauseDetection === 'individual',
      pauseDetectionMode: currentPauseDetection,
      mainDisplayId: currentMainDisplayId,
      debugEnabled: chkDebugWindow ? chkDebugWindow.checked : false,
    });
  } catch (err) {
    console.error('Failed to sync performance settings:', err);
    showToast('Failed to apply settings: ' + err, 'error');
  }
}

function setupImportAndDrop() {
  listen('batch-import-progress', (event) => {
    const payload = event.payload;
    if (!payload) return;
    if (batchProgressFill) batchProgressFill.style.width = `${payload.percent}%`;
    if (batchProgressPct) batchProgressPct.textContent = `${payload.percent}%`;
    if (batchProgressLabel) batchProgressLabel.textContent = payload.filename || 'Processing...';
    if (batchProgressCounts) batchProgressCounts.textContent = `${payload.current} / ${payload.total}`;
    if (batchStatusText) batchStatusText.textContent = payload.status || 'Importing';
  });

  async function handleImportSingleFilePath(p) {
    const filename = p.split('/').pop().replace(/\.[^/.]+$/, '');
    const tempItem = {
      id: 'temp_' + Date.now() + '_' + Math.random().toString(36).slice(2, 6),
      title: filename,
      thumbnail_data: DEFAULT_THUMB_SVG,
      format: p.split('.').pop() || 'mp4',
      duration_secs: 0,
      resolution: 'Importing...',
      isInstalling: true,
      cached_qualities: [5],
    };
    installingItems.unshift(tempItem);
    renderLibrary();

    invoke('get_quick_preview', { sourcePath: p })
      .then((previewData) => {
        if (previewData) {
          tempItem.thumbnail_data = previewData;
          const thumbEl = document.getElementById(`thumb-img-${tempItem.id}`);
          if (thumbEl) thumbEl.src = previewData;
        }
      })
      .catch(() => {});

    try {
      const imported = await invoke('import_wallpaper', { sourcePath: p });
      installingItems = installingItems.filter((i) => i.id !== tempItem.id);
      wallpapers.unshift(imported);
      renderLibrary();
      showToast('Wallpaper imported', 'success');
      await refreshCacheStats();
    } catch (err) {
      showToast('Failed to import: ' + err, 'error');
      installingItems = installingItems.filter((i) => i.id !== tempItem.id);
      renderLibrary();
    }
  }

  async function runBatchImport(sources) {
    if (!sources || sources.length === 0) return;

    let resolvedFiles = [];
    try {
      resolvedFiles = await invoke('scan_video_sources', { sources });
    } catch (_) {
      resolvedFiles = sources;
    }

    if (!resolvedFiles || resolvedFiles.length === 0) {
      showToast('No supported video files found in selection', 'info');
      return;
    }

    if (resolvedFiles.length === 1) {
      await handleImportSingleFilePath(resolvedFiles[0]);
      return;
    }

    if (modalBatchImport) modalBatchImport.classList.remove('hidden');
    if (btnBatchClose) btnBatchClose.classList.add('hidden');
    if (batchSpinner) batchSpinner.classList.remove('hidden');
    if (batchProgressFill) batchProgressFill.style.width = '0%';
    if (batchProgressPct) batchProgressPct.textContent = '0%';
    if (batchProgressLabel) batchProgressLabel.textContent = `Found ${resolvedFiles.length} videos. Preparing...`;
    if (batchProgressCounts) batchProgressCounts.textContent = `0 / ${resolvedFiles.length}`;
    if (modalBatchStatus) modalBatchStatus.textContent = `Importing ${resolvedFiles.length} videos...`;
    if (batchStatusText) batchStatusText.textContent = 'Starting';

    try {
      const result = await invoke('batch_import_wallpapers', { sourcePaths: resolvedFiles });
      if (result?.imported?.length > 0) {
        wallpapers = [...result.imported, ...wallpapers];
        renderLibrary();
        showToast(`Imported ${result.imported.length} wallpaper(s)`, 'success');
        await refreshCacheStats();
      }

      if (batchProgressFill) batchProgressFill.style.width = '100%';
      if (batchProgressPct) batchProgressPct.textContent = '100%';
      if (batchSpinner) batchSpinner.classList.add('hidden');
      if (modalBatchStatus) modalBatchStatus.textContent = 'Import complete';
      if (batchStatusText) batchStatusText.textContent = 'Finished';
      if (batchProgressLabel) {
        batchProgressLabel.textContent =
          result.failed?.length > 0
            ? `Imported ${result.imported.length} videos (${result.failed.length} failed)`
            : `Imported all ${result.imported.length} videos`;
      }

      setTimeout(() => {
        if (modalBatchImport) modalBatchImport.classList.add('hidden');
      }, 1000);
    } catch (err) {
      showToast('Batch import failed: ' + err, 'error');
      if (batchStatusText) batchStatusText.textContent = 'Failed';
      if (batchSpinner) batchSpinner.classList.add('hidden');
      if (btnBatchClose) btnBatchClose.classList.remove('hidden');
    }
  }

  async function triggerNativeFilePicker() {
    try {
      btnImport.disabled = true;
      btnImport.innerHTML = `${Icons.spinner} <span>Selecting...</span>`;
      const paths = await invoke('select_video_files');
      if (paths && paths.length > 0) await runBatchImport(paths);
    } catch (e) {
      showToast('Error selecting files: ' + e, 'error');
    } finally {
      btnImport.disabled = false;
      btnImport.innerHTML = `<span id="icon-import-slot" class="accent-icon">${Icons.plus}</span><span>Import</span>`;
    }
  }

  async function triggerNativeFolderPicker() {
    try {
      if (btnImportFolder) {
        btnImportFolder.disabled = true;
        btnImportFolder.innerHTML = `${Icons.spinner} <span>Selecting...</span>`;
      }
      const folderPath = await invoke('select_video_folder');
      if (folderPath) await runBatchImport([folderPath]);
    } catch (e) {
      showToast('Error selecting folder: ' + e, 'error');
    } finally {
      if (btnImportFolder) {
        btnImportFolder.disabled = false;
        btnImportFolder.innerHTML = `<span id="icon-import-folder-slot">${Icons.folderPlus}</span><span>Import Folder</span>`;
      }
    }
  }

  btnImport.addEventListener('click', triggerNativeFilePicker);
  btnImportFolder?.addEventListener('click', triggerNativeFolderPicker);

  btnBatchClose?.addEventListener('click', () => {
    modalBatchImport?.classList.add('hidden');
  });

  const showDropOverlay = () => windowDropOverlay?.classList.remove('hidden');
  const hideDropOverlay = () => windowDropOverlay?.classList.add('hidden');

  listen(TauriEvent.DRAG_ENTER, showDropOverlay);
  listen(TauriEvent.DRAG_LEAVE, hideDropOverlay);
  listen(TauriEvent.DRAG_DROP, async (event) => {
    hideDropOverlay();
    const paths = event.payload?.paths;
    if (paths && paths.length > 0) await runBatchImport(paths);
  });

  let dragDepth = 0;
  window.addEventListener('dragenter', (e) => {
    e.preventDefault();
    dragDepth += 1;
    showDropOverlay();
  });
  window.addEventListener('dragover', (e) => {
    e.preventDefault();
  });
  window.addEventListener('dragleave', (e) => {
    e.preventDefault();
    dragDepth = Math.max(0, dragDepth - 1);
    if (dragDepth === 0) hideDropOverlay();
  });
  window.addEventListener('drop', (e) => {
    e.preventDefault();
    dragDepth = 0;
    hideDropOverlay();
  });
}

function setupWindowControls() {
  const getCloseBehavior = () => localStorage.getItem('close_behavior') || 'ask';

  const updateSettingDropdown = () => {
    if (settingCloseBehavior) settingCloseBehavior.value = getCloseBehavior();
  };

  updateSettingDropdown();

  settingCloseBehavior?.addEventListener('change', (e) => {
    localStorage.setItem('close_behavior', e.target.value);
  });

  btnResetClosePref?.addEventListener('click', () => {
    localStorage.setItem('close_behavior', 'ask');
    updateSettingDropdown();
    showToast('Close behavior reset to ask every time', 'info');
  });

  const showCloseDialog = () => {
    if (chkRememberCloseAction) chkRememberCloseAction.checked = false;
    modalCloseControls.classList.remove('hidden');
  };

  const hideCloseDialog = () => {
    modalCloseControls.classList.add('hidden');
  };

  const executeCloseAction = async (action) => {
    if (chkRememberCloseAction && chkRememberCloseAction.checked) {
      localStorage.setItem('close_behavior', action);
      updateSettingDropdown();
    }
    hideCloseDialog();

    try {
      if (action === 'tray') await invoke('hide_window');
      else if (action === 'minimize') await invoke('minimize_window');
      else if (action === 'quit') await invoke('safe_exit_app');
    } catch (err) {
      console.error(`Failed to execute close action ${action}:`, err);
    }
  };

  const triggerCloseFlow = () => {
    const pref = getCloseBehavior();
    if (pref === 'tray') invoke('hide_window').catch(console.error);
    else if (pref === 'minimize') invoke('minimize_window').catch(console.error);
    else if (pref === 'quit') invoke('safe_exit_app').catch(console.error);
    else showCloseDialog();
  };
  triggerCloseFlowRef = triggerCloseFlow;

  listen('window-close-requested', triggerCloseFlow);

  btnOptTray?.addEventListener('click', () => executeCloseAction('tray'));
  btnOptMinimize?.addEventListener('click', () => executeCloseAction('minimize'));
  btnOptQuit?.addEventListener('click', () => executeCloseAction('quit'));
  btnCloseDialogCancel?.addEventListener('click', hideCloseDialog);
  btnDialogCancelFooter?.addEventListener('click', hideCloseDialog);

  modalCloseControls?.addEventListener('click', (e) => {
    if (e.target === modalCloseControls) hideCloseDialog();
  });

  const btnWinMin = document.getElementById('btn-win-min');
  const btnWinMax = document.getElementById('btn-win-max');
  const btnWinClose = document.getElementById('btn-win-close');
  const topRail = document.querySelector('.top-rail');

  const updateMaximizeState = async () => {
    if (!btnWinMax) return;
    try {
      const isMaximized = await invoke('is_window_maximized');
      btnWinMax.innerHTML = isMaximized ? Icons.winRestore : Icons.winMax;
      btnWinMax.title = isMaximized ? 'Restore' : 'Maximize';
      btnWinMax.setAttribute('aria-label', isMaximized ? 'Restore window' : 'Maximize window');
      document.body.classList.toggle('maximized', isMaximized);
    } catch (_) {}
  };

  btnWinMin?.addEventListener('click', () => invoke('minimize_window').catch(console.error));
  btnWinMax?.addEventListener('click', async () => {
    try {
      await invoke('toggle_maximize_window');
      setTimeout(updateMaximizeState, 50);
    } catch (_) {}
  });
  btnWinClose?.addEventListener('click', triggerCloseFlow);

  topRail?.addEventListener('dblclick', async (e) => {
    if (e.target.closest('button, input, select, textarea, .nav-segmented, .window-controls')) return;
    try {
      await invoke('toggle_maximize_window');
      setTimeout(updateMaximizeState, 50);
    } catch (_) {}
  });

  topRail?.addEventListener('mousedown', async (e) => {
    if (e.button !== 0) return;
    if (e.target.closest('button, input, select, textarea, .win-btn, .window-controls, .nav-segmented, a, .modal-dialog')) {
      return;
    }
    try {
      await invoke('start_drag');
      setTimeout(updateMaximizeState, 80);
    } catch (_) {
      try {
        const { getCurrentWindow } = await import('@tauri-apps/api/window');
        await getCurrentWindow().startDragging();
      } catch (_) {}
    }
  });

  (async () => {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const appWindow = getCurrentWindow();
      document.querySelectorAll('.resize-handle').forEach((handle) => {
        handle.addEventListener('mousedown', async (e) => {
          if (e.button !== 0 || !handle.dataset.direction) return;
          try {
            await appWindow.startResizeDragging(handle.dataset.direction);
          } catch (_) {}
        });
      });
    } catch (_) {}
  })();

  window.addEventListener('resize', updateMaximizeState);
  updateMaximizeState();
}

function setupDeleteModal() {
  btnConfirmDelete?.addEventListener('click', async () => {
    if (!pendingDeleteId) return;
    const idToDelete = pendingDeleteId;
    hideDeleteConfirm();
    try {
      await invoke('delete_wallpaper', { id: idToDelete });
      showToast('Wallpaper deleted', 'info');
      await loadLibrary();
      await refreshCacheStats();
    } catch (e) {
      showToast(`Error deleting wallpaper: ${e}`, 'error');
    }
  });

  btnCancelDelete?.addEventListener('click', hideDeleteConfirm);
  btnCancelDeleteX?.addEventListener('click', hideDeleteConfirm);
  modalDeleteConfirm?.addEventListener('click', (e) => {
    if (e.target === modalDeleteConfirm) hideDeleteConfirm();
  });
}

function showDeleteConfirm(id) {
  const wp = wallpapers.find((w) => w.id === id);
  if (!wp) return;
  pendingDeleteId = id;
  if (modalDeleteDesc) {
    modalDeleteDesc.textContent = `Remove "${wp.title}" from your local library?`;
  }
  modalDeleteConfirm?.classList.remove('hidden');
}

function hideDeleteConfirm() {
  pendingDeleteId = null;
  modalDeleteConfirm?.classList.add('hidden');
}

function setupKeyboardShortcuts() {
  window.addEventListener('keydown', (e) => {
    const isInputFocused = ['INPUT', 'SELECT', 'TEXTAREA'].includes(document.activeElement?.tagName);

    if (e.code === 'Space' && !isInputFocused) {
      e.preventDefault();
      if (activeWallpaper && btnTogglePlay) btnTogglePlay.click();
      return;
    }

    if (e.ctrlKey && e.key.toLowerCase() === 'q') {
      e.preventDefault();
      if (triggerCloseFlowRef) triggerCloseFlowRef();
      return;
    }

    if (e.ctrlKey && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      switchTab('library');
      if (searchLibraryInput) {
        searchLibraryInput.focus();
        searchLibraryInput.select();
      }
      return;
    }

    if (e.ctrlKey && (e.key.toLowerCase() === 'o' || e.key.toLowerCase() === 'i')) {
      e.preventDefault();
      btnImport?.click();
      return;
    }

    if (e.key === 'Escape') {
      if (sizingPopoverMenu && !sizingPopoverMenu.classList.contains('hidden')) {
        closeSizingPopover();
        return;
      }
      if (modalDebugDiagnostics && !modalDebugDiagnostics.classList.contains('hidden')) {
        modalDebugDiagnostics.classList.add('hidden');
        return;
      }
      if (modalStopConfirm && !modalStopConfirm.classList.contains('hidden')) {
        modalStopConfirm.classList.add('hidden');
        return;
      }
      if (modalDeleteConfirm && !modalDeleteConfirm.classList.contains('hidden')) {
        hideDeleteConfirm();
        return;
      }
      if (modalCloseControls && !modalCloseControls.classList.contains('hidden')) {
        modalCloseControls.classList.add('hidden');
        return;
      }
      if (document.activeElement === searchLibraryInput) {
        searchLibraryInput.value = '';
        searchQuery = '';
        btnClearSearch?.classList.add('hidden');
        searchLibraryInput.blur();
        renderLibrary();
      }
    }
  });
}

function setupPlayerInfoJump() {
  playerInfoJump?.addEventListener('click', () => {
    if (!activeWallpaper) return;
    switchTab('library');

    setTimeout(() => {
      const card = document.getElementById(`wp-card-${activeWallpaper.id}`);
      if (card) {
        card.scrollIntoView({ behavior: prefersReducedMotion() ? 'auto' : 'smooth', block: 'center' });
        card.classList.remove('highlight-pulse');
        void card.offsetWidth;
        card.classList.add('highlight-pulse');
        showToast(`Located "${activeWallpaper.title}"`, 'info');
      }
    }, 60);
  });
}

async function refreshCacheStats() {
  const cacheStatsText = document.getElementById('cache-stats-text');
  if (!cacheStatsText) return;
  try {
    const stats = await invoke('get_cache_stats');
    const mb = (stats.total_cache_bytes / (1024 * 1024)).toFixed(1);
    cacheStatsText.textContent = `Cached variants: ${stats.cached_variants_count} file(s) (${mb} MB)`;
  } catch (_) {
    cacheStatsText.textContent = 'Cached variants: unavailable';
  }
}

function setupStorageControls() {
  const handleOpenStorage = async () => {
    try {
      await invoke('open_storage_dir');
    } catch (e) {
      showToast(`Failed to open folder: ${e}`, 'error');
    }
  };

  btnOpenFolder?.addEventListener('click', handleOpenStorage);
  btnOpenFolderSettings?.addEventListener('click', handleOpenStorage);

  btnClearCache?.addEventListener('click', async () => {
    try {
      const deleted = await invoke('clear_variant_cache');
      showToast(`Cleared ${deleted} cached variant file(s)`, 'info');
      await refreshCacheStats();
      checkVariantCacheState();
      renderLibrary();
    } catch (e) {
      showToast(`Failed to clear cache: ${e}`, 'error');
    }
  });
}

async function setupAutostartControls() {
  if (!chkAutostart) return;

  try {
    chkAutostart.checked = Boolean(await invoke('get_autostart_status'));
  } catch (err) {
    console.error('Failed to query autostart status:', err);
  }

  chkAutostart.addEventListener('change', async (e) => {
    try {
      const result = await invoke('set_autostart', { enable: e.target.checked });
      chkAutostart.checked = Boolean(result);
      showToast(
        result ? 'Added to login startup' : 'Removed from login startup',
        result ? 'success' : 'info'
      );
    } catch (err) {
      showToast(`Failed to update startup: ${err}`, 'error');
      try {
        chkAutostart.checked = Boolean(await invoke('get_autostart_status'));
      } catch (_) {}
    }
  });

  if (chkStartMinimized) {
    try {
      chkStartMinimized.checked = Boolean(await invoke('get_start_minimized'));
    } catch (_) {}

    chkStartMinimized.addEventListener('change', async (e) => {
      try {
        const result = await invoke('set_start_minimized', { enable: e.target.checked });
        chkStartMinimized.checked = result;
        showToast(result ? 'Start minimized enabled' : 'Start minimized disabled', 'info');
      } catch (err) {
        showToast(`Failed to update start minimized: ${err}`, 'error');
        try {
          chkStartMinimized.checked = Boolean(await invoke('get_start_minimized'));
        } catch (_) {}
      }
    });
  }
}

async function setupAppMenuControls() {
  const chkAppMenu = document.getElementById('chk-app-menu');
  if (!chkAppMenu) return;

  try {
    chkAppMenu.checked = Boolean(await invoke('get_app_menu_status'));
  } catch (err) {
    console.error('Failed to query app menu status:', err);
  }

  chkAppMenu.addEventListener('change', async (e) => {
    try {
      const result = await invoke('set_app_menu_entry', { enable: e.target.checked });
      chkAppMenu.checked = Boolean(result);
      showToast(
        result ? 'Added to application menu' : 'Removed from application menu',
        result ? 'success' : 'info'
      );
    } catch (err) {
      showToast(`Failed to update application menu entry: ${err}`, 'error');
      try {
        chkAppMenu.checked = Boolean(await invoke('get_app_menu_status'));
      } catch (_) {}
    }
  });
}

async function setupBackendControls() {
  if (!settingBackend) return;
  const descBackendMode = document.getElementById('desc-backend-mode');

  const updateBackendLabel = (backend) => {
    currentBackendKey = backend;
    const info = BACKEND_INFO[backend] || BACKEND_INFO.kde;
    if (descBackendMode) descBackendMode.textContent = info.desc;
    updateFpsCapDescription();
    updateStageDeck();
  };

  try {
    const currentBackend = await invoke('get_wallpaper_backend');
    settingBackend.value = currentBackend;
    updateBackendLabel(currentBackend);
  } catch (err) {
    console.error('Failed to query wallpaper backend:', err);
  }

  settingBackend.addEventListener('change', async (e) => {
    const selected = e.target.value;
    try {
      showToast('Switching rendering backend...', 'info');
      await invoke('set_wallpaper_backend', { backend: selected });
      updateBackendLabel(selected);
      const info = BACKEND_INFO[selected] || BACKEND_INFO.kde;
      showToast(`Switched engine to ${info.title}`, 'success');
    } catch (err) {
      showToast(`Failed to switch engine: ${err}`, 'error');
      try {
        const current = await invoke('get_wallpaper_backend');
        settingBackend.value = current;
        updateBackendLabel(current);
      } catch (_) {}
    }
  });
}

init();
