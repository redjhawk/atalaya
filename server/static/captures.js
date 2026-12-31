'use strict';

// The captures page of a device (#156): one load of its bursts at opening,
// newest first, with date, location, photos and audio. Text only through
// textContent.
(() => {
  const PHOTOS = [
    ['front_photo', 'Foto frontal'],
    ['back_photo', 'Foto trasera'],
  ];

  const byId = (id) => document.getElementById(id);
  const deviceId = decodeURIComponent(location.pathname.split('/').pop());
  const device = encodeURIComponent(deviceId);
  byId('device').textContent = deviceId;
  byId('back').href = '/anti-theft-mode/' + device;

  const pad = (n) => String(n).padStart(2, '0');

  /** `dd/mm/aaaa hh:mm:ss` in the browser's zone. */
  const formatDate = (ms) => {
    const d = new Date(ms);
    return pad(d.getDate()) + '/' + pad(d.getMonth() + 1) + '/' + d.getFullYear() + ' ' +
      pad(d.getHours()) + ':' + pad(d.getMinutes()) + ':' + pad(d.getSeconds());
  };

  const element = (tag, text) => {
    const el = document.createElement(tag);
    if (text !== undefined) el.textContent = text;
    return el;
  };

  const showStatus = (text) => {
    byId('loading').hidden = true;
    const status = byId('status');
    status.textContent = text;
    status.hidden = false;
  };

  const fileUrl = (burst, file) =>
    '/anti-theft/' + device + '/bursts/' + encodeURIComponent(burst.id) + '/' + file;

  const photo = (burst, file, label) => {
    const block = element('div');
    block.className = 'file';
    if (!burst.files.includes(file)) {
      block.textContent = label + ': no recibida';
      return block;
    }
    const url = fileUrl(burst, file);
    block.append(element('p', label));
    const link = element('a');
    link.href = url;
    link.target = '_blank';
    link.rel = 'noopener';
    const img = element('img');
    img.src = url;
    img.alt = label;
    link.append(img);
    block.append(link);
    return block;
  };

  const audio = (burst) => {
    const block = element('div');
    block.className = 'file';
    if (!burst.files.includes('audio')) {
      block.textContent = 'Audio: no recibido';
      return block;
    }
    block.append(element('p', 'Audio'));
    const player = element('audio');
    player.controls = true;
    player.preload = 'none';
    player.src = fileUrl(burst, 'audio');
    block.append(player);
    return block;
  };

  const entry = (burst) => {
    const li = element('li');
    li.append(element('h2', formatDate(burst.ts)));
    li.append(element('p', burst.id));
    const fix = burst.fix;
    li.append(element('p', 'Ubicación: ' + fix.lat.toFixed(5) + ', ' + fix.lon.toFixed(5) +
      ' (± ' + Math.round(fix.acc) + ' m)'));
    for (const [file, label] of PHOTOS) li.append(photo(burst, file, label));
    li.append(audio(burst));
    return li;
  };

  const load = async () => {
    let response;
    try {
      response = await fetch('/anti-theft/' + device + '/bursts', { cache: 'no-store' });
    } catch (_) {
      showStatus('No se pudieron cargar las capturas');
      return;
    }
    if (response.status === 404) {
      showStatus('El device no existe');
      return;
    }
    let body;
    try {
      if (!response.ok) throw new Error('status ' + response.status);
      body = await response.json();
    } catch (_) {
      showStatus('No se pudieron cargar las capturas');
      return;
    }
    if (body.bursts.length === 0) {
      showStatus('Sin capturas registradas');
      return;
    }
    byId('bursts').replaceChildren(...body.bursts.map(entry));
    byId('loading').hidden = true;
  };

  load();
})();
