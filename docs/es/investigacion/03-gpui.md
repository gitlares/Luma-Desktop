# GPUI en Magnolia · 31 de diciembre de 2026

**Recomendación provisional**. Continuar con GPUI para el shell y las aplicaciones propias. Reservar al compositor la gestión de ventanas, el foco global, los efectos entre superficies y los dispositivos de entrada. No hay evidencia suficiente para elegir un compositor definitivo.

## Qué se comprobó

El [prototipo](../../../experiments/gpui/README.md) se compiló en Magnolia con Rust 1.101.0 instalado dentro del proyecto. El compilador del sistema 1.93.1 no satisfacía el mínimo de oo7 0.7.3. Se fijaron GPUI y gpui_platform 0.3.0 con Cargo.lock. El árbol de dependencias incluye gpui_renderer_wgpu y wgpu 31.0.1. La interfaz y el ejecutor de plugins de esta versión están escritos en Rust.

Sway 1.11 se ejecutó sin salida física, con una sesión D-Bus privada, Xwayland deshabilitado y una pantalla virtual de 1280 × 800 configurada a 75 Hz. El compositor identificó la RX 6500 XT con radeonsi y GLES. GPUI confirmó RADV NAVI24 con Mesa 26.2.4, is_software_emulated=false y libvulkan_radeon cargada. La captura remota por WayVNC y noVNC llegó al Mac por SSH. No se alteró la sesión activa de GNOME.

| Requisito | Evidencia | Pendiente |
|---|---|---|
| Aplicaciones Linux | Se abrió la Calculadora de GNOME desde el Dock y se obtuvo 16 al sumar 7 y 9. Al cambiar de ventana se ocultaron las acciones de Notas. | Probar WPS, Firefox, Brave, Blender, juegos, portales y Xwayland. En la sesión privada hubo avisos de portales sin pantalla y de tipos de cambio. |
| Rendimiento | En 60.04 s el proceso luma-gpui de desarrollo mostró 93.19 MiB PSS de mediana en 13 muestras y 0.033 % de un núcleo según /proc. | No incluye Sway, otros procesos, GPU ni el canal remoto. Es una observación sin carga controlada. Medir sesiones completas en pantalla física con efectos y percentiles de cuadro. |
| Interacción macOS | Controles propios arriba a la izquierda. Se verificaron minimizar, volver desde el Dock, ampliar, Escape, cerrar y reabrir. | La Calculadora conservó sus botones propios. Faltan accesibilidad, navegación por teclado, escalado y auditoría de las pautas. |
| Liquid Glass | Transparencias visibles. GPUI permite pedir desenfoque con WindowBackgroundAppearance::Blurred. La sesión no anunció ext-background-effect ni KDE blur. | Probar desenfoque real, reflejos, refracción, legibilidad y reducción de transparencia. Un shader del cliente necesita acceso al contenido que va a refractar. Evaluar el efecto con el compositor. |
| Menú global | El panel GPUI reserva 36 px y el Dock 92 px mediante zwlr_layer_shell_v1 v4. Se probaron acciones de Notas en el panel. | No se anunció KDE AppMenu. GPUI conserva los menús propios en Linux. Hace falta asociar cada ventana externa con sus acciones exportadas. No inferirlas de su título. |
| Teclado y ratón | Entrada de texto al final, clics, menú contextual y Escape en la sesión remota. Atajos locales definidos con Alt o Super. | Faltan selección y edición completa, teclado español, equivalencia de Command y Option, aceleración, desplazamiento y cambio global entre aplicaciones. El navegador puede interceptar teclas. |
| Extensiones | Dos módulos Rust/Wasm incorporados al compilar. Se forzó un fallo del reloj, se pudo seguir usando lectura y se reactivó el reloj. La prueba de Cargo verificó entradas válidas, fallo y rechazo de un módulo desconocido. | El prototipo usa Wasmi 0.46 en procesos separados y destinos fijos. Comparar latencia y memoria con Wasmtime. Pendiente SDK dinámico, permisos revocables y protección frente a saturación. |

