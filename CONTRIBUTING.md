# Contribuir a Luma Desktop

Puedes empezar con una tarea que conozcas bien. Un caso reproducible de un atajo que falla o una captura que muestre texto borroso en una escala concreta son aportaciones útiles.

## Proponer una funcionalidad

Abre un [issue](https://github.com/gitlares/Luma-Desktop/issues/new) y explica qué querías hacer, cómo lo haces hoy y cómo esperas que funcione en Luma. Incluye el resultado esperado para teclado y mouse, las aplicaciones implicadas y cualquier consideración de accesibilidad. Si el cambio requiere una dependencia nueva, un servicio permanente o una modificación de arquitectura, propón primero las alternativas y su coste.

## Informar de un fallo

1. Indica la distribución, versión de Luma o commit, GPU, controlador, resolución y escala. Distingue una prueba virtual de una sesión física.
2. Describe los pasos mínimos, lo que esperabas y lo que ocurrió. Para los atajos, incluye el tipo de teclado, la distribución y la aplicación enfocada.
3. Adjunta solo registros y capturas que hayas revisado. Retira credenciales, rutas personales y contenido privado. Usa datos de prueba.

## Preparar un cambio de código

Consulta la [guía de compilación](experiments/compositor/README.md). El compositor y la interfaz tienen manifiestos independientes. Desde la raíz del repositorio, con los requisitos de desarrollo disponibles, ejecuta las pruebas relacionadas con tu cambio.

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
cargo test --locked --release --manifest-path experiments/compositor/Cargo.toml
cargo test --locked --release --manifest-path experiments/gpui/Cargo.toml
```

Para el backend físico, prueba también el compositor con `--features monitor`. Las pruebas unitarias no requieren tomar el control de la pantalla. Usa el laboratorio virtual antes de probar cambios de sesión en un equipo físico.

Crea una rama en tu fork y prepara un pull request centrado en un problema. Explica qué cambia para el usuario, cómo lo verificaste y qué queda pendiente. Vincula el issue si existe.

## Rendimiento y calidad visual

- Compara antes y después con la misma carga, equipo, resolución y escala. Indica duración, repeticiones y procesos incluidos. Separa reposo de interacción y PSS de memoria gráfica.
- Revisa si la pantalla sigue generando cuadros cuando nada cambia. Justifica las texturas, copias, procesos y dependencias que añadas.
- Para cambios gráficos, compara capturas de la misma escena en varias resoluciones y escalas. Revisa texto, bordes, iconos, posición del puntero y estados de foco. Explica cualquier cambio visual intencional.
- Para cambios de entrada, cubre pulsación, repetición, liberación, pérdida de foco y recuperación. Comprueba que Control siga disponible en la terminal.

## Licencia

El proyecto todavía no ha elegido una licencia general de distribución. Las licencias de terceros conservan sus propios términos. Si quieres aportar código que implique condiciones de licencia, plantea el caso antes de enviarlo.
