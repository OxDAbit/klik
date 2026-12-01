# -------------------------------------------------------------------------------
# Name:     scripts/build-architecture-diagram.py
# Purpose:  Genera el diagrama de arquitectura del README en SVG, en versión
#           clara y oscura, con la paleta de 0xDA bit y la gramática de
#           arquitectura de diagram-design (zonas, conectores ortogonales,
#           etiquetas con máscara y leyenda al pie).
#           Uso: python3 scripts/build-architecture-diagram.py
# Version:  v0.0.5
# Author:   David Alvarez Medina aka 0xDA_bit
# Created:  02/12/2026
# -------------------------------------------------------------------------------

from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Fuentes del sistema: GitHub no carga fuentes web dentro de un SVG en <img>.
SANS = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"

SKINS = {
    "light": {
        "paper": "#FFFFFF", "paper2": "#F4F3EF", "ink": "#2C2C2A", "muted": "#5F5E5A",
        "soft": "#6B6A65", "rule": "rgba(44,44,42,0.12)", "zone": "rgba(44,44,42,0.025)",
        "accent": "#0F7A59", "accent_tint": "rgba(29,158,117,0.10)", "link": "#A15F08",
    },
    "dark": {
        "paper": "#0D1117", "paper2": "#161B22", "ink": "#E8E6E0", "muted": "#A3A19A",
        "soft": "#9A988F", "rule": "rgba(232,230,224,0.14)", "zone": "rgba(232,230,224,0.03)",
        "accent": "#5DCAA5", "accent_tint": "rgba(93,202,165,0.12)", "link": "#EF9F27",
    },
}

# El lienzo se dibuja desde y=0 y la vista empieza en TOP para no dejar un
# margen superior vacío.
WIDTH, HEIGHT, TOP = 896, 468, 28


## @brief  Dibuja una zona (límite de dispositivo) con su etiqueta.
#
#  @param[in]  c      dict con los colores del tema.
#  @param[in]  x      int, posición x de la zona.
#  @param[in]  y      int, posición y de la zona.
#  @param[in]  w      int, ancho.
#  @param[in]  h      int, alto.
#  @param[in]  label  str, texto de la etiqueta en mayúsculas.
#  @return str con el SVG de la zona.
def zone(c, x, y, w, h, label):
    label_w = len(label) * 6 + 16
    return (
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{c["zone"]}" '
        f'stroke="{c["rule"]}" stroke-width="0.8"/>\n'
        f'<rect x="{x + 16}" y="{y + 4}" width="{label_w}" height="14" rx="2" fill="{c["paper"]}"/>\n'
        f'<text x="{x + 16 + label_w / 2}" y="{y + 14}" fill="{c["soft"]}" font-size="8" '
        f'font-family="{MONO}" text-anchor="middle" letter-spacing="0.14em">{label}</text>\n'
    )


## @brief  Dibuja un nodo: máscara, caja, etiqueta de tipo, nombre y subetiqueta.
#
#  @param[in]  c       dict con los colores del tema.
#  @param[in]  x       int, posición x.
#  @param[in]  y       int, posición y.
#  @param[in]  w       int, ancho.
#  @param[in]  h       int, alto.
#  @param[in]  tag     str, tipo en mayúsculas (CORE, UI…).
#  @param[in]  name    str, nombre del componente.
#  @param[in]  sub     str, detalle técnico.
#  @param[in]  style   str, "focal", "store", "external" o "default".
#  @return str con el SVG del nodo.
def node(c, x, y, w, h, tag, name, sub, style="default"):
    fill, stroke, dash, width = c["paper"], c["ink"], "", 1
    if style == "focal":
        fill, stroke, width = c["accent_tint"], c["accent"], 1.4
    elif style == "store":
        fill = c["paper2"]
    elif style == "external":
        fill, stroke, dash = c["paper2"], c["muted"], ' stroke-dasharray="4,3"'
    tag_w = len(tag) * 5 + 10
    cx = x + w / 2
    return (
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{c["paper"]}"/>\n'
        f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="6" fill="{fill}" stroke="{stroke}" '
        f'stroke-width="{width}"{dash}/>\n'
        f'<rect x="{x + 8}" y="{y + 6}" width="{tag_w}" height="12" rx="2" fill="none" '
        f'stroke="{stroke}" stroke-opacity="0.45" stroke-width="0.8"/>\n'
        f'<text x="{x + 8 + tag_w / 2}" y="{y + 15}" fill="{stroke}" font-size="7" '
        f'font-family="{MONO}" text-anchor="middle" letter-spacing="0.08em">{tag}</text>\n'
        f'<text x="{cx}" y="{y + 36}" fill="{c["ink"]}" font-size="13" font-weight="600" '
        f'font-family="{SANS}" text-anchor="middle">{name}</text>\n'
        f'<text x="{cx}" y="{y + 50}" fill="{c["muted"]}" font-size="9.5" '
        f'font-family="{MONO}" text-anchor="middle">{sub}</text>\n'
    )


