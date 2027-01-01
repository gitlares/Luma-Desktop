# Bitácora

## 31 de diciembre de 2026 · Exploración inicial

Se reunieron las preferencias y las dudas de la conversación. El usuario aclaró que seguimos explorando. Quedan abiertas la elección de tecnologías, la arquitectura y la identidad del proyecto.

**Decisiones aprobadas** — Ninguna.

**Pruebas realizadas** — Ninguna. El proyecto contiene únicamente documentación.

**Siguiente pregunta sugerida** — ¿Qué parte de la experiencia de menú global exige controlar el compositor? Véase [Investigación 01](investigacion/01-menu-global.md).

## Formato para futuras entradas

Fecha y pregunta · alternativas · evidencia y fuentes · qué falta comprobar · recomendación provisional · decisión explícita si la hay · siguiente pregunta.

## 31 de diciembre de 2026 · Equipo mínimo y requisitos

El usuario definió Magnolia como equipo de trabajo y referencia mínima para un escritorio destinado a quienes vienen de macOS. Se registraron los [seis requisitos, equipo mínimo y pruebas propuestas](requisitos.md). Se verificaron hardware, sesión y dispositivos Vulkan por SSH. Quedan pendientes las pruebas de aplicaciones, menú y rendimiento frente a GNOME y KDE Plasma. La arquitectura sigue abierta.

## 31 de diciembre de 2026 · Luma Desktop

El usuario eligió el nombre **Luma Desktop** y pidió conservar GNOME. La primera demostración propuesta consiste en abrir una aplicación real dentro de una sesión anidada. Sigue pendiente decidir cómo construir esa prueba y evaluar el menú global. No se ha implementado ningún prototipo.

## 31 de diciembre de 2026 · Extensiones y atajos

Se incorpora el requisito de ampliar menús, barras y otras funciones mediante plugins, respetando las convenciones de macOS. [Experimento y criterios](investigacion/02-extensiones.md). En Magnolia pasaron cuatro pruebas automatizadas de los dos módulos Rust/Wasm, permisos, límites y fallos. En GTK 4 bajo Xvfb se verificaron el fallo del reloj, la edición y lectura posteriores, minimizar con Alt+M, restaurar desde el Dock, reactivar el reloj, ampliar con el botón verde y volver con Escape. Se comprobó la interacción remota mediante Broadway. Sin cambios a GDM ni a la sesión de GNOME. Falta evaluar coste, atajos físicos y aplicaciones externas en Wayland. El prototipo no fija el lenguaje del shell ni el compositor.

## 31 de diciembre de 2026 · GPUI en Magnolia

El usuario pidió verificar GPUI y ver un prototipo en Rust. Se probaron dos superficies layer-shell, una ventana propia, los dos módulos Rust/Wasm y la Calculadora externa en una salida Wayland aislada. La GPU de GPUI fue la Radeon mediante RADV. El [informe](investigacion/03-gpui.md) incluye resultados, límites y la siguiente comparación. La [prueba anterior con GTK](../../experiments/extensions/README.md) se conserva separada. No se ha decidido el compositor definitivo.

## 31 de diciembre de 2026 · Alcance del prototipo

El usuario pidió aclarar qué partes son propias. El [desglose de procesos y compatibilidad](investigacion/03-gpui.md) distingue panel, Dock y Notas de Sway, aplicaciones externas y transmisión. Se midieron 60 segundos con una instancia y 30 segundos de movimiento en una sesión temporal. Se cerró solo la sesión temporal. Falta probar el mismo shell con un compositor propio antes de atribuir ventajas de rendimiento.

## 31 de diciembre de 2026 · Compositor propio y rendimiento

Se autorizó probar un compositor Rust y compararlo con GNOME. El usuario pidió atajos de macOS por defecto, personalización acotada y tipografía similar a San Francisco. La [prueba con Smithay y GPUI](investigacion/04-compositor.md) abrió la Calculadora en Magnolia. En tres rondas virtuales bajaron la PSS en reposo y la CPU con animación frente a GNOME Shell. Subieron la VRAM declarada y el intervalo p95. Se comprobaron tres perfiles de teclado virtual y escalas del 100 al 200 %. [Inter y los sonidos](vision.md) siguen en evaluación. Falta medir la sesión física, el teclado real, las aplicaciones habituales y Plasma. GNOME permanece disponible.

## 31 de diciembre de 2026 · Sesión independiente, icono y arquitectura de entrada

Se mostró una instancia virtual a pantalla completa en GNOME y se cerró el visor temporal. GNOME Shell físico tuvo una mediana de 150.53 MiB PSS en tres rondas. Falta el equivalente físico de Luma. El ensayo directo previo a la instrucción de pausa no compiló y se apartó, sin activarlo ni alterar GDM. Se restauraron los manifiestos originales y pasó la prueba existente del compositor. El [icono original y sus variantes](../../assets/brand/README.md) se guardaron en el proyecto. La barra local referencia la variante simbólica, aún sin desplegar en la sesión activa.

El usuario exige una sesión completa independiente de cualquier init, acciones semánticas, integración contextual sin intercambiar Command y Control y revisión antes de implementar. Se actualizaron [las instrucciones permanentes](../../AGENTS.md). La [propuesta 05](investigacion/05-sesion-y-teclado.md) y sus tres ADR están pendientes de aprobación. La prioridad es validar primero una salida física autónoma y su retorno seguro.

## 31 de diciembre de 2026 · Primera salida HDMI de Luma

El usuario aprobó la primera sesión física con módulos opcionales e indicó Ubuntu LTS como primera plataforma. La [prueba en Magnolia](investigacion/06-magnolia-hdmi.md) verificó entrada física, presentación directa a 75 Hz, GPUI en la Radeon y apertura de Calculadora. GNOME quedó en otra consola. Se retiró el intercambio global Command/Control. Se probaron las dos compilaciones y la entrega al cliente Wayland. El nuevo fondo redujo PSS y VRAM declarada en el laboratorio con imágenes idénticas. Queda pendiente repetirlo sobre HDMI y probar recuperación, bloqueo e inicio independiente del init.

## 31 de diciembre de 2026 · Presentación pública del proyecto

Se prepararon el README, la guía de contribución y el [historial de capturas](../screenshots/README.md). Se incorporaron los cinco principios de rendimiento y calidad visual y el requisito de guardar capturas por versión. El código sigue en fase experimental y la licencia general queda por definir.
