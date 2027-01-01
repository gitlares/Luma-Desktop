# Magnolia · primera sesión física y rendimiento

31 de diciembre de 2026 · Ubuntu 26.04.1 LTS · Ryzen 5 5500 · RX 6500 XT · 8 GB · 1920 × 1080 a 75 Hz.

## Qué se comprobó

La sesión Wayland de Luma se inició en una consola propia. Se verificó el modo activo del controlador, los eventos de presentación en HDMI, los dispositivos de entrada, RADV para GPUI y la apertura de Calculadora. GNOME permaneció en otra consola. El visor y la sesión anidada no participaron en la presentación física. [Código del backend](../../../experiments/compositor/src/monitor.rs) y [lanzador de laboratorio](../../../experiments/compositor/standalone.sh).

La sesión de pruebas utiliza un perfil temporal, un solo monitor y el perfil PC. Alt izquierdo funciona como Command, Control queda separado. El primer binario usó renderD128 y consultó el nodo primario mediante EGL. El código posterior permite elegir el nodo de renderizado, se recompiló y se probó virtualmente sin sustituir el proceso que estaba usando el usuario. Se detectaron errores de activación de portales GTK. Se preparó la propagación del entorno de pantalla al bus privado para otro arranque. Falta confirmarla en hardware.

## Mediciones físicas

[Muestras](../../../experiments/compositor/measurements/hdmi/) del [muestreador](../../../experiments/gpui/measurements/sample.py). Medianas de tres períodos de 60 s de reposo. CPU expresada como porcentaje de un núcleo. Cada proceso aporta su mediana de memoria por ronda. En Luma se excluyó la primera ronda del cálculo de reposo porque hubo interacción.

| Procesos | PSS, MiB | CPU | VRAM declarada, MiB |
|---|---:|---:|---:|
| GNOME Shell con Mutter | 150.53 | 0.083 % | 169.58 |
| Luma Compositor y GPUI | 101.57 | 0.033 % | 215.80 |

Luma utilizó 48.96 MiB menos de PSS y declaró 46.22 MiB más de VRAM. Los buffers DRM compartidos pueden figurar en ambos procesos. El muestreo de CPU tiene poca precisión a estos niveles. Las tres ventanas de reposo de Luma registraron dos presentaciones por minuto cada una. La primera ronda interactiva registró 1 676 presentaciones y 2.75 % de un núcleo, sin carga equivalente medida en GNOME.

La PSS combinada de Luma en reposo varió entre 91.18 y 101.63 MiB. En una lectura puntual del grupo de la sesión, 91.18 MiB correspondieron al compositor y a GPUI y otros 11.45 MiB a procesos auxiliares. Es una lectura distinta de las medianas. La PSS reparte páginas compartidas. Durante parte del ensayo coexistieron otros laboratorios de Luma, compilaciones y GNOME. La sesión de GNOME llevaba varias horas activa y tiene mayor cobertura funcional. No se midió todo el sistema ni se comparó con Plasma.

## Teclado

[Ensayo aislado](../../../experiments/compositor/latency.py) con salida virtual y weston-eventdemo. En cada perfil se midieron 300 pulsaciones de C, 300 con Command ya pulsado y 300 con Control ya pulsado. La medición comprende la entrega por socket de prueba, procesamiento del compositor, recepción Wayland y observación del registro por el medidor. P95 entre 0.1643 y 0.4435 ms según combinación. Máximo de 0.5141 ms en 1 800 muestras. No mide el tiempo físico hasta que el monitor muestra una respuesta. No se registraron las pulsaciones del usuario.

## Componentes y calidad visual

En una salida virtual separada a 1080p se repitieron tres arranques por variante, dos segundos de estabilización y tres de muestra en cada uno. Son ensayos de atribución, no una medida de toda la sesión ni del consumo a largo plazo. [Datos por componente](../../../experiments/compositor/measurements/hdmi/parts.txt).

| Configuración | PSS mediana, MiB | VRAM declarada, MiB |
|---|---:|---:|
| Panel y Dock sobre color plano | 65.72 | 47.53 |
| Añadiendo la ventana de fondo GPUI | 83.91 | 167.44 |
| Añadiendo además Notas | 86.57 | 185.09 |

El cambio principal fue la superficie de pantalla completa. Se probó subir una sola textura de fondo al compositor y liberar los bytes de preparación. Se conserva la imagen fuente renderizada a resolución física y se compone detrás del resto de ventanas. El paso por una utilidad de conversión solo ocurre al arrancar. No se agregó ningún servicio residente. En la prueba de fidelidad a 100 %, 125 % y 150 %, el fondo aislado coincidió con la imagen fuente y la composición final coincidió con la anterior en los 8 294 400 componentes RGBA por imagen. En [el registro](../../../experiments/compositor/measurements/hdmi/verify-bg.txt), el segundo valor de cada serie compara el escritorio con ventanas contra el fondo vacío. La comparación relevante entre escritorios es «different components RGBA vs old».

En la [comparación alternada](../../../experiments/compositor/measurements/hdmi/compare.txt) sin captura simultánea, con Notas abierta en ambos casos, la mediana de tres arranques por variante pasó de 86.48 a 67.88 MiB PSS y de 185.09 a 89.64 MiB de VRAM declarada. El ahorro del 21.5 % y 51.6 % respectivamente solo está comprobado en esas salidas virtuales. Repetir la prueba física en el próximo arranque sin interrumpir la sesión activa.

Las capturas iguales demuestran ausencia de degradación en ese contenido. Para mejorar legibilidad, preparar una lámina de control con texto de 11 a 18 puntos lógicos, acentos españoles, texto pequeño en negrita, caracteres combinados, iconos de líneas finas, una foto y degradados. Medir en la salida física que la escala se aplique una vez, comprobar bordes a píxel real y contraste, y comparar [tamaños ópticos de Inter](https://rsms.me/inter/) con las pautas de [tipografía](https://developer.apple.com/design/human-interface-guidelines/typography) e [imágenes](https://developer.apple.com/design/human-interface-guidelines/images) de Apple. Verificar la resolución de los buffers de cada cliente usando [fractional-scale](https://wayland.app/protocols/fractional-scale-v1). El compositor no puede recuperar detalle ausente en el contenido que recibe.

## Sesión e independencia del sistema de inicio

Se usaron las herramientas del Ubuntu anfitrión para abrir una consola temporal y recuperar GNOME al salir. El compositor recibe acceso a dispositivos por libseat. readelf confirmó que el binario del compositor no enlaza directamente libsystemd y que el paquete actual de libseat sí lo hace. Se empleó logind. [libseat](https://github.com/kennylevinsen/seatd) permite otros proveedores, pero el funcionamiento con seatd y sin systemd está pendiente.

Ahora el panel y el Dock comparten proceso. El lanzador termina el laboratorio al salir la interfaz o el compositor. Ante pérdida del asiento, la sesión de prueba se cierra. Los errores salen por stderr. Aún no hay supervisor de recuperación, bloqueo ni entrada persistente en GDM. Como siguiente hito se propone separar la vida de los documentos de la interfaz, permitir que el supervisor disponible recupere el panel sin cerrar las aplicaciones, y validar desbloqueo y cierre en una sesión de prueba. Evitar reimplementar el init. Usar XDG para rutas, D-Bus solo donde aporte interoperabilidad y adaptadores de plataforma para energía, permisos y descubrimiento. Una prueba de pérdida de acceso debe confirmar que la sesión inactiva deja de leer teclado y mouse.
