/*
-------------------------------------------------------------------------------
Name:     pad/pad.js
Purpose:  Lógica de la botonera del iPad: se conecta al Mac por WebSocket,
          pinta las páginas de botones y envía cada pulsación. Escrito en
          ES5 para que funcione en Safari de iPads antiguos.
Version:  v0.0.5
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

(function () {
  'use strict';

  var TOKEN_KEY = 'klik.token';
  var PAGE_KEY = 'klik.page';

  var config = null;
  var pageId = null;
  var socket = null;
  var retryDelay = 1000;
  var pingTimer = null;
  var toastTimer = null;
  var lastTouch = 0;
  var token = null;
  var stopped = false;
  var bootId = null;
  var preloaded = [];

  var $ = function (id) { return document.getElementById(id); };

  /**
   * @brief  Obtiene el token de emparejamiento de la URL o del almacenamiento.
   *
   * Si llega en la URL (?t=...), lo guarda y lo quita de la barra de
   * direcciones para que no quede a la vista.
   *
   * @return {string|null} Token guardado, o null si el iPad no está emparejado.
   */
  function readToken() {
    var match = /[?&]t=([0-9a-f]+)/i.exec(window.location.search);
    var found = match ? match[1] : null;
    if (found) {
      try { localStorage.setItem(TOKEN_KEY, found); } catch (e) { /* modo privado */ }
    } else {
      try { found = localStorage.getItem(TOKEN_KEY); } catch (e) { found = null; }
    }
    if (found) { keepTokenInUrl(found); }
    return found;
  }

  /**
   * @brief  Deja el token en la dirección y en el manifiesto de la web.
   *
   * iOS no comparte el almacenamiento entre Safari y la app añadida a la
   * pantalla de inicio: esa app arranca con la dirección (o el start_url
   * del manifiesto) que había al añadirla. Con el token ahí, se empareja sola.
   *
   * @param[in]  value  {string} Token de emparejamiento.
   */
  function keepTokenInUrl(value) {
    var query = '?t=' + encodeURIComponent(value);
    if (window.location.search !== query && window.history && history.replaceState) {
      history.replaceState(null, '', '/' + query);
    }
    var link = document.getElementById('manifest');
    if (link) { link.setAttribute('href', 'manifest.webmanifest' + query); }
  }

  /**
   * @brief  Muestra la pantalla de aviso a pantalla completa.
   *
   * @param[in]  title   {string} Título del aviso.
   * @param[in]  text    {string} Explicación del aviso.
   * @param[in]  label   {string} Texto del botón de acción (opcional).
   * @param[in]  action  {Function} Se ejecuta al pulsar el botón (opcional).
   */
  function showNotice(title, text, label, action) {
    $('notice-title').textContent = title;
    $('notice-text').textContent = text;
    var btn = $('notice-action');
    btn.className = label ? '' : 'hidden';
    btn.textContent = label || '';
    btn.onclick = action || null;
    $('notice').className = 'notice';
  }

  /**
   * @brief  Oculta la pantalla de aviso.
   */
  function hideNotice() {
    $('notice').className = 'notice hidden';
  }

  /**
   * @brief  Actualiza el indicador de conexión de la barra superior.
   *
   * @param[in]  state  {string} 'on', 'off' o 'wait'.
   * @param[in]  text   {string} Texto que acompaña al indicador.
   */
  function setStatus(state, text) {
    var el = $('status');
    el.className = 'status ' + state;
    el.getElementsByTagName('span')[0].textContent = text;
  }

  /**
   * @brief  Muestra un mensaje breve de error en la parte inferior.
   *
   * @param[in]  text  {string} Mensaje que se muestra.
   */
  function toast(text) {
    var el = $('toast');
    el.textContent = text;
    el.className = 'toast';
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { el.className = 'toast hidden'; }, 3500);
  }

  /**
   * @brief  Abre la conexión WebSocket con el Mac y la mantiene viva.
   *
   * @param[in]  token  {string} Token de emparejamiento.
   */
  function connect(token) {
    setStatus('wait', 'Conectando…');
    socket = new WebSocket('ws://' + window.location.host + '/ws?t=' + encodeURIComponent(token));

    socket.onopen = function () {
      retryDelay = 1000;
      setStatus('on', 'Conectado');
      hideNotice();
      clearInterval(pingTimer);
      pingTimer = setInterval(function () { send({ type: 'ping' }); }, 20000);
    };

    socket.onmessage = function (event) {
      var msg;
      try { msg = JSON.parse(event.data); } catch (e) { return; }
      if (msg.type === 'config') {
        // Si KLIK se ha reiniciado desde que se cargó la página, puede traer una
        // versión nueva de la web: se recarga para no quedarse con la antigua.
        if (bootId && msg.boot && msg.boot !== bootId) {
          window.location.reload();
          return;
        }
        bootId = msg.boot || bootId;
        config = msg.config;
        preloadImages();
        document.body.className = 'theme-' + (config.theme || 'dark');
        render();
      } else if (msg.type === 'result') {
        flash(msg.button, msg.ok);
        if (!msg.ok && msg.error) { toast(msg.error); }
      } else if (msg.type === 'bye' && msg.reason === 'token') {
        forget();
      } else if (msg.type === 'bye' && msg.reason === 'replaced') {
        replaced();
      }
    };

    socket.onclose = function () {
      clearInterval(pingTimer);
      if (stopped || !readToken()) { return; }
      setStatus('off', 'Sin conexión');
      setTimeout(function () { connect(token); }, retryDelay);
      retryDelay = Math.min(retryDelay * 2, 15000);
    };
  }

  /**
   * @brief  Se desconecta porque otro dispositivo ha ocupado la conexión.
   *
   * No reintenta solo, para no echar al otro dispositivo en bucle: espera a
   * que se pulse «Usar este iPad».
   */
  function replaced() {
    stopped = true;
    setStatus('off', 'Desconectado');
    showNotice('Conectado en otro dispositivo',
      'KLIK solo admite un dispositivo a la vez y otro acaba de conectarse.', 'Usar este iPad', function () {
        stopped = false;
        connect(token);
      });
  }

  /**
   * @brief  Olvida el emparejamiento cuando el Mac cambia el token.
   */
  function forget() {
    try { localStorage.removeItem(TOKEN_KEY); } catch (e) { /* nada */ }
    if (window.history && history.replaceState) { history.replaceState(null, '', '/'); }
    showNotice('Emparejamiento renovado', 'El código de KLIK ha cambiado. Vuelve a escanear el QR desde tu Mac.');
  }

  /**
   * @brief  Envía un mensaje JSON al Mac si la conexión está abierta.
   *
   * @param[in]  msg  {Object} Mensaje que se envía.
   */
  function send(msg) {
    if (socket && socket.readyState === 1) { socket.send(JSON.stringify(msg)); }
  }

  /**
   * @brief  Busca una página por su identificador.
   *
   * @param[in]  id  {string} Identificador de la página.
   * @return {Object|null} Página encontrada, o null.
   */
  function findPage(id) {
    for (var i = 0; i < config.pages.length; i++) {
      if (config.pages[i].id === id) { return config.pages[i]; }
    }
    return null;
  }

  /**
   * @brief  Cambia a otra página y la pinta.
   *
   * @param[in]  id  {string} Identificador de la página.
   */
  function goTo(id) {
    if (!findPage(id)) { return; }
    pageId = id;
    try { localStorage.setItem(PAGE_KEY, id); } catch (e) { /* nada */ }
    render();
  }

  /**
   * @brief  Pinta la página actual y su cuadrícula.
   */
  function render() {
    if (!config) { return; }
    if (!pageId) { try { pageId = localStorage.getItem(PAGE_KEY); } catch (e) { pageId = null; } }
    var page = findPage(pageId) || config.pages[0];
    pageId = page.id;

    $('page-name').textContent = page.name;

    var grid = $('grid');
    grid.style.gridTemplateColumns = 'repeat(' + config.columns + ', minmax(0, 1fr))';
    grid.style.gridTemplateRows = 'repeat(' + config.rows + ', minmax(0, 1fr))';
    grid.innerHTML = '';

    var bySlot = {};
    for (var i = 0; i < page.buttons.length; i++) { bySlot[page.buttons[i].slot] = page.buttons[i]; }

    for (var slot = 0; slot < config.columns * config.rows; slot++) {
      grid.appendChild(makeKey(bySlot[slot]));
    }
  }

  /**
   * @brief  Crea el elemento de un botón de la cuadrícula.
   *
   * @param[in]  button  {Object|undefined} Botón, o undefined si la casilla está vacía.
   * @return {HTMLElement} Elemento listo para insertar.
   */
  function makeKey(button) {
    var el = document.createElement('div');
    if (!button) {
      el.className = 'key empty';
      return el;
    }
    el.className = 'key c-' + (button.color || 'teal');
    el.setAttribute('data-id', button.id);

    var icon = makeIcon(button);
    var label = document.createElement('div');
    label.className = 'label';
    label.textContent = button.label;
    el.appendChild(icon);
    el.appendChild(label);

    el.addEventListener('touchstart', function (e) {
      e.preventDefault();
      lastTouch = Date.now();
      press(el, button);
    }, false);
    el.addEventListener('touchend', function () { el.classList.remove('pressed'); }, false);
    el.addEventListener('touchcancel', function () { el.classList.remove('pressed'); }, false);
    el.addEventListener('mousedown', function () {
      if (Date.now() - lastTouch > 800) { press(el, button); }
    }, false);
    el.addEventListener('mouseup', function () { el.classList.remove('pressed'); }, false);
    el.addEventListener('mouseleave', function () { el.classList.remove('pressed'); }, false);
    return el;
  }

  /**
   * @brief  Dirección del icono o imagen de un botón, o null si usa un símbolo.
   *
   * @param[in]  button  {Object} Botón.
   * @return {string|null} URL de la imagen.
   */
  function imageUrl(button) {
    var icon = button.icon || {};
    var t = encodeURIComponent(token);
    if (icon.kind === 'app' && button.action && button.action.name) {
      return '/appicon?t=' + t + '&name=' + encodeURIComponent(button.action.name);
    }
    if (icon.kind === 'image' && icon.file) {
      return '/image?t=' + t + '&file=' + encodeURIComponent(icon.file);
    }
    return null;
  }

  /**
   * @brief  Precarga las imágenes de todas las páginas.
   *
   * Así, al cambiar de página, los iconos ya están en la caché del iPad y
   * aparecen al momento en lugar de cargarse uno a uno.
   */
  function preloadImages() {
    preloaded = [];
    for (var p = 0; p < config.pages.length; p++) {
      var buttons = config.pages[p].buttons;
      for (var b = 0; b < buttons.length; b++) {
        var url = imageUrl(buttons[b]);
        if (url) {
          var img = new Image();
          img.src = url;
          preloaded.push(img);
        }
      }
    }
  }

  /**
   * @brief  Crea el icono de un botón: símbolo, icono real de la app o imagen propia.
   *
   * @param[in]  button  {Object} Botón.
   * @return {HTMLElement} Elemento del icono.
   */
  function makeIcon(button) {
    var icon = button.icon || {};
    var img;
    var url = imageUrl(button);
    if (url) {
      img = document.createElement('img');
      img.className = icon.kind === 'app' ? 'appicon' : 'photo';
      img.alt = '';
      img.src = url;
      return img;
    }
    if (icon.kind === 'brand') {
      img = document.createElement('img');
      img.className = 'brand-logo';
      img.alt = '';
      img.src = 'oxdabit.png';
      return img;
    }
    var entry = KLIK_SYMBOLS[icon.name] || KLIK_SYMBOLS.star;
    var glyph = document.createElement('div');
    glyph.className = 'glyph';
    glyph.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" ' +
      'stroke-linecap="round" stroke-linejoin="round">' + entry[0] + '</svg>';
    return glyph;
  }

  /**
   * @brief  Gestiona la pulsación de un botón.
   *
   * Los botones de página cambian de página aquí mismo; el resto se envía
   * al Mac, que es quien decide qué acción ejecutar.
   *
   * @param[in]  el      {HTMLElement} Elemento pulsado.
   * @param[in]  button  {Object} Botón pulsado.
   */
  function press(el, button) {
    el.classList.add('pressed');
    if (button.action && button.action.type === 'page') {
      goTo(button.action.page_id);
      return;
    }
    if (!socket || socket.readyState !== 1) {
      toast('Sin conexión con el Mac');
      return;
    }
    send({ type: 'press', page: pageId, button: button.id });
  }

  /**
   * @brief  Marca un botón durante un instante según el resultado.
   *
   * @param[in]  id  {string} Identificador del botón.
   * @param[in]  ok  {boolean} true si la acción salió bien.
   */
  function flash(id, ok) {
    var keys = $('grid').querySelectorAll('[data-id="' + id + '"]');
    for (var i = 0; i < keys.length; i++) {
      (function (el) {
        el.classList.add(ok ? 'ok' : 'fail');
        setTimeout(function () { el.classList.remove('ok'); el.classList.remove('fail'); }, ok ? 250 : 900);
      })(keys[i]);
    }
  }

  // Evita el rebote y el zoom de Safari al arrastrar por la pantalla.
  document.addEventListener('touchmove', function (e) { e.preventDefault(); }, { passive: false });
  document.addEventListener('gesturestart', function (e) { e.preventDefault(); }, false);

  token = readToken();
  if (token) {
    connect(token);
  } else {
    setStatus('off', 'Sin emparejar');
    showNotice('Empareja este iPad', 'Abre KLIK en tu Mac y escanea el código QR con la cámara del iPad.');
  }
})();
