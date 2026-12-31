# Luma Desktop

Un entorno de escritorio Linux para quienes vienen de macOS. Queremos que cambiar de aplicación, encontrar un comando y trabajar con varias ventanas resulte familiar desde el primer día.

**Estado actual** · Exploración y diseño. Todavía no hay una sesión instalable. La arquitectura, el lenguaje y el renderizador siguen abiertos.

## Primera demostración propuesta

Abrir una aplicación Linux real desde el dock de Luma, moverla, cambiar el foco con el teclado y cerrarla. La primera prueba se ejecutaría en una ventana dentro de GNOME. Después se evaluaría una sesión Wayland independiente seleccionable desde GDM, conservando Ubuntu como opción.

La prueba anidada permitirá evaluar la interacción. Para comparar consumo y fluidez con GNOME y KDE Plasma habrá que medir sesiones independientes.

## Documentación

- [Visión](docs/vision.md) recoge las preferencias y las preguntas técnicas abiertas.
- [Requisitos y equipo mínimo](docs/requisitos.md) define qué debe cumplir Luma y cómo comprobarlo.
- [Investigación del menú global](docs/investigacion/01-menu-global.md) compara alternativas para gestionar ventanas y acciones.
- [Bitácora](docs/bitacora.md) registra decisiones, evidencia y pendientes.
- [Guía de colaboración](AGENTS.md) explica cómo documentar las propuestas y pruebas.
