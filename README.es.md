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

![Luma Desktop con Notas, la barra de menús y el Dock](docs/screenshots/a0e4296/desktop-hdmi.png)

*Sesión física de Magnolia en inglés, por HDMI a 1920 × 1080, 75 Hz y escala del 100 %.* [Historial visual](docs/screenshots/README.md)

## Por qué Luma

Los escritorios de Linux han alcanzado un nivel técnico extraordinario. Sin embargo, algunos de sus flujos de trabajo no encajan con nuestra forma de usar la computadora. Quienes llevamos años trabajando en macOS hemos aprendido a distinguir entre cerrar una ventana y salir de una aplicación, a buscar las acciones en el menú superior y a movernos entre documentos sin soltar el teclado.

Luma nació para explorar cómo conservar esos hábitos en Linux. Tomamos las [Human Interface Guidelines de Apple para macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos/) como referencia para diseñar e implementar la navegación, los menús, la tipografía, los atajos y la accesibilidad. Queremos comprobar cada comportamiento con aplicaciones reales y documentar los límites de compatibilidad.

Un ejemplo resume el reto. En una terminal, **⌘C debe copiar y Ctrl+C debe conservar su función de interrupción**. Para conseguirlo necesitamos entender qué acción espera la persona y qué admite la aplicación, además de reconocer las teclas que pulsó.

## Estado del proyecto

**Prototipo experimental.** Luma ya ha funcionado en una sesión física independiente de GNOME y Sway sobre Ubuntu LTS. Todavía no es adecuado para el trabajo diario. Faltan, entre otras cosas, el bloqueo seguro y la recuperación de sesión. Las notas de la demostración son temporales.

| Área | Lo que funciona hoy | Siguiente objetivo |
|---|---|---|
| Compositor | Rust y Smithay, selección automática de una pantalla, HDMI a 60 y 75 Hz, teclado, mouse y dos escritorios virtuales | Recuperar la sesión y admitir más configuraciones de pantalla |
| Interfaz | Barra superior, Dock animado, Ajustes y Notas bajo demanda en Rust con GPUI | Integrar las acciones de otras aplicaciones en el menú global |
| Aplicaciones | Finder de lectura con vista rápida de texto, Terminal mediante Ptyxis y Calculadora de GNOME | Probar navegadores, editores, terminales y aplicaciones X11 mediante XWayland |
| Extensiones | Reloj y tiempo de lectura como módulos Rust y WebAssembly | Ampliar los puntos de extensión y comprobar el aislamiento ante fallos |

Queremos que Luma sea uno de los escritorios más ligeros de Linux. Medimos memoria, CPU, consumo gráfico y respuesta del teclado. Una mejora de rendimiento debe conservar la calidad visual. Publicamos las [mediciones físicas y sus limitaciones](docs/es/investigacion/06-magnolia-hdmi.md) para que otras personas puedan repetirlas.

Ubuntu LTS es nuestra primera plataforma. Diseñamos Luma para aprovechar los servicios del sistema sin exigir un gestor de inicio concreto. La portabilidad a otros entornos está pendiente de validación.

## Vidrio y rendimiento

En **Ajustes del Sistema → Fondo de pantalla** puedes cambiar el fondo de todos los escritorios. La sesión física recuerda tu elección. La [guía de configuración](experiments/compositor/README.md) explica cómo añadir las tres imágenes opcionales.

El compositor calcula las sombras en la GPU y limita el efecto de vidrio a la barra superior y el Dock. Al mover Notas detrás del Dock, ambos efectos añadieron unos 0,13 ms de trabajo de GPU por presentación. En **Ajustes del Sistema → Escritorio y Dock → Reducir movimiento** puedes desactivar la ampliación y el salto de apertura. La Calculadora usa su icono instalado. Finder y el acceso a Terminal usan iconos propios. Desde la barra puedes consultar redes Wi-Fi y Ethernet. Falta validar el cambio de red en el equipo.

Buscamos consumir menos memoria y CPU que GNOME sin perder calidad visual ni fluidez. En la [comparación física](docs/physical-desktops.md), el compositor y el panel de Luma usaron 81,47 MiB al arrancar y GNOME Shell usó 158,76 MiB. Luma necesitó más tiempo gráfico al alternar la barra lateral. Las sesiones incluyen servicios distintos.

**Mediciones de Luma.** En Magnolia, con el compositor habitual y la versión compacta de prueba de GPUI, medimos **85,62 MiB** al iniciar y **105,71 MiB** al abrir Notas. Con la versión de referencia medimos 90,44 y 116,55 MiB. Incluimos el compositor, el panel con el Dock y el lanzador o Notas. Medimos la memoria gráfica por separado. Consulta la [comparación física de GPUI, ash y wgpu](docs/renderer-lab.md) y las [pruebas anteriores](docs/development-log.md#physical-benchmark).

## Probar Luma

Empieza por la [guía del compositor y el laboratorio virtual](experiments/compositor/README.md). Incluye requisitos, compilación y pruebas de teclado. El laboratorio permite experimentar sin sustituir tu escritorio. Usa datos de prueba y evita introducir credenciales.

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
