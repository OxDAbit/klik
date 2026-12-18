/*
-------------------------------------------------------------------------------
Name:     scripts/build-symbols.mjs
Purpose:  Genera pad/symbols.js y ui/symbols.js con la selección de símbolos
          de Lucide que ofrece KLIK, cada uno con palabras clave en
          castellano para el buscador del editor.
          Uso: node scripts/build-symbols.mjs
Version:  v0.1.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  01/12/2026
-------------------------------------------------------------------------------
*/

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const iconsDir = join(root, 'node_modules', 'lucide-static', 'icons');
const version = JSON.parse(readFileSync(join(root, 'node_modules', 'lucide-static', 'package.json'), 'utf8')).version;

/** Símbolos disponibles: nombre en Lucide → palabras clave en castellano. */
const SYMBOLS = {
  // Multimedia y sonido
  'play': 'play reproducir pausa',
  'pause': 'pausa',
  'skip-back': 'anterior pista atrás',
  'skip-forward': 'siguiente pista adelante',
  'rewind': 'rebobinar',
  'fast-forward': 'avanzar',
  'square': 'parar stop cuadrado',
  'repeat': 'repetir',
  'shuffle': 'aleatorio',
  'volume': 'volumen',
  'volume-1': 'bajar volumen',
  'volume-2': 'subir volumen',
  'volume-x': 'silencio silenciar mute',
  'mic': 'micrófono',
  'mic-off': 'micrófono silenciar',
  'music': 'música canción',
  'headphones': 'auriculares',
  'speaker': 'altavoz',
  'radio': 'radio',
  'podcast': 'podcast',
  // Edición y sistema
  'copy': 'copiar',
  'clipboard-paste': 'pegar portapapeles',
  'scissors': 'cortar tijeras',
  'undo-2': 'deshacer',
  'redo-2': 'rehacer',
  'save': 'guardar',
  'search': 'buscar spotlight lupa',
  'camera': 'cámara captura foto',
  'scan-line': 'captura escanear pantalla',
  'screen-share': 'compartir pantalla',
  'monitor': 'pantalla monitor',
  'laptop': 'portátil mac',
  'keyboard': 'teclado',
  'command': 'comando cmd',
  'mouse-pointer-2': 'ratón cursor',
  'app-window': 'ventana app',
  'layout-grid': 'cuadrícula apps launchpad',
  'maximize': 'maximizar pantalla completa',
  'minimize': 'minimizar',
  'lock': 'bloquear candado',
  'lock-open': 'desbloquear',
  'power': 'apagar encender',
  'moon': 'reposo noche oscuro',
  'sun': 'sol brillo claro',
  'cloud': 'nube nublado clima tiempo',
  'cloud-sun': 'nubes y claros clima tiempo',
  'cloud-moon': 'nubes noche clima tiempo',
  'cloud-rain': 'lluvia clima tiempo',
  'cloud-drizzle': 'llovizna clima tiempo',
  'cloud-snow': 'nieve clima tiempo',
  'cloud-lightning': 'tormenta rayo clima tiempo',
  'cloud-fog': 'niebla clima tiempo',
  'sun-dim': 'bajar brillo',
  'settings': 'ajustes configuración',
  'sliders-horizontal': 'controles ajustes',
  'bell': 'notificación campana',
  'bell-off': 'no molestar',
  'trash-2': 'papelera borrar',
  'download': 'descargar',
  'upload': 'subir',
  'share': 'compartir',
  'refresh-cw': 'recargar actualizar',
  'pencil': 'editar lápiz',
  'panel-left': 'panel lateral barra',
  // Apps y web
  'globe': 'web internet navegador',
  'link': 'enlace url',
  'mail': 'correo email',
  'message-circle': 'mensaje chat',
  'phone': 'teléfono llamada',
  'video': 'vídeo videollamada',
  'calendar': 'calendario',
  'clock': 'reloj hora',
  'timer': 'temporizador',
  'alarm-clock': 'alarma',
  'folder': 'carpeta',
  'folder-open': 'carpeta abierta',
  'file': 'archivo documento',
  'file-text': 'texto nota',
  'image': 'imagen foto',
  'terminal': 'terminal consola',
  'code': 'código programar',
  'bot': 'bot ia robot',
  'sparkles': 'ia magia destellos',
  'brain': 'cerebro idea',
  'compass': 'brújula safari',
  'map-pin': 'mapa ubicación',
  'shopping-cart': 'compra carrito',
  'printer': 'impresora imprimir',
  'box': 'caja paquete 3d',
  'gamepad-2': 'mando juego',
  'tv': 'tele televisión',
  'radio-tower': 'emisión directo stream',
  'circle-dot': 'grabar rec',
  // Hogar (HomeKit)
  'house': 'casa hogar homekit',
  'lightbulb': 'luz bombilla encender',
  'lightbulb-off': 'luz apagar',
  'lamp': 'lámpara',
  'lamp-desk': 'flexo lámpara escritorio',
  'lamp-ceiling': 'lámpara techo',
  'plug': 'enchufe',
  'plug-zap': 'enchufe encendido',
  'fan': 'ventilador',
  'thermometer': 'temperatura termostato',
  'snowflake': 'frío aire acondicionado',
  'flame': 'calefacción fuego',
  'blinds': 'persianas',
  'door-open': 'puerta abrir',
  'door-closed': 'puerta cerrar',
  'shield': 'alarma seguridad',
  'cctv': 'cámara vigilancia',
  'droplets': 'humedad agua',
  'wifi': 'wifi red',
  'bluetooth': 'bluetooth',
  'battery': 'batería',
  'battery-charging': 'batería cargando',
  'memory-stick': 'memoria ram',
  'gauge': 'rendimiento indicador',
  'hourglass': 'reloj de arena temporizador',
  'zap': 'energía rayo',
  // Navegación y genéricos
  'arrow-left': 'volver atrás izquierda',
  'arrow-right': 'adelante derecha',
  'arrow-up': 'arriba',
  'arrow-down': 'abajo',
  'corner-up-left': 'volver',
  'chevron-left': 'anterior',
  'chevron-right': 'siguiente',
  'house-plus': 'inicio',
  'plus': 'más añadir',
  'minus': 'menos',
  'x': 'cerrar cancelar',
  'check': 'aceptar hecho',
  'star': 'estrella favorito',
  'heart': 'corazón me gusta',
  'flag': 'bandera',
  'bookmark': 'marcador',
  'coffee': 'café descanso',
  'rocket': 'cohete lanzar',
  'wrench': 'herramienta',
  'hammer': 'martillo',
  'cpu': 'procesador electrónica',
  'circuit-board': 'placa electrónica pcb',
  'hash': 'almohadilla',
  'at-sign': 'arroba',
};

