# Sesión independiente de Luma y arquitectura de teclado

**Propuesta del 31 de diciembre de 2026.** Estado inicial al redactar. Posteriormente se aprobó la primera fase física y sus dependencias opcionales. Véase el [resultado físico](06-magnolia-hdmi.md).

El resultado visible será elegir Luma Desktop junto a Ubuntu, iniciar una sesión Wayland propia en Magnolia y abrir aplicaciones desde el Dock. Luma debe manejar el HDMI de 1920 × 1080 a 75 Hz, el teclado Logitech y el mouse. El navegador, la conexión SSH y el Mac se podrán cerrar. Un segundo inicio desde consola permitirá comprobar que el escritorio tampoco necesita GDM. Conservar GNOME como alternativa. Ninguna fase exige cambiar el escritorio predeterminado.

## Qué existe hoy

| Inspección | Evidencia y límites |
|---|---|
| [Compositor](../../../experiments/compositor/src/main.rs) | Rust, Smithay 0.7.1, wayland-server 0.31.14 y xkbcommon 0.8.0 en Cargo.lock. Un asiento con mapa XKB común y salida virtual EGL. Usa renderD128, no controla directamente el monitor. El grab de ventanas emergentes está vacío |
| [Teclado](../../../experiments/compositor/src/input.rs) | App::key recibe códigos del visor, usa KeyboardHandle::input y guarda las teclas consumidas en un vector. El filtro compara el símbolo modificado. No diferencia teclados físicos. same_app exige la misma conexión y app_id, insuficiente para algunas aplicaciones multiproceso |
| [Visor](../../../experiments/compositor/src/preview.rs) | Convierte un subconjunto de teclas de distribución estadounidense y comunica eventos por socket. No representa la experiencia física. Debe quedar fuera de una sesión normal |
| [Foco y selección](../../../experiments/compositor/src/delegates.rs) | El cambio de foco actualiza el cliente del portapapeles. Esto no equivale a conocer qué texto está seleccionado ni cuál es el campo activo |
| [Interfaz](../../../experiments/gpui/src/main.rs) | GPUI 0.3.0. Notes::key maneja edición limitada. Menú y código repiten combinaciones. ⌘M, ⌘W y ⌃⌘F tienen rutas en la interfaz y el compositor. El cliente Wayland de GPUI ya procesa RepeatInfo y Compose. El editor de prueba no acredita soporte integral de IME |
| Magnolia | Ubuntu 26.04.1 LTS, Radeon RX 6500 XT, libinput 1.31.1, libxkbcommon 1.13.1. GDM ofrece Ubuntu mediante /usr/share/wayland-sessions/ubuntu.desktop. No hay sesión Luma instalada. Un visor temporal funcionó a pantalla completa sobre GNOME y se cerró. El ensayo de acceso físico no llegó a compilar y se apartó |
| Rendimiento | GNOME Shell 50.1 en la pantalla física, tres muestras de 60 s, PSS de 150.48, 150.55 y 150.53 MiB. Mediana de CPU de 0.083 % de un núcleo. Actividad de fondo sin controlar. Solo referencia. El [ensayo virtual](04-compositor.md) es distinto. No hay cifra física de Luma ni medición de Plasma |

## Arquitectura propuesta

**Principio UNIX.** Un programa de sesión inicia o supervisa componentes y termina al cerrar sesión. Puede ser una función del lanzador existente. El compositor posee ventanas, foco, dispositivos y presentación. La interfaz GPUI posee panel, Dock, lanzador, notificaciones y ajustes. Las aplicaciones poseen documentos y edición. Una biblioteca Rust de acciones evita daemon, RPC y tablas duplicadas de teclado. Mantener los componentes como módulos mientras no se justifique un proceso aparte por permisos, aislamiento o ciclo de vida.

