/*
-------------------------------------------------------------------------------
Name:     ui/editor.js
Purpose:  Lógica del editor de KLIK en el Mac: páginas, cuadrícula, botones
          y sus acciones, guardado automático y emparejamiento con QR.
Version:  v0.2.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  30/11/2026
-------------------------------------------------------------------------------
*/

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const COLORS = {
  teal: 'Verde',
  mint: 'Menta',
  coral: 'Coral',
  amber: 'Ámbar',
  graphite: 'Grafito',
  blue: 'Azul cianotipo',
};
const MEDIA = {
  play_pause: 'Play / Pausa',
  next: 'Siguiente pista',
  previous: 'Pista anterior',
  volume_up: 'Subir volumen',
  volume_down: 'Bajar volumen',
  mute: 'Silenciar',
};
/** Explicación de cada widget bajo su selector. */
const WIDGET_HINTS = {
  clock: 'La hora y la fecha del iPad. Más ancho, la fecha sale completa.',
  weather: 'Clima de donde está el Mac, de Open-Meteo. La primera vez macOS pide permiso de Localización.',
  now_playing: 'Lo que suena en Música o Spotify. Al tocarlo, pausa o reanuda. Hazlo de 2×2 para ver título y artista.',
  system: 'Uso de CPU, memoria y batería del Mac. Más grande, cada dato lleva su nombre.',
  timer: 'Toca para empezar o pausar; al acabar, el botón late hasta que lo tocas.',
  pomodoro: 'Cada vuelta es un enfoque y su descanso; tras la última, vuelve a empezar. Toca para empezar o pausar; al acabar cada fase, el botón late y al tocarlo empieza la siguiente. En el descanso se pone verde menta.',
};
const SYSTEM = {
  spotlight: 'Spotlight',
  screenshot_area: 'Captura de una zona (archivo)',
  screenshot_area_clipboard: 'Captura de una zona (portapapeles)',
  screenshot_full: 'Captura de pantalla completa',
  screenshot_tool: 'Herramienta de captura y grabación',
  mission_control: 'Mission Control',
};
const DEFAULT_ACTION = {
  shortcut: () => ({ type: 'shortcut', keys: '' }),
  media: () => ({ type: 'media', command: 'play_pause' }),
  system: () => ({ type: 'system', command: 'spotlight' }),
  app: () => ({ type: 'app', name: '' }),
  url: () => ({ type: 'url', url: 'https://' }),
  text: () => ({ type: 'text', text: '' }),
  script: () => ({ type: 'script', command: '' }),
  page: () => ({ type: 'page', page_id: state.config.pages[0].id }),
  run_shortcut: () => ({ type: 'run_shortcut', name: '' }),
  widget: () => ({ type: 'widget', widget: 'clock' }),
};

const state = { config: null, pageId: null, slot: null, saveTimer: null, justDragged: false, pageEdit: false, pendingImage: null, status: { open: [], playing: false } };
/** Caché de iconos de aplicaciones: nombre → data URL (o null si no existe). */
const appIcons = new Map();
/** Caché de imágenes propias: archivo → data URL. */
const images = new Map();
const $ = (id) => document.getElementById(id);

/**
 * @brief  Genera un identificador corto y único.
 *
 * @param[in]  prefix  {string} Prefijo del identificador (p. ej. "b" o "p").
 * @return {string} Identificador nuevo.
 */
