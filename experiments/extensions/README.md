# Prueba de extensiones de Luma

¿Puede una extensión aportar acciones a varias superficies sin controlar el escritorio ni bloquear el editor cuando falla? Esta prueba usa una sola ventana GTK 4 con un editor temporal. La nota se pierde al salir. La barra de menús, el Dock y la pantalla completa pertenecen a esa ventana. No instala un compositor ni modifica GNOME.

## Reproducir en Linux

Se usaron Rust 1.93.1, GTK 4.22, PyGObject 3.56.2 y Wasmtime 51.0.0. Desde la raíz del repositorio, con Python 3.11 o superior, PyGObject, GTK 4 y soporte SVG del sistema disponibles, ejecutar

```sh
rustup target add wasm32-unknown-unknown
./experiments/extensions/build.sh
python3 -m venv --system-site-packages .venv
.venv/bin/python -m pip install -r experiments/extensions/requirements.txt
.venv/bin/python -m unittest discover -s experiments/extensions
./experiments/extensions/launch.sh
```

Los archivos plugin.wasm se pueden compilar en otra máquina y copiar junto con cada manifiesto. La opción `--safe` inicia el editor sin cargar módulos. La presentación remota de GTK con Broadway solo sirve para interactuar con la prueba. El navegador puede interceptar atajos. Las mediciones de rendimiento y entrada deben hacerse localmente.

## Prueba manual

1. Editar la nota. Elegir Tiempo de lectura desde Visualización, la barra de herramientas o el menú contextual. Los tres puntos invocan la misma acción.
2. Elegir Luma → Simular fallo del reloj. El host envía el minuto 1440, que hace fallar una aserción en Rust. Comprobar que el reloj se desactiva y se puede seguir escribiendo y calculando la lectura.
3. Minimizar con Alt+M y volver desde el Dock. Reactivar extensiones en el menú Luma. Comprobar que se conserva el texto y reaparece la hora.
4. Probar el botón verde y Escape. Cerrar la nota con Alt+W y reabrirla desde el Dock. Alt+Q termina la demo y descarta el texto. Usar datos de prueba.

## Contrato experimental

Solo hay dos identificadores autorizados en host.py. El manifiesto propone destinos y un dato de entrada. La lista del host decide qué acepta y rechaza claves desconocidas, incluidos atajos. Cada clic o cambio de minuto crea una instancia aislada en un proceso efímero que ejecuta render(i32) y lee una cadena UTF-8 terminada en cero. El reloj recibe el minuto local. Lectura recibe un recuento, nunca el texto. Luma genera los widgets y conserva los controles de ventana.

El host evita solicitudes concurrentes al mismo módulo, impone dos segundos de espera fuera del hilo GTK y descarta respuestas inválidas. El ejecutor no enlaza WASI ni funciones importadas. Usa 50 000 unidades de combustible, 2 MiB de memoria lineal y un segundo de CPU por proceso. El límite lineal no cubre el compilador ni el RSS total. No hay aislamiento adicional del proceso a nivel del sistema operativo. Solo se deben usar los ejemplos incluidos.

El coste de iniciar Python y compilar Wasm en cada llamada queda pendiente de medir. Antes de aceptar paquetes externos hacen falta límites del proceso completo, pruebas de saturación, identificación y procedencia de paquetes, revocación y recuperación tras fallos repetidos. Comparar con un ejecutor persistente si el coste de inicio pesa en Magnolia.