/**
 * @brief  Extrae el contenido interior de un SVG de Lucide.
 *
 * @param[in]  name  {string} Nombre del icono en Lucide.
 * @return {string} Elementos SVG sin la etiqueta <svg> exterior.
 */
function inner(name) {
  const svg = readFileSync(join(iconsDir, `${name}.svg`), 'utf8');
  const body = svg.slice(svg.indexOf('>', svg.indexOf('<svg')) + 1, svg.lastIndexOf('</svg>'));
  return body.replace(/\s*\n\s*/g, '').trim();
}

const entries = Object.entries(SYMBOLS).map(([name, words]) => [name, [inner(name), words]]);
const header = `/*
-------------------------------------------------------------------------------
Name:     <ruta>
Purpose:  Símbolos de KLIK (selección de Lucide ${version}, licencia ISC).
          Archivo generado por scripts/build-symbols.mjs: no editar a mano.
Version:  v0.0.2
Author:   David Alvarez Medina aka 0xDA_bit
Created:  01/12/2026
-------------------------------------------------------------------------------
*/
`;
// ES5 para que funcione también en Safari de iPads antiguos.
const body = `var KLIK_SYMBOLS = ${JSON.stringify(Object.fromEntries(entries))};\n`;

for (const target of ['pad/symbols.js', 'ui/symbols.js']) {
  writeFileSync(join(root, target), header.replace('<ruta>', target) + body);
}
console.log(`${entries.length} símbolos generados`);
