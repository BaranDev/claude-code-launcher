<img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/logo.webp" width="96" alt="El logo de Claude Launcher, un globo de chat con forma de gato que guiña un ojo">

# claude-code-launcher

[![CI](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml/badge.svg)](https://github.com/BaranDev/claude-code-launcher/actions/workflows/ci.yml) [![npm](https://img.shields.io/npm/v/@barandev/claude-launcher)](https://www.npmjs.com/package/@barandev/claude-launcher) [![license](https://img.shields.io/badge/license-MIT%20%2B%20Attribution-blue)](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE) [![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/BaranDev/claude-code-launcher/badge)](https://scorecard.dev/viewer/?uri=github.com/BaranDev/claude-code-launcher)

<p align="center"><a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.md">English</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.tr.md">Türkçe</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.zh-CN.md">简体中文</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ja.md">日本語</a> · <a href="https://github.com/BaranDev/claude-code-launcher/blob/main/README.ko.md">한국어</a> · <b>Español</b></p>

<p align="center"><a href="#qué-ofrece">Qué ofrece</a> · <a href="#temas">Temas</a> · <a href="#instalación">Instalación</a> · <a href="#seguro-por-diseño">Seguro por diseño</a> · <a href="#ayuda">Ayuda</a> · <a href="#licencia">Licencia</a></p>

**Retoma cualquier chat de Claude Code en segundos y en su carpeta.**

Herramienta no oficial de la comunidad, no afiliada a Anthropic ni respaldada por Anthropic.

[Claude Code](https://docs.anthropic.com/en/docs/claude-code) borra los chats que llevas 30 días sin usar y no te avisa. Los demás quedan repartidos por todas las carpetas en las que has trabajado. Este launcher reúne los chats de todos tus proyectos en una sola lista, abre el que elijas en su propia carpeta y te avisa antes de que se borre alguno.

```bash
npm i -g @barandev/claude-launcher
ccl
```

<sub>¿Solo quieres probarlo? `npx @barandev/claude-launcher`</sub>

<video src="https://github.com/user-attachments/assets/67bc397b-bcb6-46b7-9049-2a243382e384" controls>
  <a href="https://github.com/BaranDev/claude-code-launcher"><img src="https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/preview.png" alt="Todos los chats de Claude de todos los proyectos en una sola lista"></a>
</video>

¿Es tu primera vez? [Mira los tutoriales](https://github.com/BaranDev/claude-code-launcher/blob/main/TUTORIAL.md). Un minuto para lo básico y un video corto para cada función. Por ahora la app y las guías están en inglés.

## Qué ofrece

- **Todos los chats en una lista.** Busca por nombre o por lo que escribiste, marca con estrella los que necesitas y agrupa el resto
- **Ningún chat perdido.** Mira cuáles está a punto de borrar Claude Code y consérvalos todos con una tecla. Los chats eliminados se pueden recuperar durante 30 días
- **Varios chats en una ventana.** Siguen trabajando en pestañas o uno al lado del otro, y un aviso emergente te dice cuándo te necesita alguno
- **Reabre los mismos chats con una tecla.** Guarda tus pestañas abiertas con un nombre y con Enter vuelven todas en el mismo orden
- **Deshacer.** Actívalo en una carpeta y podrás dejar tus archivos como estaban antes de cualquier mensaje, incluso si los cambió un comando de la shell
- **Tus límites arriba.** Consulta tus límites de 5 horas y de 7 días y cuándo se restablecen
- **Traslado a otro equipo.** Chats, skills y ajustes en un solo archivo. Tus credenciales se quedan fuera
- **Cuentas de trabajo y personales.** Cada una con sus credenciales y ajustes. Tus chats aparecen en todas
- **Pixel art detrás de cada chat.** Cinco temas incluidos, o crea el tuyo

[GUIDE.md](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md) explica cada función, tecla, comando y ajuste.

## Temas

Cambia de tema en Ctrl+O, crea el tuyo ahí mismo o pídele a Claude que te haga uno en un chat corto. [SKINS.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SKINS.md) explica cómo.

| Synthwave | Voyage |
| --- | --- |
| ![Tema Synthwave](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/synthwave-picker.webp) | ![Tema Voyage](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/voyage-picker.webp) |
| Atardecer de neón sobre una ciudad oscura, el tema por defecto | Mar nocturno en azul marino y dorado |

| Bubblegum Light | Bubblegum Dark |
| --- | --- |
| ![Tema Bubblegum Light](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-picker.webp) | ![Tema Bubblegum Dark](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/bubblegum-dark-picker.webp) |
| El reino de los dulces de día, rosa pastel y alegre | El mismo reino de noche, tranquilo y descansado para la vista |

| Medieval |
| --- |
| ![Tema Medieval](https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/assets/skins/medieval-picker.webp) |
| Un castillo, sus caballeros y un dragón al anochecer |

## Instalación

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher&amp;time=night">
  <img src="https://questlog.cc/decorations/raven-moon?title=Claude%20Launcher&amp;code=npm%20i%20-g%20%40barandev%2Fclaude-launcher" width="100%" alt="Pixel art de un cuervo con una carta delante de una gran luna">
</picture>
</a>
</p>

Para dejarlo instalado, usa npm. Así tienes el comando corto `ccl` y el largo `claude-launcher`.

```bash
npm i -g @barandev/claude-launcher
ccl
```

¿No tienes Node.js? Usa un gestor de paquetes que ya tengas.

| Gestor | Para | Comando |
| --- | --- | --- |
| Homebrew | macOS, Linux | `brew install barandev/tap/claude-code-launcher` |
| Scoop | Windows | `scoop bucket add barandev https://github.com/BaranDev/homebrew-tap` y después `scoop install barandev/claude-code-launcher` |
| Chocolatey | Windows, como administrador | `choco install claude-code-launcher` |
| Cargo | Cualquier sistema con Rust | `cargo install claude-code-launcher` |
| winget | Windows | Próximamente |

Con ellos se instala `claude-launcher`, y su pantalla de bienvenida puede añadir `ccl`. Los dos nombres hacen lo mismo.

También puedes instalarlo con una sola línea. Descarga el binario de la versión publicada y comprueba su suma SHA256 antes de instalar.

```powershell
irm https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.ps1 | iex
```

```bash
curl -fsSL https://raw.githubusercontent.com/BaranDev/claude-code-launcher/main/install.sh | sh
```

Funciona en Windows x64, Linux x64, macOS arm64 y macOS x64, y necesita Claude Code 2.1.335 o posterior. Se ve mejor en una terminal truecolor como Windows Terminal, kitty, WezTerm, iTerm2 o GNOME Terminal. [Más sobre la instalación](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#install)

### Actualización

`ccl update` instala la versión más reciente de la misma forma en que instalaste el launcher. Si usaste un gestor de paquetes o `cargo install`, te muestra el comando que debes ejecutar. [Más sobre las actualizaciones](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#update)

### Desinstalación

Ejecuta primero `ccl uninstall` y después quita el paquete de la misma forma en que lo instalaste, por ejemplo con `npm rm -g @barandev/claude-launcher`. Tus chats se conservan. [Qué elimina](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#uninstall)

## Seguro por diseño

- **Sin telemetría.** Sin analíticas, sin informes de fallos, sin rastreo
- **Tus credenciales no se tocan.** El launcher no las lee, no las copia y no las guarda
- **Poco uso de la red.** Por su cuenta solo busca si hay una versión nueva, como mucho cada 3 horas. Para tus límites deja que Claude Code le pregunte a Anthropic. Puedes desactivar las dos cosas
- **Tus chats se quedan en tu equipo.** El registro nunca guarda prompts ni títulos de chats
- **Versiones que puedes verificar.** GitHub Actions las compila a partir de código público, con sumas de comprobación y registros de compilación firmados

La guía detalla [todo lo que lee, escribe y envía](https://github.com/BaranDev/claude-code-launcher/blob/main/GUIDE.md#safe-by-design).

## Ayuda

Pulsa Ctrl+O y elige **Report a bug or ask for a feature**. Se abre un formulario de GitHub con los datos ya rellenados. Si quieres cambiar el código, consulta [CONTRIBUTING.md](https://github.com/BaranDev/claude-code-launcher/blob/main/CONTRIBUTING.md). Informa de los problemas de seguridad como indica [SECURITY.md](https://github.com/BaranDev/claude-code-launcher/blob/main/SECURITY.md).

## Licencia

[MIT con atribución](https://github.com/BaranDev/claude-code-launcher/blob/main/LICENSE). Úsalo, cámbialo y compártelo libremente, con una sola regla. El crédito de barandev debe seguir visible en la app. Creado por [Barandev](https://github.com/BaranDev).

Claude y Claude Code son marcas comerciales de Anthropic.

El icono pixelado de GitHub procede del favicon de GitHub. GitHub y el logo de GitHub son marcas comerciales de GitHub, Inc.

<p>
<a href="https://questlog.cc">
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://questlog.cc/decorations/forest-footer?time=night">
  <img src="https://questlog.cc/decorations/forest-footer" width="100%" alt="Pixel art de un bosque al anochecer con un zorro dormido y un gato">
</picture>
</a>
</p>

<sub><a href="https://questlog.cc">Banners de pixel art de Questlog, ¡que también hice yo!</a></sub>
