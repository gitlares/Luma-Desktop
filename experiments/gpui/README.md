# Luma en GPUI

Experimento de tres superficies Wayland. El panel y el Dock usan layer-shell. Notas es una ventana normal. La interfaz es Rust y GPUI 0.3.0. Sway gestiona el foco y las ventanas. Este documento describe el laboratorio anterior. Para la versión sin Sway, consultar [Luma Compositor](../compositor/README.md). El botón oscuro abre la Calculadora de GNOME como aplicación externa.

## Compilar

Desde la raíz del repositorio con Rust estable reciente, bibliotecas nativas de [GPUI para Linux](https://gpui.rs/docs/platforms/linux/) y acceso al nodo de renderizado de la GPU.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
cd experiments/gpui
cargo test --locked -j 4
cargo build --locked -j 4
./lab.sh
```

En Magnolia se usaron Rust 1.101.0, Sway 1.11, swaybg, rsvg-convert y una sesión D-Bus aislada. El script crea una pantalla virtual privada, sin instalar una sesión de GDM. Requiere el nodo de GPU en WLR_RENDER_DRM_DEVICE o /dev/dri/renderD128. Los dos archivos plugin.wasm también pueden compilarse en otra máquina y copiarse antes de compilar la interfaz. El binario los incorpora en tiempo de compilación.

Para inspeccionar la pantalla, usar el XDG_RUNTIME_DIR impreso por lab.sh en una segunda terminal y seleccionar el socket Wayland de ese directorio. Para cerrarla, usar swaymsg con el socket IPC de ese mismo directorio. No ejecutar comandos de control sobre la sesión principal.

## Recorrido

- Abrir la Calculadora desde el Dock. El panel debe retirar las acciones de Notas. Pulsar el icono morado para volver.
- Mover Notas arrastrando el título. Los botones de la izquierda cierran la ventana, la minimizan y alternan pantalla completa. Escape vuelve a la vista normal. El Dock permite recuperarla.
- Crear una nota con el lápiz o Alt+N. El editor solo añade caracteres al final y borra con retroceso. Las notas son temporales. Alt+M minimiza y Alt+W cierra la ventana. El navegador puede reservar combinaciones.
- En Luma, simular el fallo del reloj. Elegir Tiempo de lectura en Visualización o en la barra de herramientas. Reactivar el reloj. El menú contextual es experimental.

## Límites

La gestión de ventanas usa swaymsg con selectores fijos para esta sesión. El panel solo conoce las acciones de Notas. Los módulos de reloj y lectura son los dos ejemplos Rust/Wasm del laboratorio anterior. El host Rust usa Wasmi, un proceso efímero por invocación, sin importaciones, con combustible, límite de memoria lineal y espera máxima. El manifiesto se valida contra una lista cerrada. Las ubicaciones se programan en la interfaz. No instalar módulos externos. Faltan control de saturación, límites de memoria total del proceso y aislamiento a nivel del sistema operativo.

Ver [evaluación de requisitos](../../docs/investigacion/03-gpui.md).
