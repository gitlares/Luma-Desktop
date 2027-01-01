# ADR 002 · Un significado por acción y un propietario por evento

**Estado propuesto, pendiente de aprobación** · 31 de diciembre de 2026

## Contexto

El compositor y Notas duplican algunos atajos y el menú escribe etiquetas manualmente. El prototipo intercepta ⌘W y ⌘Q sin saber si la aplicación tiene pestañas, documentos sin guardar o procesos adicionales.

## Alternativas

| Alternativa | Ventaja | Coste o límite |
|---|---|---|
| Asignar todas las combinaciones en el compositor | Una tabla | No conoce pestañas, selección, historial ni estado de edición |
| Dejar toda la lógica a cada aplicación | Contexto local preciso | Duplicación de menús y atajos, sin control común del escritorio |
| Catálogo Rust compartido y resolución por ámbito | Coherencia y ejecución donde existe contexto | Requiere acordar contratos, prioridades, pruebas y adaptación de cada aplicación propia |

## Recomendación

Evaluar el catálogo compartido. El asiento resuelve modificadores. El compositor conserva los comandos del escritorio. La aplicación recibe la combinación original y resuelve sus acciones locales. La barra consulta los descriptores publicados al cambiar el foco o el estado. Un clic invoca una sola acción de la generación vigente. Descartar respuestas tardías tras cambiar de ventana. No enviar eventos de teclado a plugins ni consultar el menú por cada tecla.

El perfil Apple mantiene las posiciones nativas. En PC ensayar Alt izquierdo como Command y Super izquierdo como Option, con Control intacto y AltGr disponible. Validar teclados mezclados. El perfil histórico swap-control contradice el requisito y se propone retirarlo tras la aprobación.

## Consecuencias y revisión

El catálogo no exige un proceso o protocolo nuevo en la primera fase. Si una acción requiere coordinación entre procesos, documentar su motivo, alcance, latencia y fallo. Revisar con dos documentos, menús abiertos, cambio de foco entre pulsación y liberación y configuración remapeada. Una acción duplicada o una etiqueta desactualizada bloquean el avance.