## @brief  Dibuja la etiqueta de un conector sobre una máscara opaca.
#
#  @param[in]  c      dict con los colores del tema.
#  @param[in]  cx     float, centro x de la etiqueta.
#  @param[in]  top    float, borde superior de la máscara.
#  @param[in]  text   str, texto en mayúsculas (14 caracteres como máximo).
#  @param[in]  color  str, color del texto.
#  @param[in]  anchor str, "middle" o "start".
#  @return str con el SVG de la etiqueta.
def label(c, cx, top, text, color, anchor="middle"):
    w = round(len(text) * 5.4 + 10)
    x = cx - w / 2 if anchor == "middle" else cx
    tx = cx if anchor == "middle" else cx + 5
    return (
        f'<rect x="{x}" y="{top}" width="{w}" height="13" rx="2" fill="{c["paper"]}"/>\n'
        f'<text x="{tx}" y="{top + 9.5}" fill="{color}" font-size="8" font-family="{MONO}" '
        f'text-anchor="{anchor}" letter-spacing="0.06em">{text}</text>\n'
    )


## @brief  Compone el SVG completo para un tema.
#
#  @param[in]  theme  str, "light" o "dark".
#  @return str con el documento SVG.
def build(theme):
    c = SKINS[theme]
    slug = "klik-architecture" + ("-dark" if theme == "dark" else "")
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 {TOP} {WIDTH} {HEIGHT - TOP}" width="{WIDTH}" '
        f'height="{HEIGHT - TOP}" role="img" aria-labelledby="{slug}-title {slug}-desc">\n',
        f'<title id="{slug}-title">Arquitectura de KLIK</title>\n',
        f'<desc id="{slug}-desc">El iPad muestra la botonera que sirve el backend en Rust del Mac; '
        f'cada pulsación viaja por WebSocket al backend, que busca la acción en la configuración '
        f'y la ejecuta en macOS.</desc>\n',
        '<defs>\n',
    ]
    for mid, col in (("arrow", c["muted"]), ("arrow-accent", c["accent"]), ("arrow-link", c["link"])):
        out.append(
            f'<marker id="{slug}-{mid}" markerWidth="8" markerHeight="6" refX="7" refY="3" orient="auto">'
            f'<polygon points="0 0, 8 3, 0 6" fill="{col}"/></marker>\n'
        )
    out.append("</defs>\n")
    out.append(f'<rect x="0" y="{TOP}" width="{WIDTH}" height="{HEIGHT - TOP}" fill="{c["paper"]}"/>\n')

    # Zonas: primero, para que queden detrás.
    out.append(zone(c, 24, 56, 560, 336, "MAC"))
    out.append(zone(c, 664, 56, 208, 112, "IPAD"))

    m = f"{slug}-"
    # Conectores: antes que los nodos.
    # 1. Editor → Backend
    out.append(f'<line x1="224" y1="108" x2="316" y2="108" stroke="{c["muted"]}" stroke-width="1.2" '
               f'marker-end="url(#{m}arrow)"/>\n')
    out.append(label(c, 270, 88, "COMANDOS", c["soft"]))
    # 2. Backend → Configuración (lee y guarda)
    # Sale por el lado izquierdo del backend y baja entre las dos columnas,
    # para no pasar por detrás de «Acciones».
    out.append(f'<path d="M 320,128 H 280 Q 272,128 272,136 V 220 Q 272,228 264,228 H 228" fill="none" '
               f'stroke="{c["muted"]}" stroke-width="1.2" marker-end="url(#{m}arrow)"/>\n')
    out.append(label(c, 280, 168, "LEE · GUARDA", c["soft"], anchor="start"))
    # 3. Backend → Acciones (ruta de la pulsación, acento)
    out.append(f'<line x1="420" y1="144" x2="420" y2="196" stroke="{c["accent"]}" stroke-width="1.6" '
               f'marker-end="url(#{m}arrow-accent)"/>\n')
    out.append(label(c, 430, 164, "EJECUTA", c["accent"], anchor="start"))
    # 4. Acciones → macOS
    out.append(f'<line x1="420" y1="256" x2="420" y2="308" stroke="{c["muted"]}" stroke-width="1.2" '
               f'marker-end="url(#{m}arrow)"/>\n')
    out.append(label(c, 430, 276, "TECLAS · APPS", c["soft"], anchor="start"))
    # 5. Backend → Botonera (web y configuración por la red local)
    out.append(f'<line x1="520" y1="104" x2="684" y2="104" stroke="{c["link"]}" stroke-width="1.2" '
               f'marker-end="url(#{m}arrow-link)"/>\n')
    out.append(label(c, 604, 84, "WEB · CONFIG", c["link"]))
    # 6. Botonera → Backend (pulsación por WebSocket, acento)
    out.append(f'<line x1="688" y1="128" x2="524" y2="128" stroke="{c["accent"]}" stroke-width="1.6" '
               f'marker-end="url(#{m}arrow-accent)"/>\n')
    out.append(label(c, 604, 136, "PULSACIÓN · WS", c["accent"]))

    # Nodos
    out.append(node(c, 48, 88, 176, 56, "UI", "Editor", "Tauri · webview"))
    out.append(node(c, 320, 88, 200, 56, "CORE", "Backend Rust", "axum · :47800", "focal"))
    out.append(node(c, 48, 200, 176, 56, "DATA", "Configuración", "config.json", "store"))
    out.append(node(c, 320, 200, 200, 56, "IO", "Acciones", "enigo · open · Atajos"))
    # macOS como base ancha bajo las dos columnas: es la capa sobre la que actúa todo.
    out.append(node(c, 48, 312, 472, 56, "SYS", "macOS", "teclado · multimedia · apps · Atajos y HomeKit", "external"))
    out.append(node(c, 688, 88, 160, 56, "PWA", "Botonera", "Safari · iOS 10.3+"))

    # Leyenda al pie
    ly = 428
    out.append(f'<line x1="24" y1="{ly - 16}" x2="{WIDTH - 24}" y2="{ly - 16}" stroke="{c["rule"]}" '
               f'stroke-width="0.8"/>\n')
    out.append(f'<text x="24" y="{ly + 4}" fill="{c["soft"]}" font-size="8" font-family="{MONO}" '
               f'letter-spacing="0.14em">LEYENDA</text>\n')
    items = [
        (c["accent"], "", "Ruta de una pulsación"),
        (c["link"], "", "Red local (HTTP y WebSocket)"),
        (c["muted"], "", "Dentro del Mac"),
        (c["muted"], ' stroke-dasharray="4,3"', "Sistema operativo"),
    ]
    x = 120
    for col, dash, text in items:
        if dash:
            out.append(f'<rect x="{x}" y="{ly - 4}" width="24" height="12" rx="3" fill="{c["paper2"]}" '
                       f'stroke="{col}"{dash}/>\n')
        else:
            out.append(f'<line x1="{x}" y1="{ly + 1}" x2="{x + 24}" y2="{ly + 1}" stroke="{col}" '
                       f'stroke-width="1.6"/>\n')
        out.append(f'<text x="{x + 32}" y="{ly + 4}" fill="{c["muted"]}" font-size="10" '
                   f'font-family="{SANS}">{text}</text>\n')
        x += 32 + round(len(text) * 5.6) + 28
    out.append("</svg>\n")
    return "".join(out)


## @brief  Escribe las dos versiones del diagrama en assets/.
def main():
    for theme, name in (("light", "architecture.svg"), ("dark", "architecture-dark.svg")):
        path = ROOT / "assets" / name
        path.write_text(build(theme), encoding="utf-8")
        print(f"{path.relative_to(ROOT)} generado")


if __name__ == "__main__":
    main()
