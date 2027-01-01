# Luma frente a GNOME en Magnolia

31 de diciembre de 2026 · Ubuntu 26.04.1 LTS · Linux 7.0.0-56-generic · Ryzen 5 5500 · 8 GB · Radeon RX 6500 XT · Mesa 26.2.4.

## Qué funciona

El [compositor de Luma](../../../experiments/compositor/README.md) usa Rust y Smithay 0.7.1. Controla Wayland, las ventanas y los atajos del escritorio. El proceso GPUI 0.3.0 dibuja la interfaz y aloja Notas. Comprobamos RADV en GPUI y el nodo renderD128 en el compositor EGL/GLES. Desde el Dock abrimos la Calculadora de GNOME sobre nuestra salida sin Sway. Se conservó GNOME. La demostración inicial sobre Sway sigue disponible como referencia.

## Resultado provisional

Mediana de tres rondas por fase, 1280 × 800 a 75 Hz, escala 100 %, sin visor. La CPU se expresa en porcentaje de un núcleo. La PSS es la memoria residente que atribuye a cada proceso su parte proporcional de las páginas compartidas.

| Medida | GNOME Shell 50.1 con Mutter | Luma Compositor + GPUI |
|---|---:|---:|
| PSS en reposo, MiB | 117.71 | 102.83 |
| CPU en reposo | 0.100 % | 0.017 % |
| PSS con animación, MiB | 118.05 | 102.80 |
| CPU con animación | 5.231 % | 3.699 % |
| VRAM declarada en reposo, MiB | 66.42 | 99.12 |
| VRAM declarada con animación, MiB | 66.42 | 101.12 |
| Avisos de cuadro por segundo | 75 | 75 |
| Intervalo p50, ms | 13.331 | 13.336 |
| Intervalo p95, ms | 13.437 | 13.553 |

Luma consumió un 12.6 % menos de PSS en reposo y un 29.3 % menos de CPU con la animación. La VRAM declarada fue mayor y el p95 empeoró 0.116 ms. Cada ronda produjo 2 250 avisos en 30 s. Estos avisos permiten al cliente producir el siguiente cuadro. No miden presentación en pantalla ni latencia de entrada.

## Método y límites

- GNOME se inició con un perfil temporal y un bus D-Bus independiente mediante `gnome-shell --headless --no-x11 --virtual-monitor 1280x800@75 --wayland-display=wayland-bench`. Se comprobó que la vista de actividades estaba cerrada. Luma se ejecutó en release, con el panel, el fondo y el Dock, usando `--shell-only` para excluir Notas.
- Se abrió la misma Calculadora con GDK_BACKEND=wayland y GSK_RENDERER=gl en ambos entornos. Se descartó una prueba previa en la que el cliente de Luma no usaba la GPU. Se habilitó la información de formatos y dispositivo de DMA-BUF v4 y se verificó el uso de VRAM de la Calculadora en ambos.
- Tres rondas de 60 s con la Calculadora quieta y tres de 30 s añadiendo weston-simple-shm de 250 × 250 píxeles. El [muestreador](../../../experiments/gpui/measurements/sample.py) consulta /proc cada segundo. Se suman las medianas por proceso para la memoria y el consumo de CPU por ronda, incluidos hijos ya recogidos. Se excluyen los clientes comunes y servicios auxiliares del total. La VRAM de fdinfo elimina duplicados por cliente DRM dentro de cada proceso, pero los buffers compartidos entre procesos pueden contarse dos veces.
- Las [muestras](../../../experiments/compositor/results/) conservan las lecturas por proceso de cada ronda. intervals.txt contiene ronda, avisos, frecuencia, p50 y p95 en milisegundos, calculados del registro WAYLAND_DEBUG del cliente. Las ventanas de tiempo de los avisos empiezan tres segundos después del primer evento, de modo que pueden diferir ligeramente de las de CPU.
- El perfil de GNOME ofrece más funciones. Había otros procesos, incluida la sesión física y compilaciones puntuales en segundo plano. La carga térmica no se controló. El intervalo de los contadores de CPU limita la precisión en reposo. Se midió antes de completar el visor opcional y ajustes de entrada y edición. La sesión transmitida tiene un coste adicional.
- Para repetir en cada sesión aislada, ejecutar [measure.sh](../../../experiments/compositor/measure.sh) con los PID del escritorio en el bus y entorno Wayland correspondientes. Para revisar las medianas guardadas desde experiments/compositor ejecutar `python3 summarize.py results/gnome results/luma`.

## Teclado y pantallas

Los [atajos de referencia](https://support.apple.com/es-mx/102650) se reparten entre el compositor y la aplicación. El perfil de teclado XKB cambia los modificadores en la sesión de Luma. El significado de una orden dentro de un cliente depende de ese cliente. Por ejemplo, conservar Ctrl+C para interrumpir en una terminal requiere distinguirlo de copiar con ⌘C. Falta definir el tratamiento de [aplicaciones que solicitan recibir atajos](https://wayland.app/protocols/keyboard-shortcuts-inhibit-unstable-v1).

| Salida virtual | Escala | Perfil | Observado |
|---|---:|---|---|
| 1280 × 800 | 100 % | mac | Notas y apertura de Calculadora desde el Dock |
| 1920 × 1080 | 125 % | pc | Minimizar y restaurar con Alt izquierdo como Command |
| 1920 × 1080 | 150 % | mac | Minimizar, restaurar, pantalla completa, Escape, crear nota, escribir y cerrar |
| 2560 × 1440 | 200 % | swap-control | Control actúa como Command al minimizar y restaurar |

En las tres pruebas de atajos por entrada virtual, las muestras de píxeles volvieron a coincidir al restaurar. Se anuncia la [escala fraccionaria](https://wayland.app/protocols/fractional-scale-v1) junto con wp_viewporter. El cliente decide cómo dibujar. Las pruebas no certifican nitidez, teclados físicos, Xwayland, cambios en caliente ni varias pantallas.

## Qué justificaría continuar

Smithay reduce el trabajo de implementar los protocolos. Luma asume la política de ventanas y el mantenimiento de entrada, presentación, sincronización y compatibilidad que antes resolvía Sway. Conservar el prototipo mientras se mide una sesión física independiente en GDM a 1080p y 75 Hz. Comparar sesiones completas con las mismas aplicaciones, efectos, carga y servicios. Investigar la VRAM compartida y los intervalos de cuadro antes de optimizar. Si la ventaja desaparece o hay regresiones de compatibilidad, repetir la misma carga con el shell sobre Sway para aislar el coste de cada componente. Falta comparar con Plasma y validar menú global de terceros, efectos y accesibilidad.
