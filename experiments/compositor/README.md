# Luma Compositor · laboratorio físico y virtual

El servidor Wayland pertenece a Luma. Está escrito en Rust sobre Smithay 0.7.1. Gestiona el foco, la colocación, el movimiento, el orden y el estado de ventanas y superficies layer-shell. El shell en GPUI dibuja el fondo, el panel, el Dock y Notas. El renderizador de composición usa EGL/GLES y el cliente GPUI usa wgpu/Vulkan. En este laboratorio los dos usan la Radeon mediante el nodo de renderizado de Magnolia. Esta prueba no inicia Sway ni usa el servidor de ventanas de GNOME.

## Primera sesión física

En una consola local de pruebas con acceso al asiento, una sola pantalla 1080p a 75 Hz y los requisitos de GPUI ya compilados, activar la característica opcional monitor. Requiere las bibliotecas de desarrollo de GBM, DRM, libinput, udev y libseat. libseat debe estar disponible en tiempo de ejecución. Usar el usuario local del asiento, nunca root.

```sh
cd experiments/compositor
cargo build --release --locked --features monitor
./standalone.sh
```

El lanzador usa PC por defecto, acepta LUMA_KEYBOARD=mac y requiere una consola sin DISPLAY ni WAYLAND_DISPLAY. F12 termina el laboratorio. El retorno a la consola anterior en Magnolia lo proporciona el entorno temporal de la prueba. En otro arranque se regresa al lanzador. No existe aún una sesión persistente de GDM. El cambio de asiento termina el ensayo. No existe bloqueo de sesión seguro. No introducir credenciales.

El [informe de Magnolia](../../docs/investigacion/06-magnolia-hdmi.md) documenta limitaciones, bibliotecas temporales y mediciones. La prueba virtual se mantiene separada.

## Reproducir la prueba virtual en Magnolia

Requiere el entorno de compilación de GPUI, Rust estable, Inter, rsvg-convert, dbus-run-session, la Calculadora de GNOME y un nodo /dev/dri/renderD128 accesible con Mesa. Compilar desde la raíz de Luma.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
cargo build --release --locked --manifest-path experiments/gpui/Cargo.toml -j 3
cd experiments/compositor
cargo test --release --locked
cargo build --release --locked
LUMA_MODE=1920x1080 LUMA_SCALE=1.5 LUMA_KEYBOARD=mac ./lab.sh
```

El script usa un directorio de ejecución privado. La pantalla es virtual. Para abrir clientes desde el mismo equipo, usar el XDG_RUNTIME_DIR que imprime y WAYLAND_DISPLAY=wayland-luma. No cambiar los valores de la sesión principal. El parámetro --shell-only arranca sin la ventana de Notas para comparar consumos. No ejecutar dos servidores en el mismo directorio. La sesión de prueba no instala nada en GDM.

## Teclado e interacción

- LUMA_KEYBOARD=mac es el valor predeterminado. Super corresponde a Command y Control se mantiene separado.
- LUMA_KEYBOARD=pc intercambia Alt y Super izquierdos mediante XKB. Alt izquierdo actúa como Command. AltGr conserva su ubicación.
- Se retiró el perfil de intercambio global de Control y Command.
- El compositor reconoce ⌘Tab, ⌘ con acento grave, ⌘M, ⌘H, ⌘W, ⌘Q y ⌃⌘F. La agrupación usa la conexión Wayland y el identificador de la aplicación. Solo se conmuta entre ventanas recientes. ⌘Q solicita cerrar ventanas de ese cliente sin matar el proceso. Faltan el selector visual y las aplicaciones con varios procesos.
- Notas interpreta ⌘N, ⌘A, ⌘X, ⌘C, ⌘V, ⌘Z y ⇧⌘Z. Es un editor temporal de prueba con selección completa y escritura al final. El contenido se descarta al terminar la sesión.
- El visor usa una entrada virtual de laboratorio con distribución estadounidense parcial. El navegador o el Mac pueden interceptar teclas. La entrada física usa libinput en la sesión independiente. Falta una política por aplicación para traducir órdenes dentro de clientes Linux.

## Escalado

El modo y la escala se leen al arrancar. Se anuncian wl_output, xdg-output, wp_viewporter y wp_fractional_scale_v1. Las ventanas se colocan en coordenadas lógicas. Probar contenido y eventos por separado. Que un cliente reciba la escala preferida no garantiza que genere sus buffers al tamaño ideal. Falta cambio de resolución en caliente, escalado por monitor y Xwayland.

## Alcance y privacidad

El visor es opcional. LUMA_PREVIEW=1 habilita un adaptador RFB mínimo para noVNC en un socket Unix local en el directorio privado. No comparte el portapapeles del Mac. Requiere un túnel privado de confianza. No publicar el visor en la red. La captura lee píxeles de la GPU y añade coste. No se activa durante las mediciones. Las aplicaciones del laboratorio y el canal de control local deben ser de confianza.

El entorno sigue siendo experimental. Faltan recuperación de la sesión física, soporte completo de ventanas emergentes, gestión de monitores, aislamiento frente a clientes maliciosos, accesibilidad integral, atajos por distribución, menú global de terceros y Liquid Glass. No usar como sesión de trabajo.

El código de delegación de protocolos parte del ejemplo minimal de Smithay. Véase [la licencia correspondiente](LICENSE-Smithay).

## Prueba de entrada reproducible

Si Inter está en un directorio privado, pasar su ruta absoluta mediante LUMA_FONT_DIR. Para repetir la prueba en una sesión nueva, iniciar `LUMA_PREVIEW=1 LUMA_SCALE=1.5 LUMA_MODE=1920x1080 ./lab.sh`. Desde otra terminal en este directorio, ejecutar `XDG_RUNTIME_DIR=/ruta/impresa python3 probe.py mac` con la ventana inicial de Notas y sin otro visor conectado. El programa envía teclas virtuales, modifica una nota temporal y compara muestras de la imagen antes y después de restaurar. Para los demás perfiles usar el mismo nombre en LUMA_KEYBOARD y en el argumento de probe.py. Las [mediciones](../../docs/investigacion/04-compositor.md) se hacen por separado con el visor desactivado.

### Atribuir memoria y comprobar entrega de teclado

- components.sh usa sesiones virtuales efímeras y requiere los dos binarios release, el muestreador, dbus-run-session y rsvg-convert. Con --compare usa la utilidad magick de Magnolia para comparar el fondo en una superficie GPUI con una textura única del compositor. Las dos rutas conservan el mismo tamaño físico.
- El próximo inicio de standalone.sh aprovechará la textura si magick está disponible. LUMA_WALLPAPER_MODE=gpui conserva la referencia. LUMA_RENDER_NODE permite seleccionar un nodo de renderizado. El modo físico permanece restringido a 1080p y 75 Hz.
- latency.py mide eventos sintéticos en un entorno temporal con weston-eventdemo. La prueba no se conecta al teclado físico.