function uid(prefix) {
  return `${prefix}-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

/**
 * @brief  Crea un elemento HTML con clase y texto opcionales.
 *
 * @param[in]  tag   {string} Etiqueta HTML.
 * @param[in]  cls   {string} Clases CSS.
 * @param[in]  text  {string} Texto del elemento.
 * @return {HTMLElement} Elemento creado.
 */
function el(tag, cls = '', text = '') {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text) node.textContent = text;
  return node;
}

/**
 * @brief  Página que se está editando.
 *
 * @return {Object} Página actual.
 */
function currentPage() {
  return state.config.pages.find((p) => p.id === state.pageId) || state.config.pages[0];
}

/**
 * @brief  Botón que ocupa una casilla de la página actual.
 *
 * @param[in]  slot  {number} Casilla de la cuadrícula.
 * @return {Object|undefined} Botón, o undefined si está vacía.
 */
function buttonAt(slot) {
  return currentPage().buttons.find((b) => b.slot === slot);
}

/**
 * @brief  Casillas que ocupa un botón, recortado a la cuadrícula (como cells() en Rust).
 *
 * @param[in]  button  {Object} Botón (usa slot, w y h).
 * @param[in]  slot    {number} Casilla de arriba a la izquierda; por defecto la del botón.
 * @param[in]  w       {number} Ancho en casillas; por defecto el del botón.
 * @param[in]  h       {number} Alto en casillas; por defecto el del botón.
 * @return {number[]} Casillas ocupadas.
 */
function cellsOf(button, slot = button.slot, w = button.w || 1, h = button.h || 1) {
  const { columns, rows } = state.config;
  const col = slot % columns;
  const row = Math.floor(slot / columns);
  w = Math.max(1, Math.min(w, columns - col));
  h = Math.max(1, Math.min(h, rows - row));
  const cells = [];
  for (let r = row; r < row + h; r++) for (let c = col; c < col + w; c++) cells.push(r * columns + c);
  return cells;
}

/**
 * @brief  Comprueba si un botón cabe en una posición y tamaño sin pisar a otros.
 *
 * @param[in]  button  {Object} Botón que se coloca.
 * @param[in]  slot    {number} Casilla de arriba a la izquierda.
 * @param[in]  w       {number} Ancho en casillas.
 * @param[in]  h       {number} Alto en casillas.
 * @param[in]  ignore  {Object[]} Otros botones que no cuentan (p. ej. el del intercambio).
 * @return {boolean} true si cabe entero dentro de la cuadrícula y sin solaparse.
 */
function fits(button, slot, w, h, ignore = []) {
  const { columns, rows } = state.config;
  if (slot % columns + w > columns || Math.floor(slot / columns) + h > rows) return false;
  const wanted = new Set(cellsOf(button, slot, w, h));
  return currentPage().buttons.every((b) =>
    b === button || ignore.includes(b) || cellsOf(b).every((c) => !wanted.has(c)));
}

/**
 * @brief  Botón que ocupa una casilla, sea la suya o una que cubre por su tamaño.
 *
 * @param[in]  slot  {number} Casilla.
 * @return {Object|undefined} Botón que la ocupa.
 */
function buttonCovering(slot) {
  return currentPage().buttons.find((b) => cellsOf(b).includes(slot));
}

/**
 * @brief  Programa el guardado de la configuración con un pequeño retardo.
 */
function scheduleSave() {
  $('save-state').className = 'save';
  $('save-state').textContent = 'Guardando…';
  clearTimeout(state.saveTimer);
  state.saveTimer = setTimeout(save, 350);
}

/**
 * @brief  Envía la configuración al backend, que la guarda y la pasa al iPad.
 */
async function save() {
  try {
    await invoke('save_config', { config: state.config });
    $('save-state').textContent = 'Guardado';
  } catch (err) {
    $('save-state').className = 'save err';
    $('save-state').textContent = String(err);
  }
}

/**
 * @brief  Vuelve a pintar toda la ventana.
 */
function render() {
  renderPages();
  renderGridSize();
  renderGrid();
  renderInspector();
  renderTheme();
}

/**
 * @brief  Pinta la lista de páginas de la barra lateral.
 */
function renderPages() {
  const list = $('pages');
  list.innerHTML = '';
  for (const page of state.config.pages) {
    const li = el('li', page.id === currentPage().id ? 'active' : '');
    li.title = page.name;
    // La inicial solo se ve con el menú minimizado.
    li.append(el('span', 'tok', (page.name.trim()[0] || '·').toUpperCase()),
      el('span', 'name', page.name), el('small', '', String(page.buttons.length)));
    li.onclick = () => {
      state.pageId = page.id;
      state.slot = null;
      state.pageEdit = false;
      state.pendingImage = null;
      render();
    };
    list.append(li);
  }
  $('page-title').textContent = currentPage().name;
}

/**
 * @brief  Pinta los selectores de columnas y filas.
 */
function renderGridSize() {
  const fill = (select, max, value) => {
    select.innerHTML = '';
    for (let i = 1; i <= max; i++) select.append(new Option(String(i), String(i), false, i === value));
  };
  fill($('columns'), 8, state.config.columns);
  fill($('rows'), 6, state.config.rows);
}

/**
 * @brief  Pinta la cuadrícula de la página actual, con arrastrar y soltar.
 */
function renderGrid() {
  const { columns, rows } = state.config;
  const grid = $('grid');
  grid.style.gridTemplateColumns = `repeat(${columns}, minmax(0, 1fr))`;
  grid.style.gridTemplateRows = `repeat(${rows}, minmax(0, 1fr))`;
  grid.style.aspectRatio = `${columns * 4} / ${rows * 4}`;
  grid.innerHTML = '';

  for (let slot = 0; slot < columns * rows; slot++) {
    const button = buttonAt(slot);
    // Las casillas que tapa un botón grande no se pintan.
    if (!button && buttonCovering(slot)) continue;
    const key = el('div', button ? 'key' : 'key empty');
    if (button) {
      paint(key, button.color);
      const cells = cellsOf(button);
      const w = cells.length > 1 ? cells[cells.length - 1] % columns - slot % columns + 1 : 1;
      const h = cells.length / w;
      key.style.gridColumn = `${slot % columns + 1} / span ${w}`;
      key.style.gridRow = `${Math.floor(slot / columns) + 1} / span ${h}`;
      if (w > 1 || h > 1) key.classList.add('big');
      // Solo los widgets anchos agrandan la letra: en uno alto y estrecho no cabría.
      if (w > 1) key.classList.add('wide');
      if (button.action.type === 'widget') {
        key.classList.add('widget', `w-${button.action.widget}`);
        key.append(el('div', 'wbody'));
        drawWidget(key, button);
      } else {
        key.classList.toggle('idle', isIdle(button));
        const icon = iconFor(button);
        if (icon.tagName === 'IMG') key.classList.add('has-image');
        key.append(icon, el('div', 'label', button.label));
      }
      key.title = button.label;
      key.onpointerdown = (e) => startDrag(e, slot, key);
      if (slot === state.slot) {
        // Dos tiradores: la esquina inferior derecha y la superior izquierda.
        for (const corner of ['br', 'tl']) {
          const grip = el('div', `resize-grip ${corner}`);
          grip.title = 'Arrastra para cambiar el tamaño';
          grip.onpointerdown = (e) => startResize(e, button, key, corner);
          key.append(grip);
        }
      }
    } else {
      key.textContent = '＋';
      key.style.gridColumn = `${slot % columns + 1}`;
      key.style.gridRow = `${Math.floor(slot / columns) + 1}`;
    }
    key.dataset.slot = String(slot);
    if (slot === state.slot) key.classList.add('selected');
    key.onclick = () => {
      // Un arrastre termina con un clic que no debe abrir la casilla.
      if (state.justDragged) return;
      selectSlot(slot);
    };
    grid.append(key);
  }
}

/**
 * @brief  Empieza a arrastrar un botón con el ratón.
 *
 * El arrastre arranca al mover el puntero unos píxeles, para no confundirlo
 * con un clic. Mientras dura, una copia del botón sigue al puntero y la
 * casilla de destino se resalta: en verde si está libre (se mueve) y en
 * ámbar si está ocupada (se intercambian). Escape lo cancela.
 *
 * @param[in]  e     {PointerEvent} Evento de pulsación.
 * @param[in]  from  {number} Casilla de origen.
 * @param[in]  key   {HTMLElement} Elemento del botón pulsado.
 */
function startDrag(e, from, key) {
  if (e.button !== 0) return;
  // Evita el arrastre nativo de imágenes de WebKit (cursor «+» de copiar).
  e.preventDefault();
  const startX = e.clientX;
  const startY = e.clientY;
  const rect = key.getBoundingClientRect();
  let ghost = null;
  let target = null;

  const setTarget = (next) => {
    if (target === next) return;
    if (target) target.classList.remove('drop-move', 'drop-swap');
    target = next;
    if (target) target.classList.add(target.classList.contains('empty') ? 'drop-move' : 'drop-swap');
  };

  const onMove = (ev) => {
    if (!ghost) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 5) return;
      ghost = key.cloneNode(true);
      ghost.classList.remove('selected');
      ghost.classList.add('ghost', `pad-${state.config.theme || 'filamento'}`);
      ghost.style.width = `${rect.width}px`;
      ghost.style.height = `${rect.height}px`;
      document.body.append(ghost);
      document.body.classList.add('is-dragging');
      key.classList.add('dragging');
    }
    ghost.style.left = `${rect.left + ev.clientX - startX}px`;
    ghost.style.top = `${rect.top + ev.clientY - startY}px`;
    const over = document.elementFromPoint(ev.clientX, ev.clientY);
    const cell = over && over.closest('#grid .key');
    setTarget(cell && cell !== key ? cell : null);
  };

  const finish = (drop) => {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('keydown', onKey);
    if (!ghost) return;
    ghost.remove();
    document.body.classList.remove('is-dragging');
    key.classList.remove('dragging');
    const to = target ? Number(target.dataset.slot) : null;
    setTarget(null);
    state.justDragged = true;
    setTimeout(() => { state.justDragged = false; }, 0);
    if (drop && to !== null) moveButton(from, to);
  };
  const onUp = () => finish(true);
  const onKey = (ev) => { if (ev.key === 'Escape') finish(false); };

  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('keydown', onKey);
}

/**
 * @brief  Crea el SVG de un símbolo de Lucide.
 *
 * @param[in]  name  {string} Nombre del símbolo.
 * @return {SVGElement} Elemento SVG listo para insertar.
 */
function symbolSvg(name) {
  const entry = KLIK_SYMBOLS[name] || KLIK_SYMBOLS.star;
  const wrap = document.createElement('div');
  wrap.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" ' +
    `stroke-linecap="round" stroke-linejoin="round">${entry[0]}</svg>`;
  return wrap.firstChild;
}

/**
 * @brief  Pide al backend una imagen (icono de app o imagen propia) y la guarda en caché.
 *
 * @param[in]  cache    {Map} Caché donde se guarda la data URL.
 * @param[in]  key      {string} Clave de la caché (nombre de la app o del archivo).
 * @param[in]  command  {string} Comando de Tauri que la devuelve.
 * @param[in]  args     {Object} Argumentos del comando.
 * @param[in]  img      {HTMLImageElement} Imagen que se rellena.
 */
function loadCached(cache, key, command, args, img) {
  if (cache.has(key)) {
    if (cache.get(key)) img.src = cache.get(key);
    return;
  }
  cache.set(key, null);
  invoke(command, args)
    // false: se ha buscado y no existe (null: se está buscando).
    .then((url) => { cache.set(key, url || false); renderGrid(); })
    .catch(() => {});
}

/**
 * @brief  Crea el icono de un botón: símbolo, icono real de la app o imagen propia.
 *
 * @param[in]  button  {Object} Botón.
 * @return {HTMLElement} Elemento del icono.
 */
function iconFor(button) {
  const icon = button.icon || {};
  if (icon.kind === 'app' && button.action.type === 'app' && button.action.name) {
    const { name, alternatives = [], fallback_url: web } = button.action;
    const key = [name, ...alternatives].join('|');
    // Sin ninguna de sus apps en el Mac, el botón abre la web: se ve un globo.
    if (web && appIcons.has(key) && appIcons.get(key) === false) {
      const glyph = el('div', 'glyph');
      glyph.append(symbolSvg('globe'));
      return glyph;
    }
    const img = el('img', 'appicon');
    img.alt = '';
    img.draggable = false;
    loadCached(appIcons, key, 'app_icon', { name, alt: alternatives }, img);
    return img;
  }
  if (icon.kind === 'image' && icon.file) {
    const img = el('img', 'photo');
    img.alt = '';
    img.draggable = false;
    loadCached(images, icon.file, 'image_data', { file: icon.file }, img);
    return img;
  }
  if (icon.kind === 'brand') {
    const img = el('img', 'brand-logo');
    img.alt = '';
    img.draggable = false;
    img.src = 'oxdabit.png';
    return img;
  }
  const glyph = el('div', 'glyph');
  glyph.append(symbolSvg(icon.name));
  return glyph;
}

/**
 * @brief  Convierte un archivo de imagen en un PNG cuadrado de 256 px.
 *
 * Recorta al centro para que la imagen llene el hueco del botón.
 *
 * @param[in]  file  {File} Imagen elegida por el usuario.
 * @return {Promise<string>} Data URL PNG.
 */
function toSquarePng(file) {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const size = 256;
      const side = Math.min(img.naturalWidth, img.naturalHeight);
      const canvas = document.createElement('canvas');
      canvas.width = size;
      canvas.height = size;
      canvas.getContext('2d').drawImage(
        img,
        (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side,
        0, 0, size, size);
      URL.revokeObjectURL(url);
      resolve(canvas.toDataURL('image/png'));
    };
    img.onerror = () => { URL.revokeObjectURL(url); reject(new Error('No se pudo leer la imagen')); };
    img.src = url;
  });
}

/**
 * @brief  Pinta el selector de icono: símbolo, icono de la app o imagen propia.
 *
 * @param[in]  kindBox  {HTMLElement} Contenedor del control segmentado.
 * @param[in]  body     {HTMLElement} Contenedor de las opciones del tipo elegido.
 * @param[in]  button   {Object} Botón que se edita.
 * @param[in]  changed  {Function} Se llama tras cada cambio.
 */
function renderIconPicker(kindBox, body, button, changed) {
  const kinds = { symbol: 'Símbolo', image: 'Imagen' };
  if (button.action.type === 'app') kinds.app = 'App';
  // El logo de 0xDA bit no se ofrece: solo lo lleva el botón de oxdabit.com.
  if (button.icon.kind === 'brand') kinds.brand = '0xDA bit';
  // «Imagen» puede estar elegida antes de escoger el archivo.
  const current = state.pendingImage === button.id ? 'image' : button.icon.kind;

  for (const [kind, text] of Object.entries(kinds)) {
    const b = el('button', kind === current ? 'active' : '', text);
    b.onclick = () => {
      if (kind === current) return;
      state.pendingImage = null;
      if (kind === 'image') {
        // Primero se marca la opción; el Finder se abre con «Elegir imagen…».
        if (button.icon.kind !== 'image') state.pendingImage = button.id;
        renderInspector();
        return;
      }
      if (kind === 'symbol') button.icon = { kind: 'symbol', name: 'star' };
      if (kind === 'app') button.icon = { kind: 'app' };
      changed();
      renderInspector();
    };
    kindBox.append(b);
  }

  if (current === 'symbol') {
    const search = el('input');
    search.placeholder = 'Buscar símbolo (luz, volumen, captura…)';
    const grid = el('div', 'symbols');
    const fill = () => {
      const q = search.value.trim().toLowerCase();
      grid.innerHTML = '';
      for (const [name, entry] of Object.entries(KLIK_SYMBOLS)) {
        if (q && !name.includes(q) && !entry[1].includes(q)) continue;
        const cell = el('button', name === button.icon.name ? 'active' : '');
        cell.title = entry[1].split(' ')[0];
        cell.append(symbolSvg(name));
        cell.onclick = () => {
          button.icon = { kind: 'symbol', name };
          for (const other of grid.children) other.classList.toggle('active', other === cell);
          changed();
        };
        grid.append(cell);
      }
    };
    search.oninput = fill;
    fill();
    body.append(search, grid);
    // Deja a la vista el símbolo elegido aunque esté al final de la lista.
    requestAnimationFrame(() => {
      const active = grid.querySelector('.active');
      if (active) grid.scrollTop = active.offsetTop - grid.clientHeight / 2;
    });
  } else if (current === 'image') {
    const hasImage = button.icon.kind === 'image';
    if (!hasImage) body.append(el('p', 'hint', 'Elige una imagen PNG, JPG o HEIC. Se recorta en cuadrado.'));
    const row = el('div', 'row');
    const pick = el('button', hasImage ? 'ghost' : 'primary', hasImage ? 'Cambiar imagen…' : 'Elegir imagen…');
    pick.onclick = () => pickImage(button, changed);
    row.append(pick);
    body.append(row);
  } else if (current === 'brand') {
    body.append(el('p', 'hint', 'Se muestra el logo de 0xDA bit.'));
  } else if (current === 'app') {
    body.append(el('p', 'hint', 'Se muestra el icono real de la aplicación que abre este botón.'));
  }
}

/**
 * @brief  Abre el selector de archivos y usa la imagen elegida como icono.
 *
 * @param[in]  button   {Object} Botón que se edita.
 * @param[in]  changed  {Function} Se llama tras el cambio.
 */
function pickImage(button, changed) {
  const input = el('input');
  input.type = 'file';
  input.accept = 'image/png,image/jpeg,image/gif,image/webp,image/heic';
  input.onchange = async () => {
    const file = input.files && input.files[0];
    if (!file) return;
    try {
      const dataUrl = await toSquarePng(file);
      const name = await invoke('save_image', { dataUrl });
      images.set(name, dataUrl);
      button.icon = { kind: 'image', file: name };
      state.pendingImage = null;
      changed();
      renderInspector();
    } catch (err) {
      $('save-state').className = 'save err';
      $('save-state').textContent = String(err);
    }
  };
  input.click();
}

/**
 * @brief  Selecciona una casilla; si está vacía, crea un botón en ella.
 *
 * @param[in]  slot  {number} Casilla pulsada.
 */
function selectSlot(slot) {
  state.pageEdit = false;
  if (state.slot !== slot) state.pendingImage = null;
  if (!buttonAt(slot)) {
    currentPage().buttons.push({
      id: uid('b'),
      slot,
      label: 'Nuevo botón',
      icon: { kind: 'symbol', name: 'star' },
      color: 'teal',
      action: DEFAULT_ACTION.shortcut(),
    });
    scheduleSave();
  }
  state.slot = slot;
  render();
}

/**
 * @brief  Mueve un botón a otra casilla, intercambiándolos si está ocupada.
 *
 * @param[in]  from  {number} Casilla de origen.
 * @param[in]  to    {number} Casilla de destino.
 */
function moveButton(from, to) {
  if (from === to) return;
  const a = buttonAt(from);
  if (!a) return;
  const b = buttonCovering(to);
  if (b === a) return;
  const aw = a.w || 1;
  const ah = a.h || 1;
  if (b && b.slot === to) {
    // Intercambio: cada uno ocupa el sitio del otro, si caben con su tamaño.
    const others = [a, b];
    if (!fits(a, to, aw, ah, others) || !fits(b, from, b.w || 1, b.h || 1, others)) return refuse(to);
    const aCells = new Set(cellsOf(a, to, aw, ah));
    if (cellsOf(b, from).some((c) => aCells.has(c))) return refuse(to);
    a.slot = to;
    b.slot = from;
  } else {
    if (!fits(a, to, aw, ah)) return refuse(to);
    a.slot = to;
  }
  state.slot = to;
  scheduleSave();
  render();
}

/**
 * @brief  Avisa de que un botón no cabe donde se ha soltado (la casilla tiembla).
 *
 * @param[in]  slot  {number} Casilla de destino.
 */
function refuse(slot) {
  const key = document.querySelector(`#grid .key[data-slot="${slot}"]`);
  if (!key) return;
  key.classList.remove('refused');
  void key.offsetWidth;
  key.classList.add('refused');
  setTimeout(() => key.classList.remove('refused'), 500);
}