| Módulo lógico | Responsabilidad y frontera |
|---|---|
| Sesión | Un punto de entrada ejecutable desde un selector compatible o consola. Directorio privado de ejecución, bus de sesión disponible o inicio independiente, gestión de hijos y señales POSIX. Sin unidades, llamadas a systemctl/loginctl ni nombres de servicios obligatorios. No iniciar un segundo bus si la sesión ya tiene uno válido |
| Asiento y salidas | Acceso autorizado y revocable a dispositivos. Enumerar la GPU, el conector y modos soportados. [DRM/KMS](https://docs.kernel.org/gpu/drm-kms.html) presenta cuadros en Linux y GBM facilita buffers. Renderizar en la Radeon mediante DMA-BUF. Reaccionar a cambios de monitor y a pérdida del asiento. No fijar card1 como contrato |
| Entrada | [libinput](https://wayland.freedesktop.org/libinput/doc/latest/what-is-libinput.html) entrega eventos físicos. [libxkbcommon](https://xkbcommon.org/doc/current/group__state.html) resuelve distribución, grupo, niveles, modificadores consumidos, bloqueados y latentes. Separar la identidad física de la tecla, el símbolo y la inserción de texto |
| Política del compositor | [Smithay](https://smithay.github.io/smithay/smithay/backend/index.html) es una biblioteca Rust. Su [KeyboardHandle](https://smithay.github.io/smithay/smithay/input/keyboard/struct.KeyboardHandle.html) ya permite filtrar en el proceso y entregar al foco. Luma decide las reservas y el comportamiento. Ninguna llamada a plugins, D-Bus o disco para resolver una tecla |
| Aplicación y catálogo | Descriptores comunes en Rust. [GPUI](https://gpui.rs/) conecta las acciones a comandos, menús y controles. Un adaptador por plataforma traduce descriptores, sin acoplar el catálogo a GPUI o Linux |
| Integración | Portales, permisos, audio, red, energía, bloqueo, accesibilidad, selección y arrastre son capacidades separadas. Reutilizar servicios de sesión existentes cuando sean independientes del escritorio. Distinguir el contrato D-Bus de una implementación particular de inicio |

**Independencia del init.** Evaluar [libseat](https://github.com/kennylevinsen/seatd) como adaptador de acceso a dispositivos. Probar un proveedor seatd sin logind y un proveedor ya disponible en Ubuntu. seatd gestiona permisos del asiento, no remapea el teclado. Auditar Cargo, bibliotecas enlazadas, servicios realmente usados y arranque sin systemd como PID 1. Comprobar también descubrimiento de dispositivos sin depender de systemd-udevd. No declarar independencia por compilar en Ubuntu. BSD necesita evaluar por separado entrada, enumeración, DRM, GPUI y permisos. El catálogo y las reglas no deben importar tipos de Linux.

**Por aprobar antes de compilar la ruta física.** Evaluar las funciones opcionales de Smithay para GBM, libinput, sesión y descubrimiento, las bibliotecas nativas que requieran y sus dependencias transitivas. Preferir sus adaptadores cuando cubran el caso y evitar dos rutas al mismo dispositivo. No instalar un daemon, modificar GDM ni añadir un paquete al sistema como efecto secundario de aprobar una biblioteca.

## Contrato de teclado

1. Normalizar una sola vez por dispositivo antes de agregar por asiento. Apple conserva ⌘, ⌥, ⌃ y ⇧. En PC, Alt izquierdo junto al espacio equivale a ⌘, Super izquierdo a ⌥, Control a ⌃ y AltGr conserva su nivel. Mantener el lado derecho según hardware y mapa, con una corrección manual sencilla si se identifica mal. Dos teclados simultáneos no deben obligar a cambiar el perfil global.
2. Actualizar el estado físico y el estado lógico de XKB en orden. Mantener contadores por tecla lógica para dos dispositivos. El backend entrega códigos físicos y el adaptador aplica la conversión a XKB una sola vez. No confundir el código de Wayland con un carácter. Probar símbolos consumidos por Shift o AltGr y no deducir atajos a partir del texto resultante.
3. En bloqueo entregar solamente al flujo autorizado. Dar prioridad a recuperación del sistema y accesibilidad. Aplicar capturas e inhibición a la superficie y asiento activos. Después, comandos de escritorio reservados. Las acciones de la aplicación nativa se resuelven en ella. Para terceros, usar solo reglas verificadas. Conservar los eventos originales en cualquier otro caso. Publicar los conflictos de asignación al configurar, nunca ejecutar dos acciones por una combinación.
4. Asociar cada pulsación a dispositivo, código, generación de foco, tratamiento y estado visible al cliente. Su liberación debe ser coherente con la pulsación aunque se suelte primero el modificador. No entregar una liberación huérfana ni enviar eventos tardíos al destino anterior. Respetar los eventos enter, leave, modifiers y la lista de teclas lógicas de [wl_keyboard](https://wayland.freedesktop.org/docs/html/apa.html). Reconciliar al perder el foco, cambiar de mapa, desconectar, suspender o cancelar una captura. No borrar el estado físico de otro teclado.
5. Un solo responsable de repetición por evento. Usar repeat_info y repetición del cliente cuando corresponda. Solo considerar el estado repeated si la versión negociada lo permite y la repetición del cliente está desactivada. Repetir navegación y borrado cuando proceda. Nunca repetir salir, cerrar, pegar, capturar ni abrir el lanzador por mantener pulsado. Cancelar al perder foco.
6. La aplicación o el método de entrada resuelven el texto. Respetar [Compose y teclas muertas](https://xkbcommon.org/doc/current/group__compose.html), [text-input-v3](https://wayland.app/protocols/text-input-unstable-v3) e [input-method-v2](https://wayland.app/protocols/input-method-unstable-v2) cuando se negocien. Durante preedición evitar traducciones que roben Escape, Enter, candidatos o signos. No componer dos veces. Una indicación de contraseña restringe la política. La ausencia de indicación no demuestra que el campo sea normal. No registrar texto ni pulsaciones.

### API de acciones nativas

Cada app declara identificador estable, ámbito, etiqueta localizada, combinación predeterminada y variantes, repetibilidad, habilitación y manejador. Un catálogo común y los ajustes efectivos alimentan las etiquetas, el menú global y los aceleradores. Solo se publica el conjunto de acciones y su estado por ventana al cambiar el foco o el documento. Una solicitud del menú lleva identidad y generación del destino. Una generación obsoleta se descarta. Las teclas ordinarias no esperan respuestas del panel.

| Acción | Destinatario y efecto esperado |
|---|---|
| Copy, Cut, Paste, Undo, Redo | El editor enfocado valida selección, formato, historial y disponibilidad. ⇧⌘Z rehace. El portapapeles normal y la selección primaria siguen separados |
| CloseWindow, CloseTab, QuitApplication | La app decide si ⌘W afecta al documento, pestaña o ventana, y resuelve guardado o cancelación. ⌘Q solicita terminar la app, incluidos sus documentos. Ni matar procesos ni asumir que cerrar superficies equivale a salir |
| MinimizeWindow, HideApplication, SwitchApplication, CycleWindow | El compositor distingue ventana, grupo de aplicación y orden reciente. ⌘Tab recorre aplicaciones, ⌘ con la tecla de ciclo recorre ventanas de la misma app según distribución |
| Preferences, ShowLauncher, ScreenshotRegion | Preferencias pertenecen a la aplicación. Lanzador y capturas pertenecen al escritorio. El bloqueo y las políticas de privacidad prevalecen sobre la captura |

## Matriz de compatibilidad

Cobertura **prevista**, sujeta a pruebas. Wayland es el transporte y GTK, Qt o Electron son familias de aplicaciones. Un mismo binario puede usar otra ruta según su versión o backend. La [identidad xdg-shell](https://wayland.app/protocols/xdg-shell) puede cambiar y no certifica el control enfocado.

| Familia y ejemplo | Vía preferida | Alcance, conflicto y prueba crítica |
|---|---|---|
| Luma nativa con GPUI | Acciones declaradas por contexto | Completa dentro del contrato propio. Comparar menú, tecla y botón con dos documentos, una pestaña y cambios sin guardar |
| GTK Wayland, Archivos, Calculadora, Inkscape | Acción o acelerador cooperativo con [GTK](https://docs.gtk.org/gtk4/class.ShortcutController.html) | Parcial. Un controlador local de GTK no garantiza acceso externo. Comparar copiar archivos, renombrar y editar texto |
| Qt Wayland, editor de control | Acciones y [QKeySequence](https://doc.qt.io/qt-6/qkeysequence.html) cuando coopere | Parcial. Verificar foco de widget, secuencias de varias teclas y atajos personalizados |
| Electron | Configuración de aplicación y [aceleradores](https://www.electronjs.org/docs/latest/tutorial/keyboard-shortcuts) | Parcial. CommandOrControl suele resolver Control en Linux. Distinguir editor, terminal integrada y contenido web antes de traducir |
| Firefox, Brave y otros Wayland | Preferencias y acciones conocidas del cliente | Parcial. ⌘W debe cerrar pestaña antes que ventana cuando corresponda. Probar formulario, juego web y dos ventanas |
| WPS Writer y otras apps con backend por identificar | Detectar ruta en ejecución, probar dos documentos y diálogo modal | Incierta. No asumir toolkit por nombre. Evitar dirigir Guardar o Cerrar al documento anterior |
| [XWayland](https://wayland.freedesktop.org/docs/book/Xwayland.html) | Adaptador de foco X11 y convenciones del cliente | Limitada. Probar grabs, modificadores, portapapeles y escalado. No aplicar un perfil a todo el servidor X. Aún ausente del prototipo |
| Ptyxis, GNOME Terminal y terminal integrada | Acción nativa del emulador o perfil validado explícitamente | Parcial. Con y sin selección, shell interactivo, programa en modo raw y SSH. Si es ambiguo, entrega original |
| Remmina, VM, Steam, Minecraft y juegos | [Inhibición de atajos](https://wayland.app/protocols/keyboard-shortcuts-inhibit-unstable-v1) enfocada, con salida de emergencia local | Entrega directa mientras se concede la captura. Comprobar recuperación al salir, perder el foco o desconectarse. Pantalla completa por sí sola no autoriza la captura |
| Cliente desconocido, método de entrada o tecnología asistiva | Entrega original y reservas accesibles explícitas | No traducir por conjetura. Probar teclado en pantalla, lector de pantalla, teclas persistentes, lentas y de rebote |

### Compatibilidad semántica con macOS

Usar las [funciones rápidas de Apple](https://support.apple.com/es-mx/102650) y las [HIG de teclado](https://developer.apple.com/design/human-interface-guidelines/keyboards/) como referencia de resultados.

- **Reproducible en el escritorio propio.** ⌘M minimiza una ventana, ⌘H oculta una aplicación, ⌃⌘F alterna pantalla completa, ⌘Espacio busca, ⌃←/→ cambia de escritorio y ⇧⌘3/4/5 distingue pantalla, región y controles de captura. Falta desarrollar parte de estas funciones. El selector debe respetar el orden reciente y la dirección inversa con Shift.
- **Reproducible en controles nativos, parcial en terceros.** ⌥←/→ por palabra, ⌥↑/↓ por párrafo, ⌘←/→ por línea y ⌘↑/↓ por documento. Shift extiende desde el ancla de selección. Verificar texto bidireccional, grafemas, acentos, emoji, deshacer, preferencias con ⌘ coma, navegación de menús por flechas, Escape y foco con Tab. Respetar la configuración de accesibilidad.
- **Limitado por el contexto.** Un atajo no revela la acción que ejecutará un navegador, terminal, juego o cliente remoto. Option para caracteres especiales depende del mapa. Probar español latinoamericano, español ISO, inglés, AltGr, Compose, teclas muertas y un IME con preedición. No prometer equivalencia universal.

### Ejemplo crítico de terminal

Con integración explícita, ⌘C ejecuta Copy y ⌘V Paste. Sin selección, copiar no debe convertirse en una interrupción. [GNOME Terminal](https://help.gnome.org/gnome-terminal/adv-keyboard-shortcuts.html) documenta Ctrl+Shift+C/V. Solo evaluar esa equivalencia si se confirma en el perfil real. En un editor externo, ⌘C podría equivaler a Ctrl+C. Si la aplicación ya recibió Super o no conocemos el widget, no simular una secuencia de modificadores a ciegas.

Ctrl+C, Ctrl+D, Ctrl+Z y Ctrl+L se entregan al terminal sin conversión. Con [termios](https://man7.org/linux/man-pages/man3/termios.3.html) y configuración habitual, VINTR genera SIGINT y VSUSP genera SIGTSTP con ISIG. VEOF en modo canónico entrega el contenido pendiente o una lectura de cero bytes si la línea está vacía. Limpiar con Ctrl+L depende del programa interactivo. En modo raw los resultados pueden cambiar. El compositor no envía señales ni altera el PTY.

## Plan incremental

Estimaciones orientativas de trabajo efectivo desde aprobación, con acceso a Magnolia. Los hitos se validan por resultados, no por calendario.

| Fase | Entrega y criterio para avanzar |
|---|---|
| 0 · revisión actual | Aprobar o revisar los tres ADR y el alcance de dependencias. Sin alterar GNOME |
| 1 · primera imagen física, estimación de 1–3 jornadas | Backend directo opcional desde consola o sesión temporal independiente. Salida real a 75 Hz, entrada del asiento, cursor, panel, Dock, Notas y Calculadora. Confirmar presentación y cambios de foco sin visor. Probar retorno seguro ante fallo y salida. No requiere cerrar la sesión de otra persona |
| 2 · sesión de prueba, estimación acumulada de 2–4 semanas | Entrada Luma separada en el selector, arranque alternativo sin dependencia del init, acciones nativas compartidas, atajos, menús propios, archivos, portapapeles, lanzador, múltiples ventanas y escritorios. Probar bloqueo seguro, suspensión y reanudación, cierre de sesión, recuperación y aplicaciones habituales antes del uso diario |
| 3 · escritorio completo, varios meses por validar | Perfiles verificados, XWayland según inventario, portales, compartir pantalla, capturas, notificaciones, audio, red, energía, accesibilidad, ajustes, escalado y varios monitores, menú global compatible, efectos, extensiones aisladas, actualización y reversión. Auditoría de HIG, rendimiento y portabilidad. La primera imagen no cierra esta fase |

### Pruebas exigidas

- **Unitarias.** Tabla por acción, mapa y contexto. Comprobar precedencia, conflictos y etiquetas, dos teclados, Caps Lock, modificadores consumidos, liberaciones en orden inverso y repetición. Generar secuencias de prueba con foco, desconexión y suspensión. Cada pulsación tiene una resolución y ninguna liberación queda huérfana.
- **Integración.** Cliente Wayland de prueba en dos superficies que valide orden, enter/leave, modificadores y repetición con datos sintéticos. Simular cierres, ventanas emergentes, inhibición y pérdida de foco. Contrastar menú y teclado en Notas. Verificar señales, bytes y portapapeles en un PTY de prueba. Ensayar la matriz de aplicaciones sin registrar contenido personal.
- **Física.** En Magnolia probar teclado de PC y Apple, reconexión, salida de consola, fallo de panel y de compositor, bloqueo y desbloqueo. Si muere el bloqueador, [mantener el bloqueo](https://wayland.app/protocols/ext-session-lock-v1). Verificar que la sesión inactiva no lee dispositivos. Una segunda prueba sin systemd como init es necesaria antes de declarar esa independencia.
- **Rendimiento.** Medir por separado la política y la entrega al cliente, p50/p95/p99, asignaciones y despertares, con y sin reglas. Objetivo propuesto de cero asignaciones propias por tecla en la ruta común tras calentamiento y cero esperas síncronas externas. Registrar latencia de entrada a presentación física aparte. Repetir GNOME, Luma y Plasma con igual hardware, aplicaciones, efectos y servicios, alternando orden. Al menos tres rondas de 60 s en reposo y tres de carga idéntica, sin visor ni compilación. Registrar PSS, CPU, VRAM compartida y cuadros perdidos para el núcleo y la sesión completa por separado. Una regresión de respuesta o de compatibilidad impide declarar victoria por memoria.

## Decisiones pendientes

[ADR 001 · Sesión y hardware](../adr/001-sesion-independiente.md) · [ADR 002 · Acciones y atajos](../adr/002-acciones-y-atajos.md) · [ADR 003 · Compatibilidad contextual](../adr/003-compatibilidad-contextual.md). Los requisitos permanentes figuran en [AGENTS.md](../../../AGENTS.md).
