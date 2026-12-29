/*
-------------------------------------------------------------------------------
Name:     pad/pad.js
Purpose:  Lógica de la botonera del iPad: se conecta al Mac por WebSocket,
          pinta las páginas de botones, envía cada pulsación y cambia de
          página al deslizar el dedo en horizontal. Escrito en
          ES5 para que funcione en Safari de iPads antiguos.
Version:  v0.3.1
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

(function () {
  'use strict';

  var TOKEN_KEY = 'klik.token';
  var PAGE_KEY = 'klik.page';

  var config = null;
  // Estado del Mac: apps abiertas y si suena Música o Spotify.
  var macStatus = { open: [], playing: false };
  var pageId = null;
  var socket = null;
  var retryDelay = 1000;
  var pingTimer = null;
  var toastTimer = null;
  var lastTouch = 0;
  var gesture = null;

  // Umbrales del gesto: a partir de MOVE_PX el toque deja de ser una pulsación;
  // con SWIPE_PX en horizontal (y más horizontal que vertical) cambia de página.
  var MOVE_PX = 12;
  var SWIPE_PX = 60;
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
        forgetRemovedPomodoros();
        preloadImages();
        document.body.className = 'theme-' + (config.theme || 'filamento');
        render();
      } else if (msg.type === 'status') {
        macStatus = msg.status || macStatus;
        applyStatus();
        updateWidgets();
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
      forgetStatus();
      if (stopped || !readToken()) { return; }
      setStatus('off', 'Sin conexión');
      setTimeout(function () { connect(token); }, retryDelay);
      retryDelay = Math.min(retryDelay * 2, 15000);
    };
  }

  /**
   * @brief  Olvida el estado del Mac al perder la conexión.
   *
   * Sin conexión, el iPad no sabe qué apps siguen abiertas: en lugar de
   * mostrar el último estado (que se queda viejo si se cierra una app o
   * KLIK), apaga los botones de app y de web y vacía los widgets hasta
   * que el Mac vuelva a mandar su estado al reconectar.
   */
  function forgetStatus() {
    macStatus = { open: [], web: [], playing: false, widgets: {} };
    applyStatus();
    updateWidgets();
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
    var from = pageIndex(pageId);
    var to = pageIndex(id);
    pageId = id;
    try { localStorage.setItem(PAGE_KEY, id); } catch (e) { /* nada */ }
    render();
    if (from !== to) { animateGrid(to > from ? 'in-right' : 'in-left'); }
  }

  /**
   * @brief  Posición de una página en la lista de páginas.
   *
   * @param[in]  id  {string} Identificador de la página.
   * @return {number} Índice de la página, o -1 si no existe.
   */
  function pageIndex(id) {
    for (var i = 0; i < config.pages.length; i++) {
      if (config.pages[i].id === id) { return i; }
    }
    return -1;
  }

  /**
   * @brief  Pasa a la página siguiente o anterior al deslizar.
   *
   * En la primera o la última página, la cuadrícula hace un pequeño rebote
   * para indicar que no hay más páginas en esa dirección.
   *
   * @param[in]  step  {number} 1 para la siguiente página, -1 para la anterior.
   */
  function swipe(step) {
    var next = config.pages[pageIndex(pageId) + step];
    if (next) {
      goTo(next.id);
    } else {
      animateGrid(step > 0 ? 'bump-left' : 'bump-right');
    }
  }

  /**
   * @brief  Lanza una animación corta sobre la cuadrícula.
   *
   * @param[in]  name  {string} Clase de la animación: in-right, in-left, bump-left o bump-right.
   */
  function animateGrid(name) {
    var grid = $('grid');
    grid.className = 'grid';
    // Fuerza el reflujo para poder repetir la misma animación seguida.
    void grid.offsetWidth;
    grid.className = 'grid ' + name;
  }

  /**
   * @brief  Busca el botón (o su casilla) bajo un elemento tocado.
   *
   * @param[in]  node  {Node} Elemento donde empezó el toque.
   * @return {HTMLElement|null} Botón de la cuadrícula con acción, o null.
   */
  function keyFrom(node) {
    while (node && node !== document) {
      if (node.className && typeof node.className === 'string' && node.className.indexOf('key') === 0) {
        return node.getAttribute('data-id') ? node : null;
      }
      node = node.parentNode;
    }
    return null;
  }

  /**
   * @brief  Indica si un elemento está dentro de un aviso o mensaje flotante.
   *
   * @param[in]  node  {Node} Elemento tocado.
   * @return {boolean} true si el gesto no debe tratarse como de la botonera.
   */
  function inOverlay(node) {
    while (node && node !== document) {
      if (node.id === 'notice' || node.id === 'toast') { return true; }
      node = node.parentNode;
    }
    return false;
  }

  /**
   * @brief  Empieza un gesto: marca el botón tocado, si lo hay.
   *
   * @param[in]  x       {number} Posición horizontal.
   * @param[in]  y       {number} Posición vertical.
   * @param[in]  target  {Node} Elemento tocado.
   */
  function gestureStart(x, y, target) {
    var key = keyFrom(target);
    gesture = { x: x, y: y, key: key, moved: false };
    if (key) { key.classList.add('pressed'); }
  }

  /**
   * @brief  Sigue el gesto: si el dedo se desplaza, deja de ser una pulsación.
   *
   * @param[in]  x  {number} Posición horizontal.
   * @param[in]  y  {number} Posición vertical.
   */
  function gestureMove(x, y) {
    if (!gesture || gesture.moved) { return; }
    if (Math.abs(x - gesture.x) > MOVE_PX || Math.abs(y - gesture.y) > MOVE_PX) {
      gesture.moved = true;
      if (gesture.key) { gesture.key.classList.remove('pressed'); }
    }
  }

  /**
   * @brief  Termina el gesto: pulsa el botón si fue un toque o cambia de página si fue un deslizamiento.
   *
   * @param[in]  x  {number} Posición horizontal final.
   * @param[in]  y  {number} Posición vertical final.
   */
  function gestureEnd(x, y) {
    if (!gesture) { return; }
    var g = gesture;
    gesture = null;
    if (g.key) { g.key.classList.remove('pressed'); }
    var dx = x - g.x;
    var dy = y - g.y;
    if (!g.moved) {
      if (g.key && g.key._klikButton) { press(g.key, g.key._klikButton); }
      return;
    }
    if (Math.abs(dx) >= SWIPE_PX && Math.abs(dx) > Math.abs(dy) * 1.5) {
      swipe(dx < 0 ? 1 : -1);
    }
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
    var covered = {};
    for (var i = 0; i < page.buttons.length; i++) {
      var b = page.buttons[i];
      bySlot[b.slot] = b;
      var cells = cellsOf(b);
      for (var c = 1; c < cells.length; c++) { covered[cells[c]] = true; }
    }

    for (var slot = 0; slot < config.columns * config.rows; slot++) {
      // Las casillas que tapa un botón grande no se dibujan: las ocupa él.
      if (covered[slot] && !bySlot[slot]) { continue; }
      var key = makeKey(bySlot[slot]);
      if (bySlot[slot]) { placeKey(key, bySlot[slot]); }
      grid.appendChild(key);
    }
    fitKeys();
    startWidgets();
  }

  /**
   * @brief  Marca las teclas bajas para que su contenido se reduzca.
   *
   * Con muchas filas o en un iPad pequeño, una casilla puede quedarse por
   * debajo de 110 px de alto: ahí los iconos y la letra de los widgets
   * bajan de tamaño para caber enteros.
   */
  function fitKeys() {
    var keys = document.querySelectorAll('.grid .key');
    for (var i = 0; i < keys.length; i++) {
      var rows = keys[i].className.indexOf(' big') >= 0 ? spanOf(keys[i]._klikButton || {}).h || 1 : 1;
      keys[i].classList.toggle('short', keys[i].offsetHeight / rows < 110);
    }
  }
  window.addEventListener('resize', fitKeys);

  /**
   * @brief  Tamaño de un botón recortado para que no se salga de la cuadrícula.
   *
   * @param[in]  button  {Object} Botón.
   * @return {Object} Columna y fila de su casilla (desde 0), ancho y alto en casillas.
   */
  function spanOf(button) {
    var col = button.slot % config.columns;
    var row = Math.floor(button.slot / config.columns);
    var w = Math.max(1, Math.min(button.w || 1, config.columns - col));
    var h = Math.max(1, Math.min(button.h || 1, config.rows - row));
    return { col: col, row: row, w: w, h: h };
  }

  /**
   * @brief  Casillas que ocupa un botón.
   *
   * @param[in]  button  {Object} Botón.
   * @return {Array} Números de casilla, empezando por la suya.
   */
  function cellsOf(button) {
    var s = spanOf(button);
    var cells = [];
    for (var r = s.row; r < s.row + s.h; r++) {
      for (var c = s.col; c < s.col + s.w; c++) { cells.push(r * config.columns + c); }
    }
    return cells;
  }

  /**
   * @brief  Coloca una tecla en su sitio de la cuadrícula, con su tamaño.
   *
   * @param[in]  el      {HTMLElement} Tecla.
   * @param[in]  button  {Object} Botón.
   */
  function placeKey(el, button) {
    var s = spanOf(button);
    el.style.gridColumn = (s.col + 1) + ' / span ' + s.w;
    el.style.gridRow = (s.row + 1) + ' / span ' + s.h;
    if (s.w > 1 || s.h > 1) { el.className += ' big'; }
    // Solo los widgets anchos agrandan la letra: en uno alto y estrecho no cabría.
    if (s.w > 1) { el.className += ' wide'; }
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
    var color = button.color || 'teal';
    if (color.charAt(0) === '#') {
      // Color libre elegido en el editor: sus tonos se calculan aquí.
      el.className = 'key';
      var tones = colorTones(color);
      for (var name in tones) {
        if (tones.hasOwnProperty(name)) { el.style.setProperty('--' + name, tones[name]); }
      }
    } else {
      el.className = 'key c-' + color;
    }
    el.setAttribute('data-id', button.id);
    el.setAttribute('aria-label', button.label);

    if (button.action && button.action.type === 'widget') {
      el.className += ' widget w-' + button.action.widget;
      el._klikButton = button;
      el.appendChild(document.createElement('div')).className = 'wbody';
      return el;
    }
    var icon = makeIcon(button);
    // Las teclas con icono de app o imagen propia se tratan aparte en algunos temas.
    if (icon.tagName === 'IMG') { el.className += ' has-image'; }
    var label = document.createElement('div');
    label.className = 'label';
    label.textContent = button.label;
    el.appendChild(icon);
    el.appendChild(label);

    // Los toques y deslizamientos se gestionan en el documento (gestureStart…).
    el._klikButton = button;
    if (isIdle(button)) { el.className += ' idle'; }
    return el;
  }

  /**
   * @brief  Tonos de un color libre para el estilo del botón.
   *
   * Los colores de la paleta los trae pad.css; los libres («#rrggbb») se
   * calculan aquí porque Safari de iOS 10 no sabe mezclar colores en CSS.
   *
   * @param[in]  hex  {string} Color en formato «#rrggbb».
   * @return {Object} Los mismos tonos que trae pad.css para cada color de la
   *         paleta: accent, deep (sobre papel), on (símbolo sobre el color),
   *         layer (línea de capa) y led (luz del LED).
   */
  function colorTones(hex) {
    var rgb = [1, 3, 5].map(function (i) { return parseInt(hex.substr(i, 2), 16); });
    var mix = function (to, amount) {
      return 'rgb(' + rgb.map(function (c) { return Math.round(c + (to - c) * amount); }).join(', ') + ')';
    };
    // Luminancia aproximada: sobre colores claros el símbolo va oscuro.
    var light = (rgb[0] * 299 + rgb[1] * 587 + rgb[2] * 114) / 1000 > 150;
    return {
      accent: hex,
      deep: mix(0, 0.25),
      on: light ? mix(0, 0.7) : '#FFFFFF',
      layer: mix(0, 0.08),
      led: mix(255, 0.35)
    };
  }

  /**
   * @brief  Indica si un botón va apagado (app cerrada).
   *
   * Solo se apagan los botones de app cuando la app está cerrada; el resto
   * (multimedia, sistema, atajos, webs…) siempre están disponibles.
   *
   * @param[in]  button  {Object} Botón.
   * @return {boolean} true si la app del botón está cerrada.
   */
  function isIdle(button) {
    var action = button.action || {};
    // Un botón de web se enciende si su sitio está abierto en una pestaña.
    if (action.type === 'url') { return (macStatus.web || []).indexOf(action.url) < 0; }
    if (action.type !== 'app') { return false; }
    return macStatus.open.indexOf(action.name) < 0;
  }

  /**
   * @brief  Símbolo que muestra un botón según el estado del Mac.
   *
   * Un botón de Play / Pausa con el símbolo de play o de pausa enseña la
   * pausa mientras suena algo y el play cuando está parado.
   *
   * @param[in]  button  {Object} Botón.
   * @return {string} Nombre del símbolo.
   */
  function symbolName(button) {
    var icon = button.icon || {};
    var action = button.action || {};
    var media = action.type === 'media' && action.command === 'play_pause';
    if (media && (icon.name === 'play' || icon.name === 'pause')) {
      return macStatus.playing ? 'pause' : 'play';
    }
    return icon.name;
  }

  /**
   * @brief  Aplica el estado del Mac a los botones que hay en pantalla.
   *
   * Enciende o apaga los botones de app y cambia el icono de Play / Pausa
   * sin volver a pintar la cuadrícula.
   */
  function applyStatus() {
    var keys = document.querySelectorAll('.key');
    for (var i = 0; i < keys.length; i++) {
      var el = keys[i];
      var button = el._klikButton;
      if (!button) { continue; }
      el.classList.toggle('idle', isIdle(button));
      var glyph = el.querySelector('.glyph');
      if (glyph && glyph.getAttribute('data-symbol') !== symbolName(button)) {
        el.replaceChild(makeIcon(button), glyph);
      }
    }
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
      var alt = (button.action.alternatives || []).join('|');
      return '/appicon?t=' + t + '&name=' + encodeURIComponent(button.action.name) +
        (alt ? '&alt=' + encodeURIComponent(alt) : '');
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
      if (icon.kind === 'app' && button.action.fallback_url) {
        // Sin ninguna de sus apps en el Mac, el botón abre la web: se ve un globo.
        img.onerror = function () {
          var key = img.parentNode;
          if (!key) { return; }
          key.replaceChild(makeGlyph('globe'), img);
          key.className = key.className.replace(' has-image', '');
        };
      }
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
    return makeGlyph(symbolName(button));
  }

  /**
   * @brief  Crea el símbolo de un botón.
   *
   * @param[in]  name  {string} Nombre del símbolo.
   * @return {HTMLElement} Elemento del símbolo.
   */
  function makeGlyph(name) {
    var entry = KLIK_SYMBOLS[name] || KLIK_SYMBOLS.star;
    var glyph = document.createElement('div');
    glyph.className = 'glyph';
    glyph.setAttribute('data-symbol', name);
    glyph.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" ' +
      'stroke-linecap="round" stroke-linejoin="round">' + entry[0] + '</svg>';
    return glyph;
  }

  /* ------------------------------------------------------------------------
     Widgets: fecha y hora, clima, ahora suena, sistema, temporizador y pomodoro.
     La hora, el temporizador y el pomodoro se calculan aquí; el resto llega del Mac.
     ------------------------------------------------------------------------ */

  var widgetTick = null;
  /** Temporizadores por botón: { total, left (ms), endAt (ms o 0 si parado) }. */
  var timers = {};
  /** Pomodoros por botón: { key, rounds (ms), round, phase, left, endAt, done }. */
  var pomodoros = {};
  /** Momento en que llegó el último estado, para avanzar la canción entre lecturas. */
  var statusAt = 0;

  /**
   * @brief  Arranca el reloj que refresca los widgets cada segundo.
   */
  function startWidgets() {
    updateWidgets();
    if (!widgetTick) { widgetTick = setInterval(tickWidgets, 1000); }
  }

  /**
   * @brief  Refresco de cada segundo: hora, temporizadores y progreso de la canción.
   */
  function tickWidgets() {
    checkPomodoros();
    var keys = document.querySelectorAll('.key.widget');
    for (var i = 0; i < keys.length; i++) {
      var kind = keys[i]._klikButton.action.widget;
      if (kind === 'clock' || kind === 'timer' || kind === 'pomodoro' || kind === 'now_playing') { drawWidget(keys[i]); }
    }
  }

  /**
   * @brief  Vuelve a dibujar todos los widgets (al llegar datos del Mac).
   */
  function updateWidgets() {
    statusAt = Date.now();
    var keys = document.querySelectorAll('.key.widget');
    for (var i = 0; i < keys.length; i++) { drawWidget(keys[i]); }
  }

  /**
   * @brief  Dibuja el contenido de un widget con widgets.js.
   *
   * @param[in]  el  {HTMLElement} Tecla del widget.
   */
  function drawWidget(el) {
    var button = el._klikButton;
    var body = el.querySelector('.wbody');
    if (!button || !body) { return; }
    var timer = null;
    if (button.action.widget === 'timer') {
      var t = timerOf(button);
      var left = t.endAt ? Math.max(0, t.endAt - Date.now()) : t.left;
      if (left <= 0 && t.endAt) { t.endAt = 0; t.left = 0; }
      timer = { left: left, total: t.total, running: !!t.endAt };
      el.classList.toggle('done', left <= 0);
    }
    var pomodoro = null;
    if (button.action.widget === 'pomodoro') {
      var p = pomodoroOf(button);
      if (p.endAt && p.endAt <= Date.now()) { finishPhase(p); }
      pomodoro = {
        left: p.endAt ? Math.max(0, p.endAt - Date.now()) : p.left,
        total: phaseLength(p), running: !!p.endAt, done: p.done, phase: p.phase,
        round: p.round + 1, rounds: p.rounds.length, long: isLongRest(p)
      };
      el.classList.toggle('done', p.done);
      el.classList.toggle('rest', p.phase === 'rest');
      el.classList.toggle('running', !!p.endAt && !p.done);
    }
    var html = KlikWidgets.html(button.action.widget, {
      data: macStatus.widgets || {},
      big: el.className.indexOf(' big') >= 0,
      elapsed: (Date.now() - statusAt) / 1000,
      artUrl: function (key) { return '/nowart?t=' + encodeURIComponent(token) + '&k=' + encodeURIComponent(key); },
      timer: timer,
      pomodoro: pomodoro
    });
    // Solo se toca el DOM si cambia: así no parpadean las carátulas.
    if (body._html !== html) {
      body.innerHTML = html;
      body._html = html;
    }
  }

  /**
   * @brief  Estado del temporizador de un botón, creándolo si no existe.
   *
   * @param[in]  button  {Object} Botón del temporizador.
   * @return {Object} Temporizador: total y restante en ms, y fin si está en marcha.
   */
  function timerOf(button) {
    var total = (button.action.minutes || 25) * 60000;
    var t = timers[button.id];
    if (!t || t.total !== total) { t = timers[button.id] = { total: total, left: total, endAt: 0 }; }
    return t;
  }

  /**
   * @brief  Inicia, pausa o reinicia un temporizador al tocarlo.
   *
   * Parado: empieza. En marcha: se pausa. Terminado: vuelve al principio.
   *
   * @param[in]  button  {Object} Botón del temporizador.
   */
  function toggleTimer(button) {
    var t = timerOf(button);
    var now = Date.now();
    if (t.endAt) {
      t.left = Math.max(0, t.endAt - now);
      t.endAt = 0;
    } else if (t.left <= 0) {
      t.left = t.total;
    } else {
      t.endAt = now + t.left;
    }
    updateWidgets();
  }

  /**
   * @brief  Duración de la fase actual de un pomodoro.
   *
   * @param[in]  p  {Object} Estado del pomodoro.
   * @return {number} Duración en ms.
   */
  function phaseLength(p) {
    var round = p.rounds[p.round];
    return p.phase === 'focus' ? round.focus : round.rest;
  }

  /**
   * @brief  Indica si el pomodoro está en el descanso más largo de su secuencia.
   *
   * @param[in]  p  {Object} Estado del pomodoro.
   * @return {boolean} true si es un descanso más largo que el más corto.
   */
  function isLongRest(p) {
    if (p.phase !== 'rest') { return false; }
    var shortest = Infinity;
    for (var i = 0; i < p.rounds.length; i++) { shortest = Math.min(shortest, p.rounds[i].rest); }
    return p.rounds[p.round].rest > shortest;
  }

  /**
   * @brief  Estado del pomodoro de un botón, creándolo si no existe.
   *
   * Empieza parado en el enfoque de la primera vuelta. Si cambian sus vueltas
   * en el editor, vuelve a empezar.
   *
   * @param[in]  button  {Object} Botón del pomodoro.
   * @return {Object} Pomodoro: vueltas en ms, vuelta, fase, restante, fin y done.
   */
  function pomodoroOf(button) {
    var list = KlikWidgets.rounds(button.action);
    var key = JSON.stringify(list);
    var p = pomodoros[button.id];
    if (!p || p.key !== key) {
      var ms = [];
      for (var i = 0; i < list.length; i++) { ms.push({ focus: list[i].focus * 60000, rest: list[i].rest * 60000 }); }
      p = pomodoros[button.id] = { key: key, rounds: ms, round: 0, phase: 'focus', left: ms[0].focus, endAt: 0, done: false };
      updateAlarm();
    }
    return p;
  }

  /**
   * @brief  Da por acabada la fase de un pomodoro y avisa.
   *
   * Suena una vez y el borde de la pantalla parpadea (rojo tras el enfoque,
   * verde azulado tras el descanso) hasta que se toca el pomodoro.
   *
   * @param[in,out]  p  {Object} Estado del pomodoro.
   */
  function finishPhase(p) {
    p.endAt = 0;
    p.left = 0;
    p.done = true;
    chime(p.phase);
    updateAlarm();
  }

  /**
   * @brief  Olvida los pomodoros que ya no están en la configuración.
   *
   * Así no queda el borde parpadeando por un pomodoro borrado en el editor.
   */
  function forgetRemovedPomodoros() {
    var alive = {};
    for (var i = 0; i < config.pages.length; i++) {
      var buttons = config.pages[i].buttons || [];
      for (var j = 0; j < buttons.length; j++) { alive[buttons[j].id] = true; }
    }
    for (var id in pomodoros) {
      if (pomodoros.hasOwnProperty(id) && !alive[id]) { delete pomodoros[id]; }
    }
    updateAlarm();
  }

  /**
   * @brief  Comprueba cada segundo si ha acabado algún pomodoro.
   *
   * Recorre todos, también los de otras páginas, para avisar aunque el
   * widget no esté a la vista.
   */
  function checkPomodoros() {
    var now = Date.now();
    for (var id in pomodoros) {
      if (pomodoros.hasOwnProperty(id)) {
        var p = pomodoros[id];
        if (p.endAt && p.endAt <= now) { finishPhase(p); }
      }
    }
  }

  /**
   * @brief  Enciende o apaga el borde parpadeante según los pomodoros.
   *
   * Rojo si algún enfoque ha acabado; si no, verde azulado si ha acabado
   * algún descanso; apagado si no hay ninguna fase esperando.
   */
  function updateAlarm() {
    var phase = '';
    for (var id in pomodoros) {
      if (pomodoros.hasOwnProperty(id) && pomodoros[id].done) {
        if (pomodoros[id].phase === 'focus') { phase = 'focus'; break; }
        phase = 'rest';
      }
    }
    var el = document.getElementById('alarm');
    if (el) { el.className = phase ? 'alarm on ' + phase : 'alarm'; }
  }

  var audio = null;

  /**
   * @brief  Prepara el sonido aprovechando un toque del usuario.
   *
   * Safari de iOS solo deja sonar audio creado o desbloqueado durante un
   * toque, así que se llama al tocar el pomodoro.
   */
  function unlockAudio() {
    var Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) { return; }
    try {
      if (!audio) { audio = new Ctx(); }
      if (audio.state === 'suspended' && audio.resume) { audio.resume(); }
      // Un instante de silencio durante el toque deja el audio desbloqueado.
      var buffer = audio.createBuffer(1, 1, 22050);
      var source = audio.createBufferSource();
      source.buffer = buffer;
      source.connect(audio.destination);
      if (source.start) { source.start(0); } else { source.noteOn(0); }
    } catch (e) { audio = null; }
  }

  /**
   * @brief  Toca el aviso de fin de fase.
   *
   * Tres notas suaves que suben tras el enfoque (toca descansar) y bajan
   * tras el descanso (toca volver a enfocar). Sin archivos de audio.
   *
   * @param[in]  phase  {string} Fase que acaba: focus o rest.
   */
  function chime(phase) {
    if (!audio) { return; }
    try {
      if (audio.state === 'suspended' && audio.resume) { audio.resume(); }
      var notes = phase === 'focus' ? [659.25, 783.99, 1046.5] : [1046.5, 783.99, 659.25];
      var t0 = audio.currentTime + 0.05;
      for (var i = 0; i < notes.length; i++) {
        var osc = audio.createOscillator();
        var gain = audio.createGain();
        var at = t0 + i * 0.22;
        osc.type = 'sine';
        osc.frequency.value = notes[i];
        gain.gain.setValueAtTime(0.0001, at);
        gain.gain.exponentialRampToValueAtTime(0.35, at + 0.02);
        gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.9);
        osc.connect(gain);
        gain.connect(audio.destination);
        if (osc.start) { osc.start(at); osc.stop(at + 1); } else { osc.noteOn(at); osc.noteOff(at + 1); }
      }
    } catch (e) { /* Sin sonido: queda el aviso del borde. */ }
  }

  /**
   * @brief  Inicia, pausa o pasa de fase un pomodoro al tocarlo.
   *
   * Parado: empieza. En marcha: se pausa. Fase acabada: empieza la siguiente
   * (tras el enfoque, el descanso de esa vuelta; tras el descanso, el enfoque
   * de la vuelta siguiente, y tras la última, otra vez la primera).
   *
   * @param[in]  button  {Object} Botón del pomodoro.
   */
  function togglePomodoro(button) {
    var p = pomodoroOf(button);
    var now = Date.now();
    unlockAudio();
    if (p.done) {
      if (p.phase === 'focus') {
        p.phase = 'rest';
      } else {
        p.round = (p.round + 1) % p.rounds.length;
        p.phase = 'focus';
      }
      p.done = false;
      p.endAt = now + phaseLength(p);
      updateAlarm();
    } else if (p.endAt) {
      p.left = Math.max(0, p.endAt - now);
      p.endAt = 0;
    } else {
      p.endAt = now + p.left;
    }
    updateWidgets();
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
    setTimeout(function () { el.classList.remove('pressed'); }, 140);
    if (button.action && button.action.type === 'page') {
      goTo(button.action.page_id);
      return;
    }
    if (button.action && button.action.type === 'widget') {
      // Solo «Ahora suena» hace algo en el Mac (play / pausa); el temporizador
      // y el pomodoro se manejan aquí y el resto solo muestran información.
      if (button.action.widget === 'timer') { toggleTimer(button); return; }
      if (button.action.widget === 'pomodoro') { togglePomodoro(button); return; }
      if (button.action.widget !== 'now_playing') { return; }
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

  // Gestos táctiles: un toque pulsa el botón al levantar el dedo; deslizar en
  // horizontal cambia de página. Los avisos conservan sus clics normales.
  document.addEventListener('touchstart', function (e) {
    if (inOverlay(e.target)) { return; }
    e.preventDefault();
    lastTouch = Date.now();
    var t = e.changedTouches[0];
    gestureStart(t.clientX, t.clientY, e.target);
  }, { passive: false });
  document.addEventListener('touchmove', function (e) {
    // Evita el rebote y el zoom de Safari al arrastrar por la pantalla.
    e.preventDefault();
    var t = e.changedTouches[0];
    gestureMove(t.clientX, t.clientY);
  }, { passive: false });
  document.addEventListener('touchend', function (e) {
    var t = e.changedTouches[0];
    gestureEnd(t.clientX, t.clientY);
  }, false);
  document.addEventListener('touchcancel', function () {
    if (gesture && gesture.key) { gesture.key.classList.remove('pressed'); }
    gesture = null;
  }, false);

  // Ratón (Mac o pruebas en el navegador): mismo comportamiento que el dedo.
  document.addEventListener('mousedown', function (e) {
    if (Date.now() - lastTouch < 800 || inOverlay(e.target) || e.button !== 0) { return; }
    gestureStart(e.clientX, e.clientY, e.target);
  }, false);
  document.addEventListener('mousemove', function (e) { gestureMove(e.clientX, e.clientY); }, false);
  document.addEventListener('mouseup', function (e) {
    if (Date.now() - lastTouch < 800) { return; }
    gestureEnd(e.clientX, e.clientY);
  }, false);
  document.addEventListener('gesturestart', function (e) { e.preventDefault(); }, false);

  token = readToken();
  if (token) {
    connect(token);
  } else {
    setStatus('off', 'Sin emparejar');
    showNotice('Empareja este iPad', 'Abre KLIK en tu Mac y escanea el código QR con la cámara del iPad.');
  }
})();