/**
 * @brief  Cambia el tamaño de un botón arrastrando el tirador de una esquina.
 *
 * El tamaño sigue al puntero casilla a casilla y se queda en el último que
 * cabe sin salirse de la cuadrícula ni pisar otros botones. Escape lo cancela.
 * Con la esquina inferior derecha, la superior izquierda queda fija; con la
 * superior izquierda, queda fija la inferior derecha y el botón cambia de casilla.
 *
 * @param[in]  e       {PointerEvent} Evento de pulsación sobre el tirador.
 * @param[in]  button  {Object} Botón que se redimensiona.
 * @param[in]  key     {HTMLElement} Elemento del botón en la cuadrícula.
 * @param[in]  corner  {string} «br» (inferior derecha) o «tl» (superior izquierda).
 */
function startResize(e, button, key, corner = 'br') {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  const { columns } = state.config;
  const grid = $('grid');
  const gap = parseFloat(getComputedStyle(grid).columnGap) || 0;
  const first = key.getBoundingClientRect();
  const w0 = button.w || 1;
  const h0 = button.h || 1;
  // Tamaño de una casilla, sacado del propio botón y del hueco entre casillas.
  const cellW = (first.width - gap * (w0 - 1)) / w0;
  const cellH = (first.height - gap * (h0 - 1)) / h0;
  // Casilla de la esquina que queda fija (abajo a la derecha si se tira de arriba).
  const endCol = button.slot % columns + w0 - 1;
  const endRow = Math.floor(button.slot / columns) + h0 - 1;
  const original = { w: w0, h: h0, slot: button.slot };
  document.body.classList.add('is-resizing');

  const apply = (w, h, slot) => {
    if (w === (button.w || 1) && h === (button.h || 1) && slot === button.slot) return;
    if (slot < 0 || !fits(button, slot, w, h)) return;
    if (w > 1) button.w = w; else delete button.w;
    if (h > 1) button.h = h; else delete button.h;
    if (state.slot === button.slot) state.slot = slot;
    button.slot = slot;
    key.style.gridColumn = `${slot % columns + 1} / span ${w}`;
    key.style.gridRow = `${Math.floor(slot / columns) + 1} / span ${h}`;
  };
  const onMove = (ev) => {
    if (corner === 'tl') {
      const w = Math.max(1, Math.round((first.right - ev.clientX + gap) / (cellW + gap)));
      const h = Math.max(1, Math.round((first.bottom - ev.clientY + gap) / (cellH + gap)));
      const col = endCol - w + 1;
      const row = endRow - h + 1;
      if (col < 0 || row < 0) return;
      apply(w, h, row * columns + col);
    } else {
      const w = Math.max(1, Math.round((ev.clientX - first.left + gap) / (cellW + gap)));
      const h = Math.max(1, Math.round((ev.clientY - first.top + gap) / (cellH + gap)));
      apply(w, h, button.slot);
    }
  };
  const finish = (keep) => {
    window.removeEventListener('pointermove', onMove);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('keydown', onKey);
    document.body.classList.remove('is-resizing');
    if (!keep) apply(original.w, original.h, original.slot);
    state.justDragged = true;
    setTimeout(() => { state.justDragged = false; }, 0);
    if ((button.w || 1) !== original.w || (button.h || 1) !== original.h || button.slot !== original.slot) scheduleSave();
    render();
  };
  const onUp = () => finish(true);
  const onKey = (ev) => { if (ev.key === 'Escape') finish(false); };
  window.addEventListener('pointermove', onMove);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('keydown', onKey);
}

