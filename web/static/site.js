// Points the main button at the right file for Windows and Linux visitors, runs the launch line and adds copy buttons.
const get = document.getElementById('get');
if (get) {
  const os = navigator.userAgentData?.platform || navigator.platform || '';
  const phone = /Android|iPhone|iPad/.test(navigator.userAgent) || (/Mac/.test(os) && navigator.maxTouchPoints > 1);
  const build = phone ? null : /Win/.test(os) ? ['Windows', 'Windows-x64-setup.exe'] : /Linux/.test(os) ? ['Linux', 'Linux-x86_64.AppImage'] : null;
  if (build) {
    get.textContent = `Download the ${build[0]} preview`;
    get.href = `${get.dataset.files}Top-Frame-${get.dataset.version}-${build[1]}`;
    document.getElementById('get-note').textContent = `Smaller than the Mac app · Version ${get.dataset.version}`;
  }
}
const launch = document.querySelector('[data-launch]');
if (launch) {
  let seen = false, timer;
  const tick = () => {
    clearTimeout(timer);
    const ms = new Date(launch.dataset.launch) - Date.now();
    launch.querySelector('.soon').hidden = ms <= 0;
    launch.querySelector('.out').hidden = ms > 0;
    if (ms <= 0) return;
    const min = Math.ceil(ms / 60000), d = Math.floor(min / 1440), h = Math.floor(min / 60) % 24;
    launch.querySelector('.left').textContent = `${d ? `${d} d ` : ''}${d || h ? `${h} h ` : ''}${min % 60} min left`;
    // One update a minute, and none while the line is scrolled away or the tab is in the background.
    if (seen && !document.hidden) timer = setTimeout(tick, ms % 60000 || 60000);
  };
  tick();
  new IntersectionObserver(([line]) => { seen = line.isIntersecting; tick(); }).observe(launch);
  document.addEventListener('visibilitychange', tick);
}
for (const pre of document.querySelectorAll('pre')) {
  if (!navigator.clipboard) break;
  const button = Object.assign(document.createElement('button'), { type: 'button', className: 'copy', textContent: 'Copy' });
  button.addEventListener('click', () => {
    // A leading "$ " marks a command in the examples; it is not part of it.
    navigator.clipboard.writeText(pre.innerText.replace(/^\$ /gm, '').trim()).then(() => 'Copied', () => 'Not copied').then((said) => {
      button.textContent = said;
      setTimeout(() => { button.textContent = 'Copy'; }, 1500);
    });
  });
  const box = document.createElement('div');
  box.className = 'code';
  pre.replaceWith(box);
  box.append(pre, button);
}
