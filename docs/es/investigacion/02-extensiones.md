# Extensiones y comportamiento familiar de macOS

El usuario pide que los plugins amplíen el escritorio y que los atajos, el ratón y la posición de los botones resulten familiares a quienes vienen de macOS. El [experimento de extensiones](../../../experiments/extensions/README.md) evalúa dos módulos propios. La arquitectura final sigue abierta.

## Qué puede ampliar un plugin

| Superficie | Aporte | Estado |
|---|---|---|
| Barra superior | Hora local | Probado dentro de Luma |
| Menú Visualización, barra de herramientas y clic secundario | Una acción compartida para estimar la lectura | Probado en el editor de Luma |
| Dock | Acciones rápidas para el elemento seleccionado | Propuesta |
| Búsqueda y servicios | Comandos sobre una selección autorizada, con vista previa | Propuesta |
| Centro de control | Indicadores e interruptores con permisos específicos | Propuesta |
| Archivos | Acciones sobre archivos elegidos, sin acceso general al disco | Propuesta |

El escritorio debe arbitrar permisos, prioridad y colisiones de atajos. Reservar al sistema los controles de ventana, cierre de sesión, autenticación y captura global de entrada. Para integrar acciones en aplicaciones externas hay que resolver la [asociación con la ventana activa](01-menu-global.md), invalidar resultados al cambiar de documento y comprobar la autorización al ejecutar. No inyectar opciones en menús privados ni prometer cobertura sin integración.

## Criterios de interacción

| Comportamiento | Prueba y límite actual |
|---|---|
| Cerrar, minimizar, pantalla completa | Rojo, amarillo y verde arriba a la izquierda en ese orden, con etiquetas accesibles. El verde amplía la nota dentro de la demo. Faltan mosaico, zoom alternativo y aplicaciones con decoración propia. |
| ⌘W, ⌘M, ⌘Q, ⌃⌘F | En la demo Alt ocupa el lugar de Command. Cerrar conserva la nota en memoria, minimizar la oculta, salir termina el proceso. Falta separar el ciclo de vida de varias ventanas y aplicaciones. |
| ⌘A/C/X/V/Z | Acciones locales del editor. Falta probar Option, AltGr, teclas muertas, rehacer, navegación por palabras, terminales y acceso remoto. No traducir globalmente Command a Control. |
| ⌘Tab, ⌘ con acento grave y ⌘Espacio | Reservar para cambiar de aplicación, cambiar de ventana y buscar. Requieren pruebas en sesión propia, incluidas distribuciones en español. |
| Ratón | Clic secundario en la nota. Pendientes desplazamiento natural configurable, aceleración, doble clic en título, arrastre y selección. |
| Accesibilidad | Verificar navegación completa por teclado, nombres con lector de pantalla, escalado y contraste, transparencia y movimiento reducidos. |

La posición de los controles de terceros depende de quién dibuja el marco. Comprobar por separado ventanas decoradas por el compositor y por el cliente. La referencia de Apple fija el comportamiento buscado. La prueba de una nota no acredita paridad con macOS.

## Alternativas y fuentes

Una biblioteca nativa integrada comparte el proceso y sus fallos. Un proceso nativo facilita aislar caídas pero exige gestionar permisos del sistema y un protocolo propio. Wasm en un ejecutor externo aporta una interfaz pequeña y límites del motor a cambio de mantener el ABI y actualizar Wasmtime. Medir CPU, PSS, latencia y recuperación con la misma tarea antes de elegir.

Referencias consultadas el 31 de diciembre de 2026 — [barra de menús de Apple](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar), [atajos](https://support.apple.com/es-mx/102650), [controles de ventanas](https://support.apple.com/es-mx/guide/mac-help/-mchlp2469/mac), [decoraciones Wayland](https://wayland.app/protocols/xdg-decoration-unstable-v1), [límites de Wasmtime](https://docs.wasmtime.dev/api/wasmtime/struct.Store.html) e [interrupciones](https://docs.wasmtime.dev/examples-interrupting-wasm.html).
