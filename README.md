<p align="center">
  <img src="assets/icon.png" alt="Icono de KLIK" width="128" height="128">
</p>

<h1 align="center">KLIK</h1>

<p align="center">
  Convierte tu iPad viejo en una _Steam Deck_ para tu Mac<br>
  <sub>by <a href="https://oxdabit.com"><img src="assets/oxdabit.png" alt="" width="16" height="16"> <b>0xDA</b> bit</a></sub>
</p>

<p align="center">
  <img alt="Versión 0.3.1" src="https://img.shields.io/badge/versi%C3%B3n-0.3.1-f3e5ab?style=flat-square&labelColor=1c3f6e">
  <img alt="Licencia MIT" src="https://img.shields.io/badge/licencia-MIT-f3e5ab?style=flat-square&labelColor=1c3f6e">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-f3e5ab?style=flat-square&labelColor=1c3f6e&logo=tauri&logoColor=efebe4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-f3e5ab?style=flat-square&labelColor=1c3f6e&logo=rust&logoColor=efebe4">
</p>

`KLIK` es una app para macOS que convierte cualquier iPad (o tablet vieja) en una _steam deck_.
Básicamente el Mac se encarga de levantar una web por la red local, el iPad la abre, la añade a su pantalla de inicio y cada botón ejecuta algo en el Mac:
- Atajo de teclado como Copiar o Pegar
- Control multimedia
- Abrir la app de Música
- Abrir una web
- ...

<p align="center">
  <img src="assets/screenshots/ipad-filamento.png" alt="Botonera de KLIK en el iPad con la plantilla Filamento: multimedia, volumen, copiar y pegar, VS Code, Claude y ChatGPT" width="720">
</p>

## Qué hace

