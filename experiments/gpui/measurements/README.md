# Medición de procesos de la prueba de GPUI

La herramienta sample.py consulta /proc en Linux. El primer argumento es la duración en segundos y los demás son los PID a medir. Toma una muestra cada segundo e incluye ambos extremos. Informa de CPU sobre un núcleo, PSS mediana en MiB y VRAM mediana por proceso en MiB. Suma tiempo de usuario y sistema, incluidos hijos ya recolectados. Deduplica identificadores de cliente DRM dentro de cada proceso. No sumar VRAM entre procesos porque pueden compartir buffers. No confundir PSS con memoria privada.

Ejecutar únicamente en la sesión de laboratorio, indicando el socket de esa sesión en SWAYSOCK. La prueba de movimiento cambia la posición de Notas durante 30 segundos y presupone la salida virtual de 1280 × 800, una única ventana de Notas y el tamaño inicial de 844 × 514.

```sh
python3 sample.py 60 "$PID_LUMA" "$PID_SWAY" "$PID_FONDO"
python3 sample.py 30 "$PID_LUMA" "$PID_SWAY" "$PID_FONDO" &
meter=$!
python3 move.py
wait "$meter"
```

El cliente IPC envía 75 solicitudes de movimiento por segundo. No mide los fotogramas presentados. En una comparación futura, mantener fijo el perfil de compilación y medir sin otras instancias de los mismos programas. La PSS reparte las páginas compartidas entre las instancias.
