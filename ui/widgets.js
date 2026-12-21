/*
-------------------------------------------------------------------------------
Name:     pad/widgets.js
Purpose:  Dibujo de los widgets de KLIK (fecha y hora, clima, ahora suena,
          sistema, temporizador y pomodoro), compartido por el iPad y el editor del
          Mac. Escrito en ES5 para Safari de iOS 10.
          ui/widgets.js es una copia exacta: cópialo allí si lo cambias
          (una prueba de Rust comprueba que coinciden).
Version:  v0.1.0
Author:   David Alvarez Medina aka 0xDA_bit
Created:  18/12/2026
-------------------------------------------------------------------------------
*/

var KlikWidgets = (function () {
  'use strict';

  var DAYS = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];
  var MONTHS = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio',
    'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre'];

  /** Nombre y símbolo de cada widget, para el editor. */
  var KINDS = {
    clock: ['Fecha y hora', 'clock'],
    weather: ['Clima', 'cloud-sun'],
    now_playing: ['Ahora suena', 'music'],
    system: ['Sistema del Mac', 'gauge'],
    timer: ['Temporizador', 'timer'],
    pomodoro: ['Pomodoro', 'hourglass']
  };

  /**
   * @brief  Vueltas de un pomodoro, con las de serie si es antiguo.
   *
   * Un pomodoro sin «rounds» (el de las primeras versiones) hace cuatro
   * vueltas de «minutes» minutos de enfoque: tres con 5 de descanso y la
   * última con 15.
   *
   * @param[in]  action  {Object} Acción del widget.
   * @return {Array} Vueltas: [{focus, rest}] en minutos.
   */
  function rounds(action) {
    if (action.rounds && action.rounds.length) { return action.rounds; }
    var focus = action.minutes || 25;
    return [{ focus: focus, rest: 5 }, { focus: focus, rest: 5 }, { focus: focus, rest: 5 }, { focus: focus, rest: 15 }];
  }

  /**
   * @brief  Escapa un texto para meterlo en HTML.
   *
   * @param[in]  text  {string} Texto.
   * @return {string} Texto escapado.
   */
  function esc(text) {
    return String(text).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  /**
   * @brief  SVG de un símbolo de Lucide.
   *
   * @param[in]  name  {string} Nombre del símbolo.
   * @return {string} HTML del SVG.
   */
  function svg(name) {
    var entry = KLIK_SYMBOLS[name] || KLIK_SYMBOLS.star;
    return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" ' +
      'stroke-linecap="round" stroke-linejoin="round">' + entry[0] + '</svg>';
  }

  /**
   * @brief  Número con dos cifras.
   *
   * @param[in]  n  {number} Número.
   * @return {string} Número con un cero delante si hace falta.
   */
  function two(n) { return (n < 10 ? '0' : '') + n; }

  /**
   * @brief  Minutos y segundos de una duración.
   *
   * @param[in]  seconds  {number} Segundos.
   * @return {string} Duración como «m:ss».
   */
  function clockText(seconds) {
    seconds = Math.max(0, Math.round(seconds));
    return Math.floor(seconds / 60) + ':' + two(seconds % 60);
  }

  /**
   * @brief  Barra de progreso.
   *
   * @param[in]  ratio  {number} Avance de 0 a 1.
   * @return {string} HTML de la barra.
   */
  function bar(ratio) {
    var pct = Math.round(Math.max(0, Math.min(1, ratio || 0)) * 100);
    return '<div class="wbar"><i style="width:' + pct + '%"></i></div>';
  }

  /**
   * @brief  Widget de fecha y hora.
   *
   * @param[in]  big  {boolean} true si ocupa más de una casilla.
   * @return {string} HTML del widget.
   */
  function clock(big) {
    var d = new Date();
    var date = big
      ? DAYS[d.getDay()] + ', ' + d.getDate() + ' de ' + MONTHS[d.getMonth()]
      : DAYS[d.getDay()].slice(0, 3) + ' ' + d.getDate() + ' ' + MONTHS[d.getMonth()].slice(0, 3);
    return '<div class="wmain">' + two(d.getHours()) + ':' + two(d.getMinutes()) + '</div>' +
      '<div class="wsub">' + esc(date) + '</div>';
  }

  /**
   * @brief  Símbolo del cielo según el código WMO de Open-Meteo.
   *
   * @param[in]  code  {number} Código WMO.
   * @param[in]  day   {boolean} true de día.
   * @return {string} Nombre del símbolo.
   */
  function skySymbol(code, day) {
    if (code === 0) { return day ? 'sun' : 'moon'; }
    if (code <= 2) { return day ? 'cloud-sun' : 'cloud-moon'; }
    if (code === 3) { return 'cloud'; }
    if (code === 45 || code === 48) { return 'cloud-fog'; }
    if (code >= 51 && code <= 57) { return 'cloud-drizzle'; }
    if ((code >= 71 && code <= 77) || code === 85 || code === 86) { return 'cloud-snow'; }
    if (code >= 95) { return 'cloud-lightning'; }
    return 'cloud-rain';
  }

  /**
   * @brief  Nombre del estado del cielo según el código WMO.
   *
   * @param[in]  code  {number} Código WMO.
   * @return {string} Descripción en castellano.
   */
  function skyName(code) {
    if (code === 0) { return 'Despejado'; }
    if (code <= 2) { return 'Poco nuboso'; }
    if (code === 3) { return 'Nublado'; }
    if (code === 45 || code === 48) { return 'Niebla'; }
    if (code >= 51 && code <= 57) { return 'Llovizna'; }
    if ((code >= 71 && code <= 77) || code === 85 || code === 86) { return 'Nieve'; }
    if (code >= 95) { return 'Tormenta'; }
    return 'Lluvia';
  }

  /**
   * @brief  Widget del clima.
   *
   * @param[in]  w    {Object|undefined} Clima que manda el Mac.
   * @param[in]  big  {boolean} true si ocupa más de una casilla.
   * @return {string} HTML del widget.
   */
  function weather(w, big) {
    if (!w) { return '<div class="wicon">' + svg('cloud-sun') + '</div><div class="wsub">Cargando…</div>'; }
    if (w.error) { return '<div class="wicon">' + svg('cloud') + '</div><div class="wsub">' + esc(w.error) + '</div>'; }
    return '<div class="wrow"><span class="wicon">' + svg(skySymbol(w.code, w.day)) + '</span>' +
      '<span class="wmain">' + w.temp + '°</span></div>' +
      (big ? '<div class="wsub">' + skyName(w.code) + '</div>' : '') +
      '<div class="wsub">↑' + w.max + '° ↓' + w.min + '°</div>';
  }

  /**
   * @brief  Widget «Ahora suena».
   *
   * @param[in]  n        {Object|undefined} Canción que manda el Mac.
   * @param[in]  big      {boolean} true si ocupa más de una casilla.
   * @param[in]  elapsed  {number} Segundos desde que llegó el dato.
   * @param[in]  artUrl   {Function} Convierte la huella de la carátula en URL.
   * @return {string} HTML del widget.
   */
  function nowPlaying(n, big, elapsed, artUrl) {
    if (!n) { return '<div class="wicon">' + svg('music') + '</div><div class="wsub">Nada sonando</div>'; }
    var position = Math.min(n.duration || 0, n.position + (n.playing ? elapsed : 0));
    var src = !n.art ? '' : n.art.indexOf('https://') === 0 ? n.art : artUrl ? artUrl(n.art) : '';
    var art = src
      ? '<img class="wart" alt="" src="' + esc(src) + '">'
      : '<div class="wart wart-empty">' + svg('music') + '</div>';
    var state = '<span class="wstate">' + svg(n.playing ? 'pause' : 'play') + '</span>';
    var progress = bar(n.duration ? position / n.duration : 0);
    if (!big) { return '<div class="wnp-small">' + art + state + '</div>' + progress; }
    return '<div class="wnp">' + art + '<div class="wnp-text">' +
      '<div class="wtitle">' + esc(n.title) + '</div><div class="wsub">' + esc(n.artist) + '</div>' +
      '</div>' + state + '</div>' + progress +
      '<div class="wtimes"><span>' + clockText(position) + '</span><span>' + clockText(n.duration) + '</span></div>';
  }

  /**
   * @brief  Widget del uso del Mac.
   *
   * @param[in]  s    {Object|undefined} Uso que manda el Mac.
   * @param[in]  big  {boolean} true si ocupa más de una casilla.
   * @return {string} HTML del widget.
   */
  function system(s, big) {
    if (!s) { return '<div class="wicon">' + svg('gauge') + '</div><div class="wsub">Cargando…</div>'; }
    var line = function (name, label, value) {
      return '<div class="wstat"><span class="wsym">' + svg(name) + '</span>' +
        (big ? '<span class="wlabel">' + label + '</span>' : '') +
        '<span class="wval">' + value + '%</span></div>' + bar(value / 100);
    };
    var html = line('cpu', 'CPU', s.cpu) + line('memory-stick', 'Memoria', s.memory);
    if (s.battery !== undefined && s.battery !== null) {
      html += line(s.charging ? 'battery-charging' : 'battery', 'Batería', s.battery);
    }
    return '<div class="wsys">' + html + '</div>';
  }

  /**
   * @brief  Widget del temporizador.
   *
   * @param[in]  t    {Object} Temporizador: left y total en ms, running.
   * @param[in]  big  {boolean} true si ocupa más de una casilla.
   * @return {string} HTML del widget.
   */
  function timer(t, big) {
    var done = t.left <= 0;
    var hint = done ? 'Toca para reiniciar' : t.running ? 'Toca para pausar'
      : t.left < t.total ? 'En pausa' : 'Toca para empezar';
    return '<div class="wmain">' + clockText(t.left / 1000) + '</div>' +
      (big ? '<div class="wsub">' + hint + '</div>' : '') + bar(1 - t.left / t.total);
  }

  /**
   * @brief  Widget del pomodoro.
   *
   * Muestra lo que queda de la fase, su nombre (el enfoque lleva la vuelta)
   * y una barra de avance. Al acabar una fase invita a empezar la siguiente.
   *
   * @param[in]  p    {Object} Pomodoro: left y total en ms, running, done,
   *                  phase (focus o rest), round y rounds (vuelta y total) y
   *                  long (true si es el descanso más largo de la secuencia).
   * @param[in]  big  {boolean} true si ocupa más de una casilla.
   * @return {string} HTML del widget.
   */
  function pomodoro(p, big) {
    var name = p.phase === 'focus'
      ? 'Enfoque' + (p.rounds > 1 ? ' ' + p.round + '/' + p.rounds : '')
      : p.long ? 'Descanso largo' : 'Descanso';
    var sub;
    if (p.done) {
      sub = p.phase === 'focus' ? 'Toca para descansar' : 'Toca para enfocar';
    } else if (!p.running && p.left < p.total) {
      sub = 'En pausa' + (big ? ' · ' + name : '');
    } else {
      sub = name;
    }
    return '<div class="wmain">' + clockText(p.left / 1000) + '</div>' +
      '<div class="wsub">' + sub + '</div>' + bar(1 - p.left / p.total);
  }

  /**
   * @brief  HTML de un widget.
   *
   * @param[in]  kind  {string} clock, weather, now_playing, system, timer o pomodoro.
   * @param[in]  ctx   {Object} data (datos del Mac), big, elapsed, artUrl,
   *                   timer ({left, total, running}) para el temporizador y
   *                   pomodoro ({left, total, running, done, phase, round}).
   * @return {string} HTML del contenido del widget.
   */
  function html(kind, ctx) {
    var data = ctx.data || {};
    switch (kind) {
      case 'clock': return clock(ctx.big);
      case 'weather': return weather(data.weather, ctx.big);
      case 'now_playing': return nowPlaying(data.now_playing, ctx.big, ctx.elapsed || 0, ctx.artUrl);
      case 'system': return system(data.system, ctx.big);
      case 'timer': return timer(ctx.timer, ctx.big);
      case 'pomodoro': return pomodoro(ctx.pomodoro, ctx.big);
    }
    return '';
  }

  return { html: html, KINDS: KINDS, rounds: rounds };
})();
