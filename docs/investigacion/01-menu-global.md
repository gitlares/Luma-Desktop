# Investigación 01 · ¿Cuánto escritorio necesitamos construir?

## Caso común

Abrir dos ventanas de Kate con documentos distintos. Cambiar de una a otra y después a una aplicación GTK con cabecera propia. Abrir el menú superior, volver al editor y cerrar la ventana activa. Repetir con teclado y dos monitores.

Para cada paso, describir quién conoce el foco, cómo se identifica la ventana, qué acciones expone la aplicación y qué sucede cuando el panel recibe un clic. Comprobar si el menú sigue asociado al documento correcto. Distinguir la decoración que controla la aplicación de la que controla el compositor.

| Camino | Pregunta que debe responder | Riesgo que investigar |
|---|---|---|
| Shell propio sobre compositor existente | ¿Qué protocolos o API permiten conocer la ventana activa y su menú? | Dependencia de interfaces particulares |
| Compositor propio con módulos de Smithay | ¿Qué protocolos resuelve y qué partes se pueden omitir? | Integración con el renderizador elegido |
| Compositor propio sobre wayland-server | ¿Qué control adicional tiene valor visible? | Mantener estados, entrada, buffers y protocolos |

La elección del renderizador es una pregunta independiente. Un compositor propio tampoco puede deducir automáticamente todas las acciones que una aplicación no publica.

## Entrega de la investigación

Preparar una tabla de capacidades verificadas, limitaciones y preguntas pendientes. Indicar qué opción merece una prueba y por qué. Si dos opciones parecen equivalentes, proponer la prueba más pequeña que pueda distinguirlas.

## Posibles pruebas posteriores

- **Menú**. Seguir una acción desde la ventana activa hasta el panel. Verificar que nunca se envía al documento equivocado.
- **GPU**. Distinguir una escena simulada de una superficie Wayland real. Registrar si hubo copia, espera de CPU o renderizado por software. Una prueba anidada no acredita salida directa por DRM/KMS.
- **Consumo**. Anotar GPU, controlador, resolución, frecuencia y versión del código. Medir PSS, CPU y despertares durante 60 segundos en reposo. Repetir con ventanas en movimiento y comparar tiempos de cuadro p50 y p95. Registrar VRAM por separado si está disponible.

## Fuentes iniciales para contrastar

- [Protocolo KDE AppMenu](https://github.com/KDE/plasma-wayland-protocols/blob/master/src/protocols/appmenu.xml)
- [Acciones de GTK](https://docs.gtk.org/gtk4/actions.html)
- [Smithay y sus módulos](https://github.com/Smithay/smithay/blob/master/Cargo.toml)
- [wayland-server](https://docs.rs/wayland-server/latest/wayland_server/)
- [Discusión de Smithay sobre wgpu](https://github.com/Smithay/smithay/issues/928)
- [API de dispositivos de wgpu](https://docs.rs/wgpu/latest/wgpu/struct.Device.html)
- [GPUI](https://github.com/zed-industries/gpui)
