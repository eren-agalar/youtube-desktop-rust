// Run before YouTube's single-page router. Ordinary clicks stay with YouTube.
(() => {
  if (window !== top || !['www.youtube.com', 'youtube.com', 'm.youtube.com', 'music.youtube.com'].includes(location.hostname)) return;

  function openTab(event) {
    if (!event.isTrusted || !(event.type === 'click' ? event.ctrlKey && event.button === 0 : event.button === 1)) return;
    const path = event.composedPath();
    const link = path.find(node => node instanceof HTMLAnchorElement && node.href);
    if (!link || link.protocol !== 'https:' || !['www.youtube.com', 'youtube.com', 'm.youtube.com', 'music.youtube.com', 'youtu.be'].includes(link.hostname)) return;
    const card = link.closest('ytd-compact-video-renderer, ytd-video-renderer, ytd-rich-item-renderer, yt-lockup-view-model, .yt-lockup-view-model, ytd-playlist-panel-video-renderer');
    const title = card?.querySelector('#video-title, #video-title-link, h3 a, h3')?.textContent ||
      link.title || link.getAttribute('aria-label') || link.textContent || 'YouTube';
    event.preventDefault();
    event.stopImmediatePropagation();
    window.ipc.postMessage(link.href + '\n' + title.trim().slice(0, 180));
  }
  window.addEventListener('click', openTab, true);
  window.addEventListener('auxclick', openTab, true);

  // Keep listening while browsing. Hand playback over when a real player starts.
  function notifyPlayback(event) {
    const media = event.target;
    if (media instanceof HTMLMediaElement && !media.paused && !media.muted && media.volume > 0 &&
        (media.closest('#movie_player, #player, #shorts-player, ytmusic-player') || location.pathname.startsWith('/embed/'))) {
      window.ipc.postMessage('playing');
    }
  }
  window.addEventListener('playing', notifyPlayback, true);
  window.addEventListener('volumechange', notifyPlayback, true);
})();
