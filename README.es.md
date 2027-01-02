[English](README.md)

<p align="center">
  <img src="assets/brand/luma.png" width="112" alt="Icono de Luma Desktop">
</p>

<h1 align="center">Luma Desktop</h1>

<p align="center"><strong>Un escritorio Wayland para Linux, pensado para quienes vienen de macOS.</strong></p>

<p align="center">
  <a href="#estado-del-proyecto">Estado</a> ·
  <a href="#probar-luma">Probar Luma</a> ·
  <a href="#cómo-contribuir">Contribuir</a> ·
  <a href="https://github.com/gitlares/Luma-Desktop/issues">Issues</a>
</p>

Estamos construyendo Luma para llevar a Linux la experiencia de uso que valoramos de macOS. Queremos que cambiar de aplicación, buscar una acción en el menú o editar un documento resulte familiar desde el primer día.

> **Luma es un entorno de escritorio, no una distribución de Linux.** Nuestra imagen basada en Ubuntu existe solo para probar con comodidad y controlar la experiencia en nuestros experimentos. No pretendemos crear otra distribución ni sumar fragmentación a Linux.

![Luma Desktop con Notas, Terminal, la barra de menús y el Dock](docs/screenshots/2027-01-01-tour/desktop.webp)

*Notas, Terminal y el Dock en una sesión virtual en inglés de Magnolia, a 2880 × 1800 y 2×, con archivos de ejemplo.* [Historial visual](docs/screenshots/README.md)

## Por qué Luma

Los escritorios de Linux han alcanzado un nivel técnico extraordinario. Sin embargo, algunos de sus flujos de trabajo no encajan con nuestra forma de usar la computadora. Quienes llevamos años trabajando en macOS hemos aprendido a distinguir entre cerrar una ventana y salir de una aplicación, a buscar las acciones en el menú superior y a movernos entre documentos sin soltar el teclado.

Luma nació para explorar cómo conservar esos hábitos en Linux. Tomamos las [Human Interface Guidelines de Apple para macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos/) como referencia para diseñar e implementar la navegación, los menús, la tipografía, los atajos y la accesibilidad. Luma desarrolla controles propios en Rust con luma-ui y GPUI. Usamos Inter y exigimos recursos originales o con licencias compatibles. Queremos comprobar cada comportamiento con aplicaciones reales y documentar los límites de compatibilidad.

Un ejemplo resume el reto. En una terminal, **⌘C debe copiar y Ctrl+C debe conservar su función de interrupción**. Para conseguirlo necesitamos entender qué acción espera la persona y qué admite la aplicación, además de reconocer las teclas que pulsó.

## Estado del proyecto

**Prototipo experimental.** Luma ya ha funcionado en una sesión física independiente de GNOME y Sway sobre Ubuntu LTS. Todavía no es adecuado para el trabajo diario. La sesión empaquetada permite [bloquear la pantalla](docs/screenshots/28bd8c2/lock-es.png) con Control+Command+Q y autenticación PAM. Todavía no se debe depender del bloqueo automático ni de la recuperación completa tras un fallo. En Alpha 3, las notas son temporales. Usa solo datos de prueba.

| Área | Lo que funciona hoy | Siguiente objetivo |
|---|---|---|
| Compositor | Rust y Smithay, varias pantallas con su propio modo, escala y posición, HDMI a 60 y 75 Hz, teclado, mouse y dos escritorios virtuales | Recuperar la sesión y repetir las pruebas de reconexión HDMI |
| Interfaz | Barra superior, Dock animado, Ajustes y Notas bajo demanda en Rust con GPUI | Integrar las acciones de otras aplicaciones en el menú global |
| Aplicaciones | Files con gestión de archivos, cuatro vistas, búsqueda y Papelera ([lista de paridad](docs/finder-parity.md)), Luma Terminal, Trazo y Luma Calculator | Probar navegadores, editores, terminales y aplicaciones X11 mediante XWayland |
| Extensiones | Reloj y tiempo de lectura como módulos Rust y WebAssembly | Ampliar los puntos de extensión y comprobar el aislamiento ante fallos |

