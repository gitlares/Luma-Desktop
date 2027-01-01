# ADR 003 · Traducción contextual de atajos externos

**Estado propuesto, pendiente de aprobación** · 31 de diciembre de 2026

## Contexto

El teclado Wayland entrega teclas y modificadores a la superficie enfocada. El escritorio no recibe un inventario universal de comandos, selección o campos activos. Una aplicación puede incluir una terminal y un editor en la misma superficie.

## Alternativas

| Estrategia | Compatibilidad y rendimiento | Decisión propuesta |
|---|---|---|
| Intercambiar Super y Control en todo el sistema | Barato, destruye la distinción entre copiar e interrumpir | Descartada por requisito |
| Servicio externo que observe y reinyecte | Otro residente, posible pérdida del foco y más privilegios | Descartada por requisito |
| Acción o acelerador nativo verificado | Conoce la semántica y mantiene el flujo normal de teclas | Primera opción |
| Traducción local acotada en el compositor | Posible para ciertos clientes. Compleja con modificadores ya entregados, repetición e IME | Experimento separado, desactivado hasta demostrar fidelidad |
| Entrega original | Preserva las reglas de la aplicación, con posibles diferencias de atajos | Comportamiento ante incertidumbre |

## Recomendación

Preferir integración con la aplicación. Una regla candidata necesita destino, versión y contexto que puedan verificarse, precondiciones, resultado observable, conflictos, política de repetición y forma de desactivarla. Ninguna coincidencia genérica por toolkit, título o app_id basta para sintetizar eventos. Resolver contra información disponible antes de la primera pulsación. No probar primero una acción y luego entregar la tecla si se desconoce si se ejecutó.

## Consecuencias y revisión

Si el cliente ya vio Super presionado, enviar C bajo una máscara artificial de Control puede producir dos acciones o dejar estado incoherente. Diferir Super mientras se espera otra tecla también altera su uso aislado y con el mouse. Rechazar la traducción si no se preservan orden, foco y balance, incluso cuando ello reduzca cobertura. No interceptar texto para adivinar el contexto. [Matriz y pruebas](../investigacion/05-sesion-y-teclado.md#matriz-de-compatibilidad).