/**
 * @brief  Lista editable de las vueltas de un pomodoro.
 *
 * Una fila por vuelta con sus minutos de enfoque (1 a 120) y de descanso
 * (1 a 60); se pueden añadir hasta 8 y quitar mientras quede una. Un
 * pomodoro antiguo, con solo «minutes», pasa aquí a sus cuatro vueltas.
 *
 * @param[in,out]  action   {Object} Acción del widget; se rellena action.rounds.
 * @param[in]      changed  {Function} Avisa de que la configuración ha cambiado.
 * @return {HTMLElement} Bloque con la secuencia.
 */
function roundsEditor(action, changed) {
  if (!action.rounds || !action.rounds.length) {
    action.rounds = KlikWidgets.rounds(action).map((r) => ({ ...r }));
    delete action.minutes;
  }
  const box = el('div', 'rounds');
  box.append(el('div', 'rounds-title', 'Secuencia'));
  const head = el('div', 'round round-head');
  head.append(el('span'), el('span', '', 'Enfoque (min)'), el('span', '', 'Descanso (min)'), el('span'));
  box.append(head);
  const number = (round, field, max, label) => {
    const input = el('input');
    input.setAttribute('aria-label', label);
    input.type = 'number';
    input.min = '1';
    input.max = String(max);
    input.value = String(round[field]);
    input.oninput = (e) => {
      const n = Math.round(Number(e.target.value));
      if (n >= 1 && n <= max) { round[field] = n; changed(); }
    };
    return input;
  };
  const draw = () => {
    box.querySelectorAll('.round:not(.round-head), .round-add').forEach((node) => node.remove());
    action.rounds.forEach((round, i) => {
      const row = el('div', 'round');
      row.append(el('span', 'round-name', `Vuelta ${i + 1}`));
      const focus = number(round, 'focus', 120, `Minutos de enfoque de la vuelta ${i + 1}`);
      const rest = number(round, 'rest', 60, `Minutos de descanso de la vuelta ${i + 1}`);
      const remove = el('button', 'ghost round-remove', '✕');
      remove.type = 'button';
      remove.title = 'Quitar vuelta';
      remove.setAttribute('aria-label', `Quitar la vuelta ${i + 1}`);
      remove.disabled = action.rounds.length <= 1;
      remove.onclick = () => { action.rounds.splice(i, 1); changed(); draw(); };
      row.append(focus, rest, remove);
      box.append(row);
    });
    if (action.rounds.length < 8) {
      const add = el('button', 'ghost round-add', 'Añadir vuelta');
      add.type = 'button';
      add.onclick = () => {
        const last = action.rounds[action.rounds.length - 1];
        action.rounds.push({ focus: last.focus, rest: last.rest });
        changed();
        draw();
      };
      box.append(add);
    }
  };
  draw();
  return box;
}

/** Momento en que llegó el último estado del Mac, para avanzar la canción. */
let statusAt = Date.now();

/**
 * @brief  Dibuja la vista previa de un widget con los datos que manda el Mac.
 *
 * @param[in]  key     {HTMLElement} Botón del widget en la cuadrícula.
 * @param[in]  button  {Object} Botón.
 */
function drawWidget(key, button) {
  const body = key.querySelector('.wbody');
  const minutes = button.action.minutes || 25;
  const rounds = KlikWidgets.rounds(button.action);
  const html = KlikWidgets.html(button.action.widget, {
    data: state.status.widgets || {},
    big: key.classList.contains('big'),
    elapsed: (Date.now() - statusAt) / 1000,
    // La carátula de Música solo la sirve el servidor del iPad: aquí se ve la nota.
    artUrl: null,
    timer: { left: minutes * 60000, total: minutes * 60000, running: false },
    pomodoro: {
      left: rounds[0].focus * 60000, total: rounds[0].focus * 60000, running: false, done: false,
      phase: 'focus', round: 1, rounds: rounds.length, long: false,
    },
  });
  if (body._html !== html) {
    body.innerHTML = html;
    body._html = html;
  }
}

/**
 * @brief  Vuelve a dibujar los widgets de la cuadrícula (reloj y datos nuevos).
 */
function updateWidgets() {
  for (const key of document.querySelectorAll('#grid .key.widget')) {
    const button = buttonAt(Number(key.dataset.slot));
    if (button) drawWidget(key, button);
  }
}

/**
 * @brief  Pinta el panel derecho: el botón seleccionado o los datos de la página.
 */
function renderInspector() {
  const panel = $('inspector');
  panel.innerHTML = '';
  const button = state.slot === null ? null : buttonAt(state.slot);
  document.body.classList.toggle('inspector-open', state.slot !== null || state.pageEdit);
  if (button) {
    renderButtonInspector(panel, button);
  } else if (state.slot !== null) {
    renderEmptySlot(panel, state.slot);
  } else if (state.pageEdit) {
    renderPageInspector(panel, currentPage());
  } else {
    return;
  }
  const close = el('button', 'icon-btn insp-close');
  close.title = 'Cerrar';
  close.setAttribute('aria-label', 'Cerrar');
  close.append(symbolSvg('x'));
  close.onclick = closeInspector;
  panel.append(close);
}

/**
 * @brief  Pinta el panel de una casilla libre (por ejemplo, tras eliminar su botón).
 *
 * @param[in]  panel  {HTMLElement} Panel donde se pinta.
 * @param[in]  slot   {number} Casilla seleccionada.
 */
function renderEmptySlot(panel, slot) {
  panel.append(el('h2', '', 'Casilla libre'));
  panel.append(el('p', 'hint', 'Esta casilla no tiene botón. Crea uno aquí o elige otra casilla de la cuadrícula.'));
  const row = el('div', 'row');
  const create = el('button', 'primary', 'Crear botón');
  create.onclick = () => selectSlot(slot);
  row.append(create);
  panel.append(row);
}

/**
 * @brief  Cierra el panel derecho y quita la selección.
 */
function closeInspector() {
  state.slot = null;
  state.pageEdit = false;
  state.pendingImage = null;
  render();
}

/**
 * @brief  Indica si un botón va apagado (app cerrada).
 *
 * Solo se apaga en los botones de app cuya app está cerrada en el Mac.
 *
 * @param[in]  button  {Object} Botón.
 * @return {boolean} true si la app del botón está cerrada.
 */
function isIdle(button) {
  // Un botón de web se enciende si su sitio está abierto en una pestaña.
  if (button.action.type === 'url') return !(state.status.web || []).includes(button.action.url);
  if (button.action.type !== 'app') return false;
  // El Mac publica el botón con su nombre principal, aunque lo abra una alternativa.
  return !state.status.open.includes(button.action.name);
}

/**
 * @brief  Guarda el estado del Mac y enciende o apaga los botones de app.
 *
 * @param[in]  status  {Object} Apps abiertas («open») y si suena música («playing»).
 */
function setStatus(status) {
  state.status = status;
  statusAt = Date.now();
  updateWidgets();
  for (const key of document.querySelectorAll('#grid .key[data-slot]')) {
    const button = buttonAt(Number(key.dataset.slot));
    if (button) key.classList.toggle('idle', isIdle(button));
  }
}

/**
 * @brief  Aplica a un botón de la cuadrícula su color de la paleta o libre.
 *
 * @param[in]  key    {HTMLElement} Botón de la cuadrícula.
 * @param[in]  color  {string} Nombre de la paleta o color libre «#rrggbb».
 */
function paint(key, color) {
  if (color && color.startsWith('#')) {
    // Color libre: sus tonos se calculan como en el iPad (pad.js, colorTones).
    const rgb = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
    const mix = (to, amount) => `rgb(${rgb.map((c) => Math.round(c + (to - c) * amount)).join(', ')})`;
    const light = (rgb[0] * 299 + rgb[1] * 587 + rgb[2] * 114) / 1000 > 150;
    const tones = { accent: color, deep: mix(0, 0.25), on: light ? mix(0, 0.7) : '#FFFFFF', layer: mix(0, 0.08), led: mix(255, 0.35) };
    for (const [name, value] of Object.entries(tones)) key.style.setProperty(`--${name}`, value);
  } else {
    key.classList.add(`c-${color || 'teal'}`);
  }
}