Queremos que Luma sea uno de los escritorios más ligeros de Linux. Medimos memoria, CPU, consumo gráfico y respuesta del teclado. Una mejora de rendimiento debe conservar la calidad visual. Publicamos las [mediciones físicas y sus limitaciones](docs/es/investigacion/06-magnolia-hdmi.md) para que otras personas puedan repetirlas.

Ubuntu LTS es nuestra primera plataforma. Diseñamos Luma para aprovechar los servicios del sistema sin exigir un gestor de inicio concreto. La portabilidad a otros entornos está pendiente de validación.

## Avances recientes

[Historial de versiones](CHANGELOG.md) · [Stable](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable) · [Development](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-testing)

| Canal | Versión | Novedades |
| --- | --- | --- |
| Stable · predeterminado | 0.1 Alpha 3 | Actualizaciones y restauración desde Ajustes, cuatro vistas de Files y recuperación desde la Papelera. Las notas son temporales. |
| Development · pruebas | 0.1 Alpha 4 | Notas guarda localmente. Trazo permite buscar palabras completas e ignorar mayúsculas. El actualizador muestra versiones Alpha. |

Solo el responsable del proyecto decide cuándo promover una versión concreta a Stable. Se conservan los mismos paquetes. Usuarios y grupos sigue en `main`, fuera de Alpha 4.

### Capturas anteriores

