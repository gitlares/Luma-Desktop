# Requisitos de Luma Desktop

El equipo mínimo de referencia es Magnolia. La configuración verificada el 31 de diciembre de 2026 incluye Ryzen 5 5500, 8 GB DDR4, Radeon RX 6500 XT de 4 GB y una pantalla de 1920 × 1080 a 75 Hz. La sesión de referencia usa Ubuntu 26.04.1 LTS con GNOME 50.1 sobre Wayland. La GPU dedicada anuncia Vulkan 1.4 mediante RADV. Queda por comprobar el rendimiento en una gráfica integrada.

GNOME debe permanecer disponible. Una futura sesión de Luma tendrá su propia entrada en el selector de sesiones.

## Seis requisitos del usuario y pruebas propuestas

1. **Compatibilidad Linux.** Priorizar las aplicaciones de Magnolia. Verificar inicio, foco, portapapeles, arrastre, diálogos, archivos, escalado y permisos de portales. Registrar Wayland o Xwayland por aplicación y conservar compatibilidad X11 mientras haya dependencias.
2. **Velocidad y consumo.** Superar a GNOME y KDE Plasma en memoria y CPU, con la mayor respuesta posible. Comparar sesiones completas por separado con el mismo sistema, pantalla, servicios equivalentes y cargas. Medir PSS, CPU, despertares y VRAM en reposo durante 60 s y en movimiento, latencia de entrada, cuadros perdidos y tiempos p50/p95/p99. Repetir al menos tres veces. A 75 Hz hay 13.33 ms por refresco. Confirmar RADV en cada prueba. Plasma no aparece instalado. La [primera comparación con GNOME](investigacion/04-compositor.md) cubre solo el compositor y la interfaz en salidas virtuales. Ganar a dos escritorios solo demuestra ventaja frente a esas versiones y cargas.
3. **Apple Human Interface Guidelines al 100 %.** Auditar cada pauta de macOS con evidencia, versión y estado. Distinguir componentes propios, decoración del sistema y controles internos de terceros. Registrar las brechas explícitamente. No declarar cumplimiento universal si una aplicación conserva conductas incompatibles.
4. **Liquid Glass completo.** Validar refracción, respuesta al movimiento, luces, contraste y legibilidad sobre fondos cambiantes en barra, dock, menús y controles propios. Probar también reducción de transparencia y movimiento. Medir con efectos completos y comprobar ausencia de repintados innecesarios en reposo.
5. **Menú global.** Verificar por ventana y documento, incluyendo cambios rápidos y cierre. Si faltan acciones exportadas, conservar acceso local y registrar cobertura incompleta. Nunca dirigir acciones a otra ventana.
6. **Teclado y mouse como macOS.** Probar posición de Command y Option en un teclado de PC, copiar y pegar, cerrar ventana frente a salir de la app, cambiar de aplicación y de ventana, selección de texto, aceleración, desplazamiento y clic secundario. Comprobar excepciones en terminales, juegos y escritorio remoto. El mapeo físico sigue pendiente.

## Primera comprobación de compatibilidad

Probar dos documentos de WPS Office, cambiar a Firefox y después a Archivos de GNOME. Verificar el foco, la disponibilidad de acciones y el comportamiento al cerrar una ventana según la [investigación del menú global](investigacion/01-menu-global.md). La presencia de una aplicación en el equipo no demuestra su compatibilidad con Luma.

## Preferencias confirmadas para la experiencia de Luma

- Base de pruebas Ubuntu 26.04.1 LTS en Magnolia. Objetivo de escribir en Rust el código propio del escritorio, incluidos compositor, interfaz y plugins. Las dependencias del sistema y las herramientas del laboratorio se evalúan aparte.
- Atajos de macOS por defecto. Mantener Command, Option y Control separados. Proponer un perfil de teclado por disposición física y excepciones justificadas para terminales, máquinas virtuales, juegos y escritorios remotos. No convertir ciegamente todo Command en Control.
- Personalización comparable en alcance a macOS. Priorizar ajustes cotidianos y valores iniciales coherentes. Antes de añadir un ajuste, identificar qué tarea permite completar y qué comportamiento predeterminado resuelve el caso habitual.
- La resolución y el tamaño lógico son independientes. Verificar texto, bordes, iconos, menús y coordenadas del puntero con escalado entero y fraccionario. Falta medir la salida física y el movimiento entre pantallas.
- Meta de rendimiento. Mantener menos consumo que GNOME y KDE a igual carga sin sacrificar la fluidez. No considerar cumplida la meta con un resultado de memoria aislado ni una prueba virtual.
- Usar una tipografía libre similar a San Francisco. Evaluar la legibilidad en español y la nitidez a distintas escalas. Inter 4.1 se usa de forma provisional.