/**
 * @brief  Crea la última bola de color, que abre el selector de color del Mac.
 *
 * Si el botón ya lleva un color libre, la bola lo muestra y queda marcada;
 * si no, enseña un degradado para indicar que se puede elegir cualquiera.
 *
 * @param[in]  button   {Object} Botón que se edita.
 * @param[in]  changed  {Function} Se llama tras cada cambio.
 * @return {HTMLElement} La bola con el selector dentro.
 */
function customSwatch(button, changed) {
  const custom = button.color.startsWith('#');
  const sw = el('label', `custom${custom ? ' active' : ''}`);
  sw.title = 'Otro color…';
  if (custom) sw.style.setProperty('--accent', button.color);
  const picker = el('input');
  picker.type = 'color';
  picker.value = custom ? button.color : '#1c3f6e';
  // «input» llega mientras se mueve el selector; se pinta sin rehacer el panel.
  picker.oninput = (e) => {
    button.color = e.target.value;
    sw.classList.add('active');
    sw.style.setProperty('--accent', button.color);
    for (const other of sw.parentElement.children) other.classList.toggle('active', other === sw);
    changed();
  };
  sw.append(picker);
  return sw;
}

/**
 * @brief  Pinta el formulario de un botón.
 *
 * @param[in]  panel   {HTMLElement} Panel donde se pinta.
 * @param[in]  button  {Object} Botón que se edita.
 */
function renderButtonInspector(panel, button) {
  panel.append($('tpl-button').content.cloneNode(true));
  const f = (name) => panel.querySelector(`[data-f="${name}"]`);
  const changed = () => { scheduleSave(); renderGrid(); renderPages(); };

  f('label').value = button.label;
  f('label').oninput = (e) => { button.label = e.target.value; changed(); };
  renderIconPicker(f('iconkind'), f('iconbody'), button, changed);

  for (const [color, name] of Object.entries(COLORS)) {
    const sw = el('button', `c-${color}${button.color === color ? ' active' : ''}`);
    sw.title = name;
    sw.onclick = () => { button.color = color; changed(); renderInspector(); };
    f('color').append(sw);
  }
  f('color').append(customSwatch(button, changed));

  f('type').value = button.action.type;
  f('type').onchange = (e) => {
    button.action = DEFAULT_ACTION[e.target.value]();
    // Las apps estrenan su icono real; al dejar de ser app, vuelve a un símbolo.
    if (button.action.type === 'app' && button.icon.kind === 'symbol') button.icon = { kind: 'app' };
    if (button.action.type !== 'app' && button.icon.kind === 'app') button.icon = { kind: 'symbol', name: 'star' };
    changed();
    renderInspector();
  };
  renderActionFields(f('fields'), button.action, changed);
  // Los widgets no hacen nada en el Mac, salvo «Ahora suena» (play / pausa).
  const widget = button.action.type === 'widget';
  f('test').hidden = widget && button.action.widget !== 'now_playing';
  // El icono no se ve en un widget: su contenido lo sustituye.
  for (const name of ['iconkind', 'iconbody']) {
    const box = f(name).closest('label, .field, section') || f(name);
    box.hidden = widget;
  }

  const msg = f('msg');
  f('test').onclick = async () => {
    msg.className = 'msg';
    msg.textContent = 'Probando…';
    clearTimeout(state.saveTimer);
    await save();
    try {
      await invoke('test_button', { page: currentPage().id, button: button.id });
      msg.className = 'msg ok';
      msg.textContent = 'Hecho';
    } catch (err) {
      msg.className = 'msg err';
      msg.textContent = String(err);
    }
  };
  f('delete').onclick = () => {
    const page = currentPage();
    page.buttons = page.buttons.filter((b) => b !== button);
    // La casilla sigue seleccionada: el panel queda abierto mostrándola libre.
    state.pendingImage = null;
    scheduleSave();
    render();
  };
}

/**
 * @brief  Pinta los campos propios de cada tipo de acción.
 *
 * @param[in]  box      {HTMLElement} Contenedor de los campos.
 * @param[in]  action   {Object} Acción que se edita.
 * @param[in]  changed  {Function} Se llama tras cada cambio.
 */
function renderActionFields(box, action, changed) {
  const input = (label, key, placeholder = '') => {
    const wrap = el('label', '', label);
    const field = el('input');
    field.value = action[key];
    field.placeholder = placeholder;
    field.oninput = (e) => { action[key] = e.target.value; changed(); };
    wrap.append(field);
    box.append(wrap);
    return field;
  };
  const select = (label, key, options) => {
    const wrap = el('label', '', label);
    const field = el('select');
    for (const [value, text] of Object.entries(options)) {
      field.append(new Option(text, value, false, value === action[key]));
    }
    field.onchange = (e) => { action[key] = e.target.value; changed(); };
    wrap.append(field);
    box.append(wrap);
  };

  switch (action.type) {
    case 'shortcut': {
      const field = input('Combinación', 'keys', 'Pulsa las teclas aquí');
      field.onkeydown = (e) => {
        const combo = comboFromEvent(e);
        if (!combo) return;
        e.preventDefault();
        field.value = combo;
        action.keys = combo;
        changed();
      };
      box.append(el('p', 'hint', 'Pulsa la combinación con el campo seleccionado o escríbela (p. ej. cmd+shift+4).'));
      break;
    }
    case 'media':
      select('Orden', 'command', MEDIA);
      break;
    case 'system':
      select('Función', 'command', SYSTEM);
      box.append(el('p', 'hint', 'Usa el atajo que tengas configurado en Ajustes del Sistema → Teclado → Funciones rápidas.'));
      break;
    case 'app': {
      // Las apps alternativas y la web de respaldo (como en el botón de ChatGPT de
      // serie) se guardan y se usan, pero no se editan aquí.
      input('Nombre de la aplicación', 'name', 'Safari');
      break;
    }
    case 'widget': {
      const kinds = {};
      for (const [kind, [name]] of Object.entries(KlikWidgets.KINDS)) kinds[kind] = name;
      const wrap = el('label', '', 'Widget');
      const field = el('select');
      for (const [value, text] of Object.entries(kinds)) field.append(new Option(text, value, false, value === action.widget));
      field.onchange = (e) => {
        action.widget = e.target.value;
        delete action.rounds;
        if (action.widget === 'timer') action.minutes = action.minutes || 25;
        else if (action.widget === 'pomodoro') {
          action.rounds = KlikWidgets.rounds({});
          delete action.minutes;
        } else delete action.minutes;
        changed();
        renderInspector();
      };
      wrap.append(field);
      box.append(wrap);
      if (action.widget === 'timer') {
        const mins = el('label', '', 'Minutos');
        const num = el('input');
        num.type = 'number';
        num.min = '1';
        num.max = '600';
        num.value = String(action.minutes || 25);
        num.oninput = (e) => {
          const n = Math.round(Number(e.target.value));
          if (n >= 1 && n <= 600) { action.minutes = n; changed(); }
        };
        mins.append(num);
        box.append(mins);
      }
      if (action.widget === 'pomodoro') box.append(roundsEditor(action, changed));
      box.append(el('p', 'hint', WIDGET_HINTS[action.widget] || ''));
      break;
    }
    case 'url':
      input('Dirección', 'url', 'https://oxdabit.com');
      break;
    case 'text':
      input('Texto', 'text', 'Hola desde KLIK');
      break;
    case 'script':
      input('Comando de shell', 'command', 'say "hola"');
      box.append(el('p', 'hint', 'Se ejecuta con /bin/sh en tu Mac. Úsalo solo con comandos de confianza.'));
      break;
    case 'run_shortcut': {
      const field = input('Nombre del atajo', 'name', 'Luz salón');
      const list = el('datalist');
      list.id = 'shortcut-list';
      field.setAttribute('list', list.id);
      box.append(list);
      invoke('list_shortcuts')
        .then((names) => { for (const n of names) list.append(new Option(n, n)); })
        .catch(() => {});
      box.append(el('p', 'hint', 'Crea el atajo en la app Atajos (p. ej. con «Controlar Casa» para un accesorio de HomeKit) y escribe aquí su nombre exacto.'));
      break;
    }
    case 'page': {
      const pages = Object.fromEntries(state.config.pages.map((p) => [p.id, p.name]));
      select('Página de destino', 'page_id', pages);
      break;
    }
  }
}

/**
 * @brief  Convierte una pulsación de teclado en un atajo de texto.
 *
 * @param[in]  e  {KeyboardEvent} Evento de teclado.
 * @return {string|null} Atajo como "cmd+shift+4", o null si solo hay modificadores o no hay ninguno.
 */
