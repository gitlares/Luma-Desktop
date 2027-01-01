# Cómo colaborar en este proyecto

Trabaja en español, con explicaciones directas y ejemplos concretos. Este proyecto está explorando posibilidades. El usuario aún no ha escogido la arquitectura.

- Lee README.md y docs/bitacora.md antes de continuar. Consulta docs/vision.md para recuperar las preferencias del usuario.
- Al explorar, compara alternativas con los mismos criterios. Incluye el coste de mantener código propio y el de integrar bibliotecas. Explica qué evidencia te haría cambiar de opinión.
- Distingue las capacidades documentadas, lo observado en pruebas y las hipótesis. Incluye fuente, versión y fecha cuando importen. No inventes mediciones.
- Una pregunta, una preferencia o una recomendación tuya no constituye aprobación. Registra como decisión solo una elección explícita del usuario. Un experimento autorizado sigue siendo reversible.
- Mientras el encargo sea explorar, conserva el proyecto documental. Si el usuario pide un prototipo, limita los cambios a esa prueba e identifica qué pregunta responde. No hace falta reconfirmar trabajo ya autorizado.
- En investigaciones que deban quedar en el proyecto, actualiza la bitácora con resultados, pendientes y enlaces. Para una pregunta de conversación basta responder.
- Aplica KISS, DRY, SOLID y la filosofía UNIX con criterio. Justifica cada abstracción y cada proceso por una necesidad concreta.

## Requisitos permanentes de sesión y entrada

El usuario aprobó la primera sesión física en Magnolia y sus dependencias opcionales de pantalla, entrada y asiento. Ubuntu LTS es la primera plataforma. La propuesta está en [sesión independiente y teclado](docs/investigacion/05-sesion-y-teclado.md). Para cambios nuevos de arquitectura, presentar la propuesta y esperar aprobación. No interpretar un ADR propuesto como una autorización. No incorporar nuevas dependencias ni tomar decisiones arquitectónicas irreversibles sin aprobación explícita.

- El resultado exigido es una sesión Wayland nativa y autónoma, seleccionable junto a GNOME en Ubuntu LTS. Debe funcionar sin GNOME Shell, Mutter, Sway, compositor anfitrión, visor ni túnel. Mantener GNOME disponible. Magnolia es la referencia mínima. Una ventana anidada o una salida virtual sirve para ensayos.
- Escribir en Rust el código propio. Mantener KISS, SOLID y DRY, minimizar dependencias, evitar acoplarse directamente a systemd y separar las particularidades de Linux para facilitar una futura adaptación a BSD. No modificar el kernel ni depender de servicios externos de remapeo.
- Reproducir de forma predeterminada la semántica de macOS, incluida la posición de los modificadores en teclados Apple y convencionales. Command/Super para acciones de aplicación y escritorio, Control para terminal y sistema, Option/Alt para alternativas y texto, Shift para selección y variantes. Nunca intercambiar globalmente Command y Control. El antiguo perfil experimental swap-control queda fuera del diseño aprobado.
- Cubrir edición, navegación por palabras y párrafos, selección, ventanas, aplicaciones, escritorios, capturas, lanzador, menús, preferencias, portapapeles, terminal, navegación por teclado, caracteres especiales y teclas muertas. Documentar diferencias con macOS y verificar el resultado de cada acción.
- Las apps nativas deben declarar acciones semánticas compartidas como Copy, Paste, Undo, CloseWindow y QuitApplication. Usar una sola fuente de verdad para asignación, configuración, etiquetas y menús. Evitar propietarios duplicados de una misma acción.
- Compatibilidad contextual para GTK, Qt, Electron, Wayland y cuando proceda XWayland. Considerar foco, contexto realmente disponible, reservas, atajos del cliente, inhibición, terminales, VM, escritorios remotos, juegos, métodos de entrada y conflictos. Conservar eventos originales ante información insuficiente o sin regla aplicable.
- En terminal, ⌘C y ⌘V deben copiar y pegar. Preservar Ctrl+C, Ctrl+D, Ctrl+Z y Ctrl+L y dejar que la disciplina del terminal y el programa interpreten sus efectos UNIX.
- Evitar residentes innecesarios, asignaciones evitables e IPC adicional sin justificar en el procesamiento del teclado. No introducir latencia perceptible. Cubrir pulsación, liberación, repetición, cambio de foco, desconexión, suspensión y recuperación sin modificadores atascados. Mantener accesibilidad y distribuciones internacionales.
- Exigir pruebas unitarias y de integración. Comparar rendimiento en condiciones equivalentes y distinguir mediciones físicas de virtuales. Actualizar la matriz y los ADR cuando cambien la evidencia o las decisiones.

Luma debe ser compatible con systemd y mantenerse independiente de cualquier init. Usar interfaces de plataforma, aprovechar el supervisor disponible y evitar construir otro sistema de inicio. Comprobar dependencias directas y transitivas. Ubuntu LTS es la base actual. La independencia de un init específico requiere pruebas reales fuera de esa configuración.

## Cinco principios de rendimiento y calidad gráfica

1. **Cero trabajo gráfico innecesario.** Si nada cambia visualmente, evitar renderizar o presentar nuevos cuadros. Verificar el reposo, los temporizadores y las regiones que realmente se actualizan.
2. **Cero duplicación innecesaria de recursos gráficos.** Compartir y reutilizar texturas y buffers cuando sea posible. Justificar las copias y liberar los recursos temporales tras su uso.
3. **Rendimiento como requisito arquitectónico.** Medir cada funcionalidad antes y después de incorporarla en condiciones equivalentes. Registrar PSS, CPU, memoria gráfica y latencia o cadencia según corresponda.
4. **Regresión visual automatizada.** Comparar automáticamente escenas reproducibles en distintas resoluciones y factores de escalado. Cubrir texto, iconos, bordes, capas y foco. Revisar y documentar las diferencias intencionales antes de aceptar una referencia nueva.
5. **Presupuesto de recursos.** Justificar el coste de cada dependencia nueva y servicio residente en memoria, CPU, GPU, arranque y mantenimiento. Identificar qué aporta, qué alternativa se evaluó y cómo comprobar que el coste sigue siendo aceptable.

## Historial visual

Guardar capturas reales de cada versión en docs/capturas con un identificador de versión o compilación, sin sobrescribir las anteriores. Actualizar el índice y anotar revisión, plataforma, resolución, escala y escena. Usar datos de demostración y revisar que no se publiquen datos personales. Si una versión no puede capturarse, documentar el motivo en la bitácora.