- **Atajos de teclado**: cualquier combinación (`cmd+shift+4`, `ctrl+alt+t`, `f5`…). En el editor basta con pulsarla.
- **Multimedia y volumen**: play/pausa, pista siguiente y anterior, subir, bajar y silenciar.
- **Abrir apps y webs**: por nombre de aplicación o por URL, con el icono real de la app. El de ChatGPT, si no está la app, prueba con Codex y, si tampoco está, abre chatgpt.com.
- **Texto y comandos**: escribe un texto o ejecuta un comando de shell.
- **HomeKit y Atajos**: lanza cualquier atajo de la app Atajos. Para controlar un accesorio de HomeKit, crea un atajo con «Controlar Casa» y asígnalo a un botón.
- **Páginas**: varias páginas de botones. En el iPad se pasa de una a otra deslizando el dedo en horizontal, o con botones que saltan a una página concreta.
- **Editor en el Mac**: cuadrícula configurable (hasta 8×6), colores de marca o uno libre, arrastrar y soltar, y botón para probar cada acción sin el iPad.
- **Asistente de Apps**: la primera vez, KLIK lista las apps instaladas en el Mac, propone las más habituales y monta con ellas la página Apps. Se vuelve a abrir desde **Elegir apps** en el editor.
- **En tu idioma**: el menú de la app sale en español o en inglés, según el idioma del Mac.
- **Iconos al estilo macOS**: cada botón lleva un símbolo (143 iconos de [Lucide](https://lucide.dev) con buscador en castellano), el icono real de la app o una imagen propia (con nombre legible, como `proxmox.png`, si editas el perfil a mano).
- **Plantillas**: cuatro estilos para la botonera (Filamento, Cianotipo, Placa y Cuaderno). Cada una marca a su manera qué apps están abiertas.
- **Widgets**: fecha y hora, clima, lo que suena en Música o Spotify, uso del Mac (CPU, memoria y batería), temporizador y pomodoro.
- **Botones de varios tamaños**: cualquier botón o widget puede ocupar varias casillas; en el editor se agranda arrastrando su esquina.
- **Estado en vivo**: los botones de app se apagan cuando la app está cerrada, y Play / Pausa cambia de icono según suene la música en Música o Spotify.
- **Un dispositivo a la vez**: al conectarse uno nuevo, el anterior se desconecta y puede recuperar la conexión con «Usar este iPad».
- **Funciona en iPads antiguos**: la web del iPad está escrita en ES5 y va en Safari desde iOS 10.3.

## Guía de uso

### Uso

Con KLIK instalado (ver [Instalación](#instalación)):

1. La primera vez que abres KLIK, el editor aparece solo con el asistente de **Apps** (ver [Elegir apps](#elegir-apps)). Después, en la «K» de la barra de menús, elige **Conectar iPad…**.
2. Escanea el QR con la cámara del iPad (en la misma red wifi) y abre el enlace en Safari.
3. En Safari, pulsa Compartir → «Añadir a pantalla de inicio» para usar KLIK a pantalla completa, como una app.
4. La primera vez que uses un atajo, macOS pedirá permiso de **Accesibilidad** para KLIK (Ajustes del Sistema → Privacidad y seguridad → Accesibilidad). Al conectar el iPad, permite también las conexiones entrantes si macOS lo pregunta.
5. Para crear o cambiar botones, elige **Abrir KLIK** en el menú de la barra de menús.

<p align="center">
  <img src="assets/screenshots/editor.png" alt="Editor de KLIK en el Mac: lista de páginas, vista previa de la botonera y botones Botonera y Plantillas en el lateral" width="896">
</p>

### Elegir apps

La página **Apps** del iPad lleva las apps que tú elijas. La primera vez que abres KLIK, el editor se abre solo con un asistente para elegirlas; la Home se queda como viene de serie.

- Aparecen todas las apps del Mac, con su icono y un buscador. Arriba están las sugeridas (Safari, Finder, Música, Terminal, Mail, Calendario, Notas y Ajustes del Sistema), ya marcadas.
- Las apps se colocan en la página Apps en el orden en que las marcas, cada una con un color.
- Caben tantas como casillas tenga la botonera (20 en la de 5 × 4). Al pasarte, el asistente te ofrece ampliar la botonera a 6 × 6 (o a 8 × 6): cambia en todas las páginas, pero los botones de la Home no se mueven. También puedes crear otra página en el editor para el resto.
- Para cambiarlas más tarde, pulsa **Elegir apps** en el lateral del editor. Las apps que ya estaban conservan su color e icono, y los botones de la página que no abren una app se quedan donde están.
- Con **Ahora no** se mantienen las apps de serie (Terminal, Safari, Finder y Música).

### Perfiles

KLIK trae de serie un **perfil público**: una botonera de 5 × 4 con una página Home (multimedia, copiar y pegar, volumen, la hora en grande, un pomodoro, VS Code, Claude y ChatGPT) y una página Apps (Terminal, Safari, Finder y Música). En el iPad se pasa de una a otra deslizando el dedo.

Puedes guardar tu propia botonera en un **perfil personal**, en cualquier carpeta (por ejemplo, dentro de un repositorio privado):

1. En el menú de la «K» de la barra de menús, elige **Perfil → Elegir carpeta del perfil…**.
2. Si la carpeta está vacía, KLIK guarda en ella tu configuración actual (`config.json` e `images/`).
3. Desde entonces, lo que cambies en el editor se guarda en esa carpeta, lista para versionarla con git.
4. **Perfil → Usar perfil público** vuelve a la botonera de serie sin borrar nada.

Las imágenes que subes desde el editor se guardan en `images/` con un nombre que genera KLIK. Si editas el perfil a mano, puedes darles un nombre legible, como `proxmox.png` (letras, números, `-` y `_`, terminado en `.png`), y usarlo en `config.json`. KLIK nunca borra las imágenes con nombre legible, y el iPad comprueba si han cambiado cada vez que las carga.

La ruta del perfil se recuerda en `~/Library/Application Support/com.oxdabit.klik/settings.json`. El token de emparejamiento y la caché de iconos se quedan siempre en esa carpeta local, nunca en el perfil.

El botón de **ChatGPT** abre la app de ChatGPT; si no está instalada, prueba con Codex y, si tampoco está, abre [chatgpt.com](https://chatgpt.com) en el navegador. Mientras no haya ninguna de las dos apps, el botón muestra un globo y está siempre activo, como los de webs.

### Plantillas

En el editor, el botón **Plantillas** del lateral (debajo de **Botonera**) cambia el aspecto de la botonera del iPad. El cambio se ve al momento en la vista previa del editor y en el iPad.

| Plantilla | Botón activo | App cerrada |
|---|---|---|
| **Filamento** (de serie) | Pieza impresa en PLA del color del botón, con las líneas de capa a la vista. Las apps van en PLA natural para que su icono se vea con sus colores. | La misma pieza impresa en PLA gris, con el icono de la app en sus colores. |
| **Cianotipo** | Tecla en papel sobre el azul de la marca, con el icono en el tono oscuro de su color. | La tecla se queda en el azul del fondo. |
| **Placa** | Una PCB con borde dorado y un LED encendido del color del botón. | LED apagado y borde atenuado. |
| **Cuaderno** | Tecla trazada a tinta azul sobre papel cuadriculado. | Boceto discontinuo a lápiz. |

<table>
  <tr>
    <td align="center"><img src="assets/screenshots/plantilla-filamento.png" alt="Página de widgets con la plantilla Filamento: piezas de PLA de colores con las líneas de capa" width="420"><br><b>Filamento</b></td>
    <td align="center"><img src="assets/screenshots/plantilla-cianotipo.png" alt="Página de widgets con la plantilla Cianotipo: teclas de papel sobre azul cianotipo" width="420"><br><b>Cianotipo</b></td>
  </tr>
  <tr>
    <td align="center"><img src="assets/screenshots/plantilla-placa.png" alt="Página de widgets con la plantilla Placa: PCB verde con borde dorado y LED de color" width="420"><br><b>Placa</b></td>
    <td align="center"><img src="assets/screenshots/plantilla-cuaderno.png" alt="Página de widgets con la plantilla Cuaderno: teclas a tinta azul sobre papel cuadriculado" width="420"><br><b>Cuaderno</b></td>
  </tr>
</table>

- Los botones que no abren una app ni una web (multimedia, sistema, atajos…) están siempre activos.
- Un botón de web se enciende cuando tienes una pestaña de ese sitio abierta en Safari, Chrome, Brave, Edge o Arc (un subdominio cuenta como otro sitio). KLIK solo pregunta a los navegadores que ya están abiertos; la primera vez macOS pide permiso de **Automatización** para cada uno y, sin él, el botón se ve apagado. Firefox no permite leer sus pestañas.
- KLIK sabe qué apps están abiertas revisando el Mac cada segundo y medio, y justo después de cada pulsación.
- Para saber si suena la música, KLIK pregunta a Música y Spotify, solo si ya están abiertas. La primera vez, macOS pide permiso de **Automatización**; sin él, Play / Pausa se queda siempre en play.
- Las configuraciones de versiones anteriores (modo Noche, Día o Auto) se abren con Filamento.

### Widgets

Un widget muestra información en lugar de un icono. Para que no se confunda con un botón, no tiene relieve de tecla: es una pantalla hundida en la botonera, con los datos en el color que le des. Cada plantilla tiene la suya (una pantalla OLED con marco dorado en Placa, un recuadro sombreado a lápiz en Cuaderno…). La hora es la excepción: va sin pantalla, solo con los números y la fecha. En el editor, elige **Widget** en **Acción** y luego cuál:

| Widget | Qué muestra | Al tocarlo |
|---|---|---|
| **Fecha y hora** | La hora y la fecha del iPad. Más ancho, la fecha sale completa. | Nada. |
| **Clima** | Temperatura, cielo, máxima y mínima de donde está el Mac. | Nada. |
| **Ahora suena** | Carátula y progreso de lo que suena en Música o Spotify; con 2 × 2 o más, también título, artista y tiempos. | Pausa o reanuda. |
| **Sistema del Mac** | Uso de CPU, memoria y batería, cada uno con su barra. | Nada. |
| **Temporizador** | Cuenta atrás de los minutos que elijas (de 1 a 600). | Empieza o pausa; al acabar, el botón late hasta que lo tocas y vuelve al principio. |
| **Pomodoro** | Una secuencia de vueltas, cada una con su enfoque y su descanso; tras la última, vuelve a empezar. Muestra la fase («Enfoque 2/4», «Descanso», «Descanso largo» si es el más largo) con el texto en blanco. Mientras corre, el fondo late despacio en su color durante el enfoque y en azul cianotipo durante el descanso, con el acabado de cada plantilla. | Empieza o pausa; al acabar cada fase suena un aviso en el iPad, el widget late y el borde de la pantalla parpadea (rojo tras el enfoque, verde azulado tras el descanso) hasta que lo tocas para empezar la siguiente. |

- El clima sale de [Open-Meteo](https://open-meteo.com), un servicio gratuito sin cuenta. KLIK le envía solo la posición redondeada a unos 1 km y la consulta cada 15 minutos.
- La primera vez que uses el widget de clima, macOS pide permiso de **Localización** para KLIK. Sin él, el widget lo indica en lugar de la temperatura.
- «Ahora suena» usa el mismo permiso de **Automatización** que Play / Pausa.
- KLIK solo lee lo que necesitan los widgets que tienes en la botonera: sin widget de clima no pide la ubicación.
- La secuencia del pomodoro se edita en **Secuencia**: una fila por vuelta con sus minutos de enfoque (de 1 a 120) y de descanso (de 1 a 60), de 1 a 8 vueltas. De serie trae tres vueltas de 25 + 5 y una de 25 + 15.
- El aviso del pomodoro suena en el iPad si no está en silencio y KLIK está en pantalla. Safari solo deja sonar después de un toque, así que el sonido queda listo al tocar el pomodoro para empezar.

### Botones grandes

Cualquier botón o widget puede ocupar varias casillas, por ejemplo un reloj de 2 × 1 o «Ahora suena» de 2 × 2:

1. En el editor, haz clic en el botón para elegirlo.
2. Arrastra uno de los arcos blancos de sus esquinas (al pasar por encima, el cursor cambia a ↘︎). Con el de abajo a la derecha, el botón crece hacia abajo y a la derecha; con el de arriba a la izquierda, crece hacia arriba y a la izquierda. Lo hace casilla a casilla mientras haya hueco libre; no se monta sobre otros botones ni se sale de la cuadrícula.
3. Para encogerlo, arrastra el arco hacia dentro. Escape deshace el cambio mientras arrastras.

Al mover un botón grande, solo se suelta donde cabe entero. Si reduces la cuadrícula, los botones grandes se recortan para no salirse.

### En el iPad

| Gesto | Qué hace |
|---|---|
| Tocar un botón | Ejecuta su acción en el Mac al levantar el dedo. El botón da un destello si ha ido bien y muestra el error si algo falla. |
| Tocar un widget | «Ahora suena» pausa o reanuda; el temporizador y el pomodoro empiezan o se pausan. El resto solo muestran información. |
| Deslizar hacia la izquierda | Pasa a la página siguiente (de Home a Apps, y a las que añadas). |
| Deslizar hacia la derecha | Vuelve a la página anterior. |

- Las páginas siguen el orden del editor del Mac, así que el gesto funciona con cualquier número de páginas.
- En la primera y en la última página la botonera hace un pequeño rebote para indicar que no hay más en esa dirección.
- Si el dedo se desplaza mientras tocas un botón, la pulsación se cancela: así un deslizamiento que empieza encima de un botón no lo dispara.
- Si el iPad tiene activado «Reducir movimiento», el cambio de página es instantáneo, sin animación.
- Si se pierde la conexión con el Mac (por ejemplo, porque KLIK se ha cerrado), la barra muestra «Sin conexión» y los botones de app y de web se apagan, porque el iPad ya no sabe qué está abierto. Al reconectar vuelven a su estado real.

## Cómo funciona

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/architecture-dark.svg">
    <img alt="Arquitectura de KLIK: el iPad muestra la botonera que sirve el backend en Rust del Mac; cada pulsación viaja por WebSocket al backend, que busca la acción en la configuración y la ejecuta en macOS." src="assets/architecture.svg" width="896">
  </picture>
</p>

- El backend en Rust abre un servidor en el puerto `47800` (o el siguiente libre) y sirve la web del iPad, incrustada en el binario.
- El iPad se empareja escaneando el QR del editor, que lleva un token aleatorio de 128 bits. Sin token no hay conexión. Con el iPad conectado, el QR se oculta y queda un botón para regenerar la conexión, que crea un token nuevo y desconecta el iPad.
- El iPad solo envía qué botón se ha pulsado; la acción se busca siempre en la configuración del Mac, nunca se acepta desde la red.
- La configuración se guarda en `~/Library/Application Support/com.oxdabit.klik/config.json`.
- Los datos de los widgets (lo que suena, el uso del Mac y el clima) viajan al iPad por el mismo WebSocket que el estado de las apps. La hora, el temporizador y el pomodoro se calculan en el propio iPad.

## Requisitos

- macOS 11 o posterior.
- [Rust](https://rustup.rs) 1.77 o posterior y Node.js 18 o posterior (solo para compilar).
- Mac e iPad en la misma red.

## Instalación

1. Descarga el `.dmg` de la última versión en [Releases](https://github.com/OxDAbit/klik/releases).
2. Ábrelo y arrastra **KLIK** a Aplicaciones.
3. La app no está notarizada por Apple, así que la primera vez macOS avisará de que no puede comprobar el desarrollador. Haz clic derecho sobre KLIK → **Abrir** → **Abrir**. Si no aparece la opción, ve a Ajustes del Sistema → Privacidad y seguridad y pulsa **Abrir igualmente**.
4. KLIK arranca sin ventana: aparece como una «K» en la barra de menús y se abrirá sola al iniciar sesión.

**Al actualizar a una versión nueva**, macOS no traspasa el permiso de Accesibilidad: el interruptor de KLIK sigue encendido, pero los atajos y las teclas multimedia (Play / Pausa, volumen…) dejan de funcionar. Para arreglarlo:

1. En Ajustes del Sistema → Privacidad y seguridad → Accesibilidad, selecciona KLIK y quítala con el botón **−**.
2. Cierra KLIK desde la «K» de la barra de menús y vuelve a abrirla.
3. Pulsa un atajo en el iPad y da de nuevo el permiso cuando macOS lo pida.

## Compilar desde el código

```bash
npm install
npm run dev
```

Para generar la app (`.app` y `.dmg` en `src-tauri/target/release/bundle/`):

```bash
npm run build
```

Sin más, la app se firma sin identidad (_ad hoc_): cada compilación cuenta para macOS como una app nueva y hay que volver a dar el permiso de Accesibilidad (ver [Instalación](#instalación)). Para que el permiso se conserve entre versiones, fírmala con una identidad de firma de código de tu llavero, siempre la misma:

```bash
APPLE_SIGNING_IDENTITY="Nombre de tu certificado" npm run build
```

Sirve un certificado «Apple Development» de una cuenta de desarrollador (gratuita o de pago) o, si no tienes ninguno, uno propio: créalo en **Acceso a Llaveros → Asistente para certificados → Crear un certificado…** con tipo de identidad «Raíz autofirmada» y tipo de certificado «Firma de código». `security find-identity -p codesigning` lista las que tienes. Tras la primera compilación con la identidad hay que dar el permiso una última vez.

## Licencia

El código se publica bajo la licencia [MIT](LICENSE). Los símbolos son de Lucide, bajo licencia ISC (ver [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)).
El logo de 0xDA bit y el icono de KLIK quedan fuera de ella: todos los derechos reservados.

---

<p align="center">
  <a href="https://oxdabit.com"><img src="assets/oxdabit.png" alt="Isotipo de 0xDA bit" width="56" height="56"></a>
</p>

<p align="center">
  <b>0xDA</b> bit · <i>Del boceto al plato</i><br>
  <sub><a href="https://oxdabit.com">oxdabit.com</a> · <a href="https://www.youtube.com/@0xDAbitLabs">YouTube</a> · <a href="https://github.com/OxDAbit">GitHub</a> · <a href="https://x.com/0xDA_bit">X</a> · <a href="https://www.instagram.com/oxdabitlabs/">Instagram</a></sub>
</p>