function comboFromEvent(e) {
  const named = {
    Space: 'space', Enter: 'enter', Tab: 'tab', Escape: 'esc', Backspace: 'delete',
    ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right',
    Home: 'home', End: 'end', PageUp: 'pageup', PageDown: 'pagedown',
  };
  let key = null;
  if (named[e.code]) key = named[e.code];
  else if (/^Key[A-Z]$/.test(e.code)) key = e.code.slice(3).toLowerCase();
  else if (/^Digit\d$/.test(e.code)) key = e.code.slice(5);
  else if (/^F\d{1,2}$/.test(e.code)) key = e.code.toLowerCase();
  else if (e.key.length === 1) key = e.key.toLowerCase();
  if (!key) return null;

  const mods = [];
  if (e.metaKey) mods.push('cmd');
  if (e.ctrlKey) mods.push('ctrl');
  if (e.altKey) mods.push('alt');
  if (e.shiftKey) mods.push('shift');
  // Sin modificadores se deja escribir con normalidad, salvo teclas con nombre.
  if (!mods.length && !named[e.code] && !/^F\d/.test(e.code)) return null;
  return [...mods, key].join('+');
}

/**
 * @brief  Pinta el formulario de la página actual.
 *
 * @param[in]  panel  {HTMLElement} Panel donde se pinta.
 * @param[in]  page   {Object} Página que se edita.
 */
function renderPageInspector(panel, page) {
  panel.append($('tpl-page').content.cloneNode(true));
  const f = (name) => panel.querySelector(`[data-f="${name}"]`);
  const pages = state.config.pages;

  f('name').value = page.name;
  f('name').oninput = (e) => { page.name = e.target.value || 'Sin nombre'; scheduleSave(); renderPages(); };

  const move = (delta) => {
    const i = pages.indexOf(page);
    const j = i + delta;
    if (j < 0 || j >= pages.length) return;
    [pages[i], pages[j]] = [pages[j], pages[i]];
    scheduleSave();
    render();
  };
  f('left').onclick = () => move(-1);
  f('right').onclick = () => move(1);

  f('delete').disabled = pages.length < 2;
  f('delete').onclick = async () => {
    if (!(await askConfirm('Eliminar página', `Se eliminará «${page.name}» con todos sus botones.`, 'Eliminar', 'danger'))) return;
    state.config.pages = pages.filter((p) => p !== page);
    state.pageId = state.config.pages[0].id;
    scheduleSave();
    render();
  };
}

/**
 * @brief  Muestra un diálogo propio con varias opciones y espera la respuesta.
 *
 * Sustituye a confirm(), que el webview de Tauri no muestra (devuelve
 * «no» sin preguntar).
 *
 * @param[in]  title    {string} Título del diálogo.
 * @param[in]  text     {string} Explicación.
 * @param[in]  choices  {Array<{label: string, value: string, kind?: string}>}
 *                      Botones, de izquierda a derecha; kind es 'primary' o 'danger'.
 * @return {Promise<string|null>} Valor del botón pulsado, o null si se cancela.
 */
function askChoice(title, text, choices) {
  return new Promise((resolve) => {
    const overlay = el('div', 'modal');
    const box = el('div', 'modal-box');
    box.append(el('h3', '', title), el('p', '', text));
    const row = el('div', 'row');
    const close = (value) => {
      document.removeEventListener('keydown', onKey, true);
      overlay.remove();
      resolve(value);
    };
    const onKey = (ev) => {
      if (ev.key === 'Escape') { ev.stopPropagation(); close(null); }
    };
    const cancel = el('button', 'ghost', 'Cancelar');
    cancel.onclick = () => close(null);
    row.append(cancel);
    for (const choice of choices) {
      const btn = el('button', choice.kind || 'primary', choice.label);
      btn.onclick = () => close(choice.value);
      row.append(btn);
    }
    box.append(row);
    overlay.append(box);
    overlay.onclick = (ev) => { if (ev.target === overlay) close(null); };
    document.addEventListener('keydown', onKey, true);
    document.body.append(overlay);
    row.lastChild.focus();
  });
}

/**
 * @brief  Pide confirmación con un diálogo propio.
 *
 * @param[in]  title  {string} Título del diálogo.
 * @param[in]  text   {string} Explicación.
 * @param[in]  label  {string} Texto del botón que confirma.
 * @param[in]  kind   {string} Estilo del botón: 'primary' o 'danger'.
 * @return {Promise<boolean>} true si se confirma.
 */
async function askConfirm(title, text, label, kind = 'primary') {
  return (await askChoice(title, text, [{ label, value: 'ok', kind }])) === 'ok';
}

/**
 * @brief  Cambia el tamaño de la cuadrícula conservando la posición de cada botón.
 *
 * Cada botón mantiene su fila y su columna. Los que queden fuera (al quitar
 * columnas o filas) se pueden recolocar en los huecos libres o eliminar.
 *
 * @param[in]  columns  {number} Columnas nuevas.
 * @param[in]  rows     {number} Filas nuevas.
 */
async function resizeGrid(columns, rows) {
  const oldColumns = state.config.columns;
  const plan = state.config.pages.map((page) => {
    const kept = [];
    const outside = [];
    for (const b of page.buttons) {
      const r = Math.floor(b.slot / oldColumns);
      const c = b.slot % oldColumns;
      if (r < rows && c < columns) kept.push([b, r * columns + c]);
      else outside.push(b);
    }
    return { page, kept, outside };
  });
  const lost = plan.reduce((n, p) => n + p.outside.length, 0);

  let relocate = false;
  if (lost) {
    // Los recolocados van a casillas sueltas, sin contar las que tapan los grandes.
    const room = (p) => columns * rows - p.kept.reduce((n, [b, slot]) =>
      n + Math.min(b.w || 1, columns - slot % columns) * Math.min(b.h || 1, rows - Math.floor(slot / columns)), 0);
    const enough = plan.every((p) => p.outside.length <= room(p));
    const choices = [{ label: 'Eliminar', value: 'delete', kind: 'danger' }];
    if (enough) choices.push({ label: 'Recolocar', value: 'move', kind: 'primary' });
    const answer = await askChoice(
      'Botones fuera de la cuadrícula',
      `${lost === 1 ? 'Un botón queda' : `${lost} botones quedan`} fuera del nuevo tamaño. ` +
        (enough ? 'Puedes recolocarlos en los huecos libres o eliminarlos.' : 'No caben en los huecos libres.'),
      choices);
    if (!answer) return renderGridSize();
    relocate = answer === 'move';
  }

  for (const { page, kept, outside } of plan) {
    const used = new Set();
    for (const [b, slot] of kept) {
      b.slot = slot;
      // Un botón grande se recorta para no salirse de la nueva cuadrícula.
      const w = Math.min(b.w || 1, columns - slot % columns);
      const h = Math.min(b.h || 1, rows - Math.floor(slot / columns));
      if (w > 1) b.w = w; else delete b.w;
      if (h > 1) b.h = h; else delete b.h;
      for (let r = 0; r < h; r++) for (let c = 0; c < w; c++) used.add(slot + r * columns + c);
    }
    page.buttons = kept.map(([b]) => b);
    if (relocate) {
      let free = 0;
      for (const b of outside) {
        while (used.has(free)) free++;
        b.slot = free;
        delete b.w;
        delete b.h;
        used.add(free);
        page.buttons.push(b);
      }
    }
  }
  state.config.columns = columns;
  state.config.rows = rows;
  state.slot = null;
  scheduleSave();
  render();
}

// ---------------------------------------------------------------------------
// Asistente de la página Apps
// ---------------------------------------------------------------------------

/** Apps que el asistente propone marcadas la primera vez (nombre del bundle). */
const SUGGESTED_APPS = ['Safari', 'Finder', 'Music', 'Terminal', 'Mail', 'Calendar', 'Notes', 'System Settings'];
/** Colores que se reparten, por turnos, entre los botones nuevos de la página Apps. */
const APP_COLORS = ['teal', 'mint', 'coral', 'amber', 'graphite'];
/** Tamaños a los que el asistente propone ampliar la botonera, de menor a mayor. */
const BIGGER_GRIDS = [[6, 6], [8, 6]];

const wizard = { apps: [], chosen: [], firstRun: false, pending: null, observer: null };

/**
 * @brief  Página Apps de la configuración: la de id «apps» o, si no, la que se llame así.
 *
 * @return {Object|undefined} Página, o undefined si no hay ninguna.
 */
function appsPage() {
  return state.config.pages.find((p) => p.id === 'apps') ||
    state.config.pages.find((p) => p.name.trim().toLowerCase() === 'apps');
}

/**
 * @brief  Casillas de la página Apps que pueden ocupar botones de app.
 *
 * Son todas menos las que ocupan los botones que no abren una app, que el
 * asistente deja donde están.
 *
 * @return {number} Número de casillas.
 */
function appsCapacity() {
  const { columns, rows } = state.config;
  const page = appsPage();
  const taken = page ? page.buttons.filter((b) => b.action.type !== 'app')
    .reduce((n, b) => n + cellsOf(b).length, 0) : 0;
  return columns * rows - taken;
}

/**
 * @brief  Texto sin acentos y en minúsculas, para buscar.
 *
 * @param[in]  text  {string} Texto.
 * @return {string} Texto normalizado.
 */
function fold(text) {
  return text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
}