## Qué determinaría la arquitectura

- **GPUI sobre un compositor existente**. Menor mantenimiento de dispositivos y protocolos. Este prototipo depende de swaymsg y de layer-shell. Sustituir las llamadas a Sway por un adaptador comprobable si se necesita portabilidad. GPUI sigue antes de 1.0, por lo que hay que presupuestar actualizaciones.
- **GPUI y compositor propio con Smithay**. Más control sobre píxeles, foco y políticas de entrada. Añade responsabilidad por sincronización, salida, compatibilidad, seguridad y mantenimiento de protocolos. No resuelve acciones que una aplicación nunca publica.
- **Prueba que distingue las alternativas**. Mover dos ventanas con contenido cambiante detrás de una barra translúcida, comparar desenfoque y refracción con un efecto del compositor y medir latencia. En paralelo, cambiar entre dos documentos de la misma app y verificar que cada comando se dirige al correcto. Si un compositor existente admite ambos casos con una API mantenible, no hay motivo probado para implementar otro todavía.

No se han validado FreeBSD, una GPU integrada ni independencia completa de systemd. Los 75 Hz de la salida virtual no prueban 75 cuadros por segundo en el monitor.

## Referencias

- [GPUI en Linux y FreeBSD](https://gpui.rs/docs/platforms/linux/) y [código del ejemplo layer-shell](https://github.com/zed-industries/gpui/blob/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui/examples/layer_shell.rs).
- [Superficies de escritorio](https://wayland.app/protocols/wlr-layer-shell-unstable-v1), [efectos de fondo](https://wayland.app/protocols/ext-background-effect-v1) y [KDE AppMenu](https://wayland.app/protocols/kde-appmenu).
- [Materiales de Apple](https://developer.apple.com/design/human-interface-guidelines/materials) y [atajos de macOS](https://support.apple.com/es-mx/102650).

## Segunda prueba · Qué pertenece a Luma y qué se midió

La barra, el Dock y Notas son tres superficies del mismo proceso Rust. El menú de Notas lee el estado de esa aplicación. No consume menús de terceros. Sway sigue gestionando las ventanas. Swaybg presenta el fondo. WayVNC y websockify sirven para ver la pantalla virtual desde el Mac. La sesión que permanece abierta tiene Xwayland desactivado.

En una segunda sesión temporal con Xwayland habilitado y perfiles de prueba, el árbol de Sway confirmó ventanas xdg_shell de Brave, Inkscape y Editor de texto de GNOME. XCalc creó una ventana mediante Xwayland. Se lanzaron por comando. Se observó un aviso de credenciales y un error de portal al abrir Brave. No se respondieron solicitudes de credenciales. Solo se comprobó la creación de ventanas. La prueba externa desde el Dock sigue siendo la Calculadora de GNOME.

En esa segunda sesión se enviaron 2250 órdenes de movimiento de Notas durante 30 s. CPU sobre un núcleo del proceso Luma 0.067 %, Sway 3.232 % y fondo 0 % a la resolución de la muestra. La carga corresponde a trasladar una superficie estática. No se midió presentación ni latencia. La PSS con dos instancias simultáneas no es comparable con una instancia. [Método de medición](../../../experiments/gpui/measurements/README.md).

Tras cerrar la segunda sesión se midieron 60 segundos, sin cliente VNC al comienzo y al final. Medianas PSS por proceso y CPU sobre un núcleo en la salida virtual de desarrollo.

| Proceso | PSS MiB | CPU |
|---|---:|---:|
| Luma con Notas | 93.19 | 0.050 % |
| Sway | 43.24 | 0.000 % |
| Swaybg | 2.96 | 0.000 % |
| WayVNC | 27.47 | 0.000 % |
| websockify | 28.51 | 0.017 % |

Los tres primeros suman 139.39 MiB. El canal remoto añade 55.98 MiB en los dos procesos medidos. No incluye servicios y procesos auxiliares de la sesión ni el cliente del Mac. Un cero indica que no hubo incremento detectable en los contadores.
