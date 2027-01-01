# ADR 001 · Sesión independiente y acceso al hardware

**Aprobado para el primer ensayo físico en Magnolia** · 31 de diciembre de 2026

## Contexto

El usuario exige una sesión completa. El prototipo ya gestiona clientes Wayland en una pantalla virtual. Su visor solo muestra píxeles dentro de otro escritorio. Ubuntu usa GDM y ya tiene una sesión Ubuntu que debe conservarse.

## Alternativas

| Alternativa | Control y compatibilidad | Coste y motivo para reconsiderar |
|---|---|---|
| Anidar en GNOME o Sway | Sirve para probar clientes y aislar fallos. El anfitrión conserva entrada y presentación | Bajo. Mantener como referencia de laboratorio |
| Compositor Luma sobre módulos Smithay | Luma posee foco, ventanas y presentación. Incluye abstracciones para DRM, entrada y sesiones | Medio. Luma mantiene la política, el ciclo de sesión y la recuperación. Revisar si el soporte de hardware o las mediciones son insuficientes |
| Construir desde wayland-server y las API de dispositivos | Control fino de cada subsistema | Alto. Solo justificar con una limitación reproducible que no pueda resolverse en Smithay |

## Recomendación

Probar la segunda opción. El selector solo inicia la sesión. El compositor y la interfaz GPUI son procesos separados para que un fallo del panel permita conservar los clientes. Evaluar supervisión con el mecanismo de sesión disponible, sin añadir un tercer proceso de entrada. Probar recuperación del panel y salida limpia antes de habilitar la entrada en GDM.

Separar acceso autorizado a dispositivos, salida y eventos del núcleo de acciones. Evaluar libseat con un proveedor disponible en Ubuntu y la alternativa seatd para BSD. Un proveedor de sesión puede depender de logind. Medir dependencias transitivas y comprobar el funcionamiento sin enlace directo a systemd. No confundir portabilidad del gestor de asiento con portabilidad del renderizador o GPUI.

## Consecuencias y revisión

Se requieren permisos de sesión, hotplug, cambio de consola, suspensión, bloqueo y pruebas de fallos. No se acepta ejecutar el compositor como root, forzar ACL permanentes ni acceder a dispositivos desde otra sesión. Ante un fallo de arranque hay que recuperar el selector sin alterar la entrada Ubuntu. Evaluar por separado los módulos opcionales y paquetes nativos antes de aprobarlos. [Criterios de salida](../investigacion/05-sesion-y-teclado.md#plan-incremental).