/**
 * @brief  Abre el asistente para elegir las apps de la página Apps.
 *
 * La primera vez propone marcadas unas cuantas apps habituales; después
 * parte de las apps que ya tiene la página.
 *
 * @param[in]  firstRun  {boolean} true si es el primer arranque de KLIK.
 */
async function openAppsWizard(firstRun) {
  closePops();
  setConnectOpen(false);
  wizard.firstRun = firstRun;
  wizard.pending = null;
  $('apps-intro').textContent = firstRun
    ? 'Marca las apps que quieres abrir desde la página Apps del iPad. La Home se queda como viene de serie, y siempre puedes volver aquí con «Elegir apps».'
    : 'Marca las apps de la página Apps. Los botones que no abren una app se quedan donde están.';
  $('apps-skip').textContent = firstRun ? 'Ahora no' : 'Cancelar';
  $('apps-search').value = '';
  $('apps-limit').classList.add('hidden');
  $('apps-list').replaceChildren(el('p', 'apps-empty', 'Buscando las apps del Mac…'));
  $('apps-modal').classList.remove('hidden');

  if (!wizard.apps.length) {
    try {
      wizard.apps = (await invoke('installed_apps')).map((a) => ({ name: a.name, label: a.label.normalize('NFC') }));
    } catch (err) {
      $('apps-list').replaceChildren(el('p', 'apps-empty', `No se pudieron leer las apps del Mac: ${err}`));
      return;
    }
  }
  const page = appsPage();
  const current = page ? page.buttons.filter((b) => b.action.type === 'app' && b.action.name)
    .sort((a, b) => a.slot - b.slot) : [];
  // Las apps de la página que no aparecen en la lista (otro nombre, no instaladas) también se ven.
  for (const b of current) {
    if (!wizard.apps.some((a) => a.name === b.action.name)) wizard.apps.push({ name: b.action.name, label: b.label || b.action.name });
  }
  wizard.apps.sort((a, b) => a.label.localeCompare(b.label, 'es'));
  const installed = new Set(wizard.apps.map((a) => a.name));
  wizard.chosen = (firstRun || !page ? SUGGESTED_APPS.filter((n) => installed.has(n)) : current.map((b) => b.action.name))
    .slice(0, appsCapacity());
  renderAppsList();
  $('apps-search').focus();
}

/**
 * @brief  Cierra el asistente sin guardar.
 *
 * Si es el primer arranque y no hay iPad conectado, abre después la
 * ventana de conexión, que es el siguiente paso.
 */
function closeAppsWizard() {
  $('apps-modal').classList.add('hidden');
  if (wizard.firstRun && !$('ipad-chip').classList.contains('on')) setConnectOpen(true);
  wizard.firstRun = false;
}

/**
 * @brief  Pinta la lista de apps del asistente, filtrada por la búsqueda.
 */
function renderAppsList() {
  const list = $('apps-list');
  const scroll = list.scrollTop;
  const query = fold($('apps-search').value.trim());
  const match = (a) => !query || fold(a.label).includes(query) || fold(a.name).includes(query);
  const suggested = SUGGESTED_APPS.map((n) => wizard.apps.find((a) => a.name === n)).filter((a) => a && match(a));
  const rest = wizard.apps.filter((a) => !SUGGESTED_APPS.includes(a.name) && match(a));

  if (wizard.observer) wizard.observer.disconnect();
  // Los iconos se piden al Mac solo cuando la app aparece en pantalla.
  wizard.observer = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      wizard.observer.unobserve(entry.target);
      loadAppIcon(entry.target);
    }
  }, { root: list, rootMargin: '120px' });

  list.replaceChildren();
  if (suggested.length) list.append(el('h4', '', 'Sugeridas'), appsGrid(suggested));
  if (rest.length) list.append(el('h4', '', suggested.length ? 'Todas las apps' : 'Apps'), appsGrid(rest));
  if (!suggested.length && !rest.length) list.append(el('p', 'apps-empty', `Ninguna app coincide con «${$('apps-search').value.trim()}».`));
  list.scrollTop = scroll;
  updateAppsCount();
}

/**
 * @brief  Rejilla de apps marcables del asistente.
 *
 * @param[in]  apps  {Array<{name: string, label: string}>} Apps que se muestran.
 * @return {HTMLElement} Rejilla.
 */
function appsGrid(apps) {
  const grid = el('div', 'apps-grid');
  for (const app of apps) {
    const item = el('label', 'app-item');
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.checked = wizard.chosen.includes(app.name);
    box.onchange = () => toggleApp(app, box);
    const img = el('img', 'app-icon');
    img.alt = '';
    img.draggable = false;
    img.dataset.app = app.name;
    wizard.observer.observe(img);
    const mark = el('span', 'app-check');
    mark.append(symbolSvg('check'));
    item.append(box, img, el('span', 'app-name', app.label), mark);
    grid.append(item);
  }
  return grid;
}

/**
 * @brief  Pone el icono real de una app en la lista del asistente.
 *
 * Usa la misma caché que los botones de la cuadrícula.
 *
 * @param[in]  img  {HTMLImageElement} Imagen con el nombre de la app en data-app.
 */
function loadAppIcon(img) {
  const name = img.dataset.app;
  const cached = appIcons.get(name);
  if (cached) { img.src = cached; return; }
  if (cached === false) return;
  invoke('app_icon', { name, alt: [] })
    .then((url) => {
      if (!appIcons.has(name) || appIcons.get(name) === null) appIcons.set(name, url || false);
      if (url) img.src = url;
    })
    .catch(() => {});
}

/**
 * @brief  Marca o desmarca una app; si ya no hay sitio, explica cómo hacerlo.
 *
 * @param[in]  app  {Object} App de la lista.
 * @param[in]  box  {HTMLInputElement} Casilla que se ha pulsado.
 */
function toggleApp(app, box) {
  if (!box.checked) {
    wizard.chosen = wizard.chosen.filter((n) => n !== app.name);
    $('apps-limit').classList.add('hidden');
    updateAppsCount();
    return;
  }
  if (wizard.chosen.length >= appsCapacity()) {
    box.checked = false;
    wizard.pending = app.name;
    showAppsLimit();
    return;
  }
  wizard.chosen.push(app.name);
  updateAppsCount();
}

/**
 * @brief  Avisa de que la página Apps está llena y ofrece ampliar la botonera.
 */
function showAppsLimit() {
  const { columns, rows } = state.config;
  const capacity = appsCapacity();
  const bigger = BIGGER_GRIDS.find(([c, r]) => c >= columns && r >= rows && c * r > columns * rows);
  let text = `La página Apps tiene ${capacity} casillas y ya están todas elegidas. `;
  text += bigger
    ? `Amplía la botonera a ${bigger[0]} × ${bigger[1]} o, al terminar, crea otra página en el editor para el resto.`
    : 'Al terminar, crea otra página en el editor para el resto.';
  $('apps-limit-text').textContent = text;
  const grow = $('apps-grow');
  grow.classList.toggle('hidden', !bigger);
  if (bigger) {
    grow.textContent = `Ampliar a ${bigger[0]} × ${bigger[1]}`;
    grow.title = 'Cambia la botonera de todas las páginas; los botones de la Home no se mueven';
    grow.onclick = async () => {
      await resizeGrid(bigger[0], bigger[1]);
      if (wizard.pending && !wizard.chosen.includes(wizard.pending)) wizard.chosen.push(wizard.pending);
      wizard.pending = null;
      $('apps-limit').classList.add('hidden');
      renderAppsList();
    };
  }
  $('apps-limit').classList.remove('hidden');
}

/**
 * @brief  Actualiza el contador «n de m» y el botón Guardar del asistente.
 */
function updateAppsCount() {
  const n = wizard.chosen.length;
  $('apps-count').textContent = `${n} de ${appsCapacity()} casillas`;
}

/**
 * @brief  Guarda las apps elegidas en la página Apps.
 *
 * Los botones que no abren una app se quedan en su casilla. Las apps se
 * colocan, en el orden en que se marcaron, en las casillas libres. Las que
 * ya estaban conservan su color y su icono; las nuevas reciben un color
 * por turnos. Si no hay página Apps, se crea.
 */
function saveApps() {
  let page = appsPage();
  if (!page) {
    page = { id: 'apps', name: 'Apps', buttons: [] };
    state.config.pages.push(page);
  }
  const others = page.buttons.filter((b) => b.action.type !== 'app');
  const previous = new Map(page.buttons.filter((b) => b.action.type === 'app').map((b) => [b.action.name, b]));
  const used = new Set();
  for (const b of others) for (const cell of cellsOf(b)) used.add(cell);
  const buttons = [...others];
  let free = 0;
  wizard.chosen.forEach((name, i) => {
    while (used.has(free)) free++;
    const app = wizard.apps.find((a) => a.name === name);
    const button = previous.get(name) || {
      id: uid('b'),
      label: app ? app.label : name,
      icon: { kind: 'app' },
      color: APP_COLORS[i % APP_COLORS.length],
      action: { type: 'app', name },
    };
    button.slot = free;
    delete button.w;
    delete button.h;
    used.add(free);
    buttons.push(button);
  });
  page.buttons = buttons;
  state.pageId = page.id;
  state.slot = null;
  state.pageEdit = false;
  scheduleSave();
  render();
  closeAppsWizard();
}