Estas capturas corresponden a las versiones `5ca361f` y `921e766`. Los [nuevos iconos de Luma](assets/brand/README.md#application-icons) se integraron después.

En la MacBook Pro de 2015 ya funcionan dos pantallas a la vez. El BenQ GW2780 es la principal por HDMI a 1920 × 1080 y 60 Hz. La pantalla interna de 2560 × 1600 extiende el escritorio hacia la izquierda con escala de 1,75×.

| Pegar con ⌘V en Brave | Editar el texto recuperado en Notas |
| --- | --- |
| ![Campo de Brave después de pegar](docs/screenshots/5ca361f/web-paste.png) | ![Notas con el texto recuperado](docs/screenshots/5ca361f/notes.png) |

Luma adapta los atajos de edición según el tipo de aplicación. Probamos el intercambio de texto entre Notas, GTK y Brave con teclado latinoamericano en una sesión virtual de Magnolia. [Pruebas y límites del portapapeles](docs/external-windows.md#clipboard).

| Ajustes del trackpad | Redimensionar desde las esquinas |
| --- | --- |
| ![Gestos para cambiar de escritorio](docs/screenshots/921e766/gestures.png) | ![Notas tras cambiar el tamaño](docs/screenshots/921e766/anchored-1.5.png) |

Desliza dos dedos para desplazarte y tres para cambiar de escritorio. Puedes elegir cuatro en **Ajustes del Sistema → Trackpad → Más gestos**. Arrastra un borde o una esquina para cambiar el tamaño de una ventana y pulsa Escape para cancelar. [Capturas por versión](docs/screenshots/README.md) · [Pendientes](docs/checklist.md)

## Explora el escritorio

| Terminal | Aplicaciones |
|---|---|
| ![Terminal de Luma con archivos de ejemplo](docs/screenshots/2027-01-01-tour/terminal.webp) | ![Cuadrícula de aplicaciones con búsqueda y categorías](docs/screenshots/2027-01-01-tour/launcher.webp) |
| **Files** | **Ajustes del Sistema** |
| ![Files con una carpeta personal de ejemplo](docs/screenshots/2027-01-01-tour/finder.webp) | ![Página Apariencia de Ajustes del Sistema](docs/screenshots/2027-01-01-tour/settings.webp) |
| **Menú de Luma** | **Acerca de este equipo** |
| ![Menú de Luma abierto con Reiniciar, Apagar y Cerrar sesión](docs/screenshots/2027-01-01-tour/menu.webp) | ![Ventana Acerca de en Magnolia, el equipo de pruebas](docs/screenshots/2027-01-01-tour/about.webp) |

Luma dibuja sus propios punteros, incluida una bolita de espera para las aplicaciones que dejan de responder.

<img src="docs/screenshots/2027-01-01-pointers/shapes.png" width="544" alt="Punteros de Luma ampliados">

- Las [aplicaciones externas](docs/external-windows.md) aparecen en el Dock. Haz clic derecho y elige **Mantener en el Dock** si hay un lanzador asociado. Un clic recupera la ventana. Para moverla sin barra de título, mantén **Control + ⌘** y arrastra dentro de ella.
- Pulsa **Aplicaciones** junto a Files en el Dock o usa **⌘Espacio** y escribe parte del nombre de una aplicación. **⌘1** abre la cuadrícula. Cambia de categoría con Tab o Mayús+Tab, elige con las flechas y abre con Intro. Esc cierra el buscador. Por ahora solo busca aplicaciones.
- Abre **Files → Aplicaciones** o pulsa **⌘⇧A** en Files. Usa las flechas y pulsa Intro para abrir una aplicación. Files consulta los lanzadores instalados bajo demanda y muestra sus iconos cuando los encuentra.
- [Genera y prueba la imagen Live de Stable](packaging/README.md) para amd64 UEFI. El modo Live predeterminado no conserva cambios. La instalación es experimental.
- En **Ajustes del Sistema → [Actualización de software](docs/screenshots/alpha4/es.png)** puedes leer las novedades, elegir Stable o Development, actualizar o restaurar la versión anterior.
- En **[Ajustes del Sistema → Apariencia](docs/screenshots/2027-01-01-tour/settings.webp)** puedes cambiar el tema, la intensidad del vidrio y el color de acento. Las flechas recorren las páginas visitadas. Las [notas de diseño](docs/native-appearance.md) explican qué aplicaciones respetan esas opciones.
- En **Ajustes del Sistema → Escritorio y Dock** puedes colocar el Dock a la izquierda, abajo o a la derecha. Ajusta el tamaño de los iconos y su ampliación o activa la ocultación automática.
- Abre **Notas** para probar la nueva tipografía. El editor utiliza Inter de 17 px con un interlineado de 25 px a escala 1×.
- Haz clic en la **fecha y la hora** para abrir el [centro de notificaciones](docs/screenshots/2027-01-01-center/center-es.png). Muestra el mes y los avisos de Luma. La captura usa resultados de red simulados. El [receptor opcional de D-Bus](experiments/compositor/README.md#external-notifications) recibe avisos de texto de otras aplicaciones en la sesión privada de Luma. [Medimos las dos versiones en Magnolia](docs/physical-desktops.md#external-notifications).

## Vidrio y rendimiento

En **Ajustes del Sistema → Fondo de pantalla** puedes cambiar el fondo de todos los escritorios. Puedes elegir Luma, Magnolia crepuscular, Eclipse pastel o Cristal índigo. La sesión física recuerda tu elección. En **Ajustes del Sistema → Salvapantallas** puedes probar Fluir con ese fondo en modo Suave o Abstracto. La [guía de configuración](experiments/compositor/README.md) explica cómo añadir las imágenes locales opcionales.

Las ventanas propias comparten botones con relieve. El compositor reutiliza el fondo de la barra superior, el Dock y las barras laterales. El texto del editor conserva la resolución de la pantalla. Los iconos ampliados se pueden pulsar por encima de la bandeja. [Consulta las mediciones físicas](docs/physical-desktops.md#native-appearance).

En **Ajustes del Sistema → Escritorio y Dock → Reducir movimiento** puedes desactivar la ampliación y el salto de apertura. El Dock, el lanzador y el selector de aplicaciones comparten los iconos a color de Luma. Las aplicaciones externas conservan sus iconos instalados. Desde la barra puedes consultar redes Wi-Fi y Ethernet. Falta validar el cambio de red en el equipo.

En la misma pantalla HDMI, el compositor y el panel de la prueba anterior de animación usaron **77,89 MiB** de memoria proporcional al arrancar. GNOME Shell usó **158,76 MiB**. Al alternar la barra lateral de Notas, el núcleo de Luma usó el 0,200 % de un núcleo de CPU frente al 0,595 % de GNOME, pero necesitó más tiempo de GPU (12,88 frente a 8,76 ms cada diez segundos).

En la [prueba del Dock](docs/physical-desktops.md#dock-frame-pacing), ajustar la animación al ritmo de la pantalla redujo el intervalo mediano entre imágenes de 40,02 a 13,34 ms. Durante el recorrido, el uso de CPU pasó del 2,10 % al 4,40 % de un núcleo.

En esa prueba, la sesión completa de Luma usó 98,75 MiB al arrancar y 119,33 MiB con Notas. Los escritorios incluyen servicios distintos y en GNOME se usó una versión anterior de Notas. La optimización de fuentes es opcional. Consulta la [comparación física y sus limitaciones](docs/physical-desktops.md) y las [pruebas de renderizado](docs/renderer-lab.md).

## Probar Luma

**Ubuntu 26.04 LTS · amd64 (Intel o AMD de 64 bits).** Usa un equipo de pruebas. El proyecto sigue en fase experimental, incluso en Stable.

1. **Ya tengo Ubuntu.** En [Stable → Assets](https://github.com/gitlares/Luma-Desktop/releases/tag/apt-stable), guarda únicamente el último archivo `luma-desktop_…_amd64.deb` en una carpeta vacía. Abre una terminal en esa carpeta y ejecuta `sudo apt install ./luma-desktop_*_amd64.deb`. Cierra sesión y elige **Luma** en el selector de sesiones. Para volver, elige **GNOME**. Omite `luma-os` para conservar tu gestor de inicio de sesión.
2. **Quiero probar sin instalar.** [Genera la ISO localmente](packaging/README.md) y [pruébala en una máquina virtual](packaging/README.md#testing). Elige **Try Luma** para una sesión temporal. No distribuimos una ISO precompilada.
3. **Quiero probar el instalador.** En una máquina virtual con disco vacío, elige **Install Luma**. [Probamos Calamares hasta la creación del usuario](docs/screenshots/live-0b798ed/verification.md). La instalación completa y el arranque desde el disco siguen pendientes de validación.
4. **Ya uso Luma.** En **Ajustes del Sistema → Actualización de software** puedes consultar novedades, actualizar, volver a una versión disponible o cambiar de Stable a Development. Volver al canal Stable no baja la versión instalada.

[Cómo llegan las actualizaciones](packaging/deb/updates.md#release-procedure) · Stable y Development son canales de actualización. Integrar código en `main` no publica en ninguno de ellos.

Para desarrollar, abre el [laboratorio virtual](experiments/compositor/README.md#virtual-output).

Para conocer el diseño del proyecto, consulta la [arquitectura de sesión y teclado](docs/es/investigacion/05-sesion-y-teclado.md), los [experimentos de extensiones](docs/es/investigacion/02-extensiones.md) y la [bitácora](docs/es/bitacora.md).

## Cómo contribuir

**Necesitamos ayuda para escribir código, diseñar funcionalidades y probar Luma en más equipos.** También puedes contribuir sin programar.

- **Desarrollo en Rust y Wayland.** Ayúdanos con la gestión de ventanas, la recuperación del panel, los dispositivos de entrada o el renderizado.
- **Diseño y accesibilidad.** Describe un flujo que te gustaría conservar de macOS. Indica qué debería ocurrir con el foco, el teclado, el mouse y los menús en cada paso.
- **Compatibilidad.** Prueba una aplicación que uses a diario. Cuéntanos qué ocurre al copiar, cambiar de documento, abrir un diálogo o cerrar una pestaña.
- **Rendimiento y calidad visual.** Comparte mediciones reproducibles o capturas que muestren problemas de nitidez, escala o contraste.
- **Documentación.** Prueba la guía en una instalación limpia y señala los pasos que falten.

Puedes [abrir una propuesta o informar de un problema](https://github.com/gitlares/Luma-Desktop/issues/new) o consultar la [guía de contribución](CONTRIBUTING.md) para preparar un cambio.

---

Luma Desktop es un proyecto independiente, sin afiliación con Apple. macOS es una marca de Apple Inc.

El código original se distribuye bajo [MIT](LICENSE). Consulta los [avisos de terceros](THIRD_PARTY.md) y el [plan de desarrollo](docs/roadmap.md).
