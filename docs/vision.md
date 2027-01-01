# Qué queremos averiguar

## Experiencia deseada

La referencia es la experiencia de macOS. Interesan la coherencia entre aplicaciones, el menú de la ventana activa, un dock, la búsqueda rápida, los gestos y el cuidado visual. Queremos explorar componentes propios con guías de diseño compartidas. La primera prueba de diseño debería incluir foco de teclado, escalado, contraste y movimiento reducido.

Imagina cambiar entre un editor de KDE con dos documentos y una aplicación de GNOME con menú de hamburguesa. El usuario debe poder anticipar dónde están sus acciones y qué ventana va a recibirlas. Si faltan acciones exportadas, se debe preservar el acceso local. Nunca mostrar las acciones de la ventana anterior.

## Preferencias para evaluar

- Linux como punto de partida y posible portabilidad a FreeBSD. Identificar dependencias de systemd tanto directas como transitivas.
- Interés fuerte en Wayland nativo y aceleración Vulkan. Separar los requisitos del escritorio de la posible compatibilidad de aplicaciones heredadas.
- Rust, GPUI y wgpu como candidatos para compartir tecnología gráfica. Verificar si compartir una API reduce complejidad o consumo real entre procesos.
- Diseño propio, sencillez, bajo consumo en reposo y respuesta fluida. Evitar adoptar o descartar tecnologías por afinidad ideológica.

## Preguntas abiertas

1. ¿Cuáles son las tres interacciones que definirían el escritorio incluso sin efectos visuales?
2. ¿Cuánto control aporta un compositor propio frente a usar uno existente?
3. ¿Conviene usar módulos de Smithay o trabajar directamente con wayland-server? ¿Qué nos tocaría mantener?
4. ¿Basta wgpu para importar buffers externos y sincronizarlos sin esperas activas ni copias por CPU? ¿Dónde sería necesario acceder a Vulkan directamente?
5. ¿Qué modelos de GPU y equipos reales queremos usar como referencia? ¿Qué pérdida de compatibilidad aceptaríamos?
6. ¿Qué debe funcionar en FreeBSD para considerar viable el diseño?

Los números de memoria, frecuencia y latencia discutidos previamente eran ilustrativos. [Magnolia y la primera carga virtual](investigacion/04-compositor.md) ya permiten medir parte del consumo.

## Tipografía y sonidos · candidatos del laboratorio

La interfaz usa Inter 4.1 como aproximación libre a la claridad de SF Pro, con acentos en español y una altura de x amplia. No se ha aprobado la fuente definitiva. La [licencia de SF de Apple](https://developer.apple.com/fonts/) restringe su uso. [Inter](https://github.com/rsms/inter/blob/master/LICENSE.txt) usa SIL OFL 1.1. Conservar las condiciones y avisos si se redistribuyen los archivos.

No se encontró un paquete de sonidos originales de macOS Golden Gate con permiso verificable de redistribución. [Ocean](https://github.com/KDE/ocean-sound-theme) es un candidato independiente. El [sonido de inicio](https://github.com/KDE/ocean-sound-theme/blob/master/ocean/stereo/desktop-login.oga.license) declara CC BY-SA 4.0. Revisar cada archivo y su atribución antes de incorporarlo. No se han instalado sonidos.