/**
 * @brief  Pide al backend la URL de conexión y pinta el QR.
 */
async function refreshConnection() {
  const info = await invoke('connection_info');
  $('qr').innerHTML = info.qr_svg;
  $('url').textContent = info.url;
  setClients(info.clients);
}

/**
 * @brief  Actualiza el indicador de iPad conectados.
 *
 * @param[in]  n  {number} Número de iPad conectados.
 */
function setClients(n) {
  const connected = n > 0;
  $('ipad-chip').classList.toggle('on', connected);
  $('ipad-label').textContent = connected ? 'iPad conectado' : 'Conectar iPad';
  $('ipad-chip').title = connected ? 'iPad conectado' : 'Conectar el iPad';
  // Con el iPad conectado no hace falta el QR: solo la opción de regenerar la conexión.
  $('connect-title').textContent = connected ? 'Conexión del iPad' : 'Conectar el iPad';
  $('paired').classList.toggle('hidden', !connected);
  $('paired-actions').classList.toggle('hidden', !connected);
  $('pairing').classList.toggle('hidden', connected);
}

/**
 * @brief  Abre o cierra la ventana de conexión del iPad.
 *
 * @param[in]  open  {boolean} true para abrirla.
 */
function setConnectOpen(open) {
  $('connect-modal').classList.toggle('hidden', !open);
}

/**
 * @brief  Abre o cierra un menú del pie del lateral (Botonera o Plantillas).
 *
 * Solo hay uno abierto a la vez: al abrir uno se cierra el otro.
 *
 * @param[in]  name  {string} «board» (Botonera) o «templates» (Plantillas).
 * @param[in]  open  {boolean} true para abrirlo.
 */
function setPopOpen(name, open) {
  for (const pop of ['board', 'templates']) {
    const show = open && pop === name;
    if (pop !== name && !show && !open) continue;
    $(`${pop}-pop`).classList.toggle('hidden', !show);
    $(`${pop}-btn`).setAttribute('aria-expanded', String(show));
  }
}

/**
 * @brief  Cierra los menús del pie del lateral.
 */
function closePops() {
  setPopOpen('board', false);
  setPopOpen('templates', false);
}

/**
 * @brief  Genera un token nuevo, desconecta el iPad y muestra el QR nuevo.
 *
 * @param[in]  question  {string} Pregunta de confirmación.
 */
async function regenerateConnection(question) {
  if (!(await askConfirm('Regenerar conexión', question, 'Regenerar'))) return;
  await invoke('regenerate_token');
  await refreshConnection();
  setClients(0);
}

/**
 * @brief  Marca el tema de la botonera elegido y lo aplica a la vista previa.
 */
function renderTheme() {
  const theme = state.config.theme || 'filamento';
  for (const b of $('theme').children) b.classList.toggle('active', b.dataset.theme === theme);
  for (const name of ['cianotipo', 'placa', 'filamento', 'cuaderno']) {
    $('grid').classList.toggle(`pad-${name}`, name === theme);
  }
}

/**
 * @brief  Muestra u oculta el menú lateral y recuerda la elección.
 *
 * @param[in]  hidden  {boolean} true para ocultarlo.
 */
function setSideHidden(hidden) {
  document.body.classList.toggle('side-hidden', hidden);
  const label = hidden ? 'Mostrar el menú' : 'Minimizar el menú';
  $('toggle-side').title = label;
  $('toggle-side').setAttribute('aria-label', label);
  localStorage.setItem('klik.sideHidden', hidden ? '1' : '0');
}

/**
 * @brief  Arranca el editor: carga datos y engancha los controles fijos.
 */
async function init() {
  state.config = await invoke('get_config');
  state.pageId = state.config.pages[0].id;
  render();
  await refreshConnection();

  listen('klik://clients', (event) => setClients(event.payload));
  listen('klik://status', (event) => setStatus(event.payload));
  invoke('app_status').then(setStatus).catch(() => {});
  setInterval(updateWidgets, 1000);
  // «Conectar iPad…» del menú de la barra de menús abre directamente la ventana de conexión.
  listen('klik://open-connect', () => { closePops(); setConnectOpen(true); });
  // Al cambiar de perfil desde la barra de menús, se cargan sus páginas.
  listen('klik://config-reloaded', async () => {
    state.config = await invoke('get_config');
    state.pageId = state.config.pages[0].id;
    state.slot = null;
    state.pageEdit = false;
    state.pendingImage = null;
    render();
  });

  $('toggle-side').append(symbolSvg('panel-left'));
  $('toggle-side').onclick = () => setSideHidden(!document.body.classList.contains('side-hidden'));
  setSideHidden(localStorage.getItem('klik.sideHidden') === '1');

  $('add-page').append(symbolSvg('plus'));
  $('edit-page').append(symbolSvg('pencil'));
  $('edit-page').onclick = () => { state.slot = null; state.pageEdit = true; render(); };
  $('board-icon').append(symbolSvg('sliders-horizontal'));
  $('templates-icon').append(symbolSvg('layout-grid'));
  $('connect-close').append(symbolSvg('x'));

  $('ipad-chip').onclick = () => { closePops(); setConnectOpen(true); };
  $('connect-close').onclick = () => setConnectOpen(false);
  $('connect-modal').onclick = (e) => { if (e.target === $('connect-modal')) setConnectOpen(false); };
  $('board-btn').onclick = (e) => {
    e.stopPropagation();
    setPopOpen('board', $('board-pop').classList.contains('hidden'));
  };
  $('board-pop').onclick = (e) => e.stopPropagation();
  $('templates-btn').onclick = (e) => {
    e.stopPropagation();
    setPopOpen('templates', $('templates-pop').classList.contains('hidden'));
  };
  $('templates-pop').onclick = (e) => e.stopPropagation();
  document.addEventListener('click', closePops);
  $('apps-icon').append(symbolSvg('app-window'));
  $('apps-close').append(symbolSvg('x'));
  $('apps-btn').onclick = () => openAppsWizard(false);
  $('apps-close').onclick = closeAppsWizard;
  $('apps-skip').onclick = closeAppsWizard;
  $('apps-save').onclick = saveApps;
  $('apps-search').oninput = renderAppsList;
  $('apps-modal').onclick = (e) => { if (e.target === $('apps-modal')) closeAppsWizard(); };
  window.__TAURI__.app.getVersion().then((v) => { $('version').textContent = `KLIK v${v}`; }).catch(() => {});

  // La primera vez que se abre KLIK, el asistente de Apps va antes que la conexión.
  if (await invoke('take_first_run')) openAppsWizard(true);
  // Sin iPad conectado al abrir KLIK, se muestra directamente el QR.
  else if (!$('ipad-chip').classList.contains('on')) setConnectOpen(true);

  $('regenerate').onclick = () => regenerateConnection(
    'Se desconectará el iPad y se generará un código nuevo que tendrás que volver a escanear. ¿Continuar?');

  for (const b of $('theme').children) {
    b.onclick = () => { state.config.theme = b.dataset.theme; renderTheme(); scheduleSave(); };
  }

  $('add-page').onclick = () => {
    const page = { id: uid('p'), name: `Página ${state.config.pages.length + 1}`, buttons: [] };
    state.config.pages.push(page);
    state.pageId = page.id;
    state.slot = null;
    scheduleSave();
    render();
  };
  $('columns').onchange = (e) => resizeGrid(Number(e.target.value), state.config.rows);
  $('rows').onchange = (e) => resizeGrid(state.config.columns, Number(e.target.value));
  $('copy-url').onclick = async () => {
    await navigator.clipboard.writeText($('url').textContent);
    $('copy-url').textContent = 'Copiado';
    setTimeout(() => { $('copy-url').textContent = 'Copiar enlace'; }, 1500);
  };
  $('renew').onclick = () => regenerateConnection('El código actual dejará de valer. ¿Renovarlo?');
  document.addEventListener('keydown', (e) => {
    if (e.target.tagName === 'INPUT' && e.target.id !== 'apps-search') return;
    if (e.key !== 'Escape') return;
    // Escape cierra primero lo que esté abierto encima y, si no hay nada, deselecciona.
    if (!$('board-pop').classList.contains('hidden') || !$('templates-pop').classList.contains('hidden')) return closePops();
    if (!$('connect-modal').classList.contains('hidden')) return setConnectOpen(false);
    if (!$('apps-modal').classList.contains('hidden')) return closeAppsWizard();
    closeInspector();
  });
}

init().catch((err) => {
  $('save-state').className = 'save err';
  $('save-state').textContent = `Error al iniciar: ${err}`;
});
