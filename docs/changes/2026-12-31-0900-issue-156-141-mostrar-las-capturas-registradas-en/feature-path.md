# Feature path — #156 mostrar las capturas registradas en el panel

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server. El verificador hace
de device por el device API con su huella, para registrar ráfagas y subir sus archivos (`burst-intake`), y de persona
del panel por el panel. Coordenadas ficticias; los archivos son unos pocos bytes de relleno, no fotos ni audios reales.
El panel puede tener ya ráfagas de una ejecución anterior: el verificador usa IDs de ráfaga nuevos y fechas posteriores.

Quedan para los tests de integración y de navegador del server: el fallo de la base de datos, la supresión del device,
las ráfagas de otro device con el mismo ID, y lo que se ve en la página de capturas (entradas, fotos, reproductor de
audio, «no recibida», estados de carga, vacío, error y device inexistente, criterio 5 de `burst-panel`). La redirección
al login sin sesión es del edge y no existe en el server que se verifica.

## 1. Ver las ráfagas de un device

1. El device registra la ráfaga `burst-demo-0101` con una fecha y hora y un fix ficticio, y sube su foto frontal, su
   foto trasera y su audio. Observa `files` con los tres archivos.
2. El device registra la ráfaga `burst-demo-0102`, con una fecha y hora posterior, y solo sube su foto trasera. Observa
   `files` con `back_photo`.
3. La persona del panel pide las ráfagas del device. Observa `burst-demo-0102` antes que `burst-demo-0101`, cada una
   con su `ts`, su `received_at`, su fix tal como se registró y sus archivos recibidos: los tres en `burst-demo-0101`,
   solo `back_photo` en `burst-demo-0102`.
4. La persona del panel pide la foto frontal de `burst-demo-0101`. Observa exactamente los bytes subidos, de tipo
   `image/jpeg`, sin caché.
5. Pide el audio de `burst-demo-0101`. Observa exactamente los bytes subidos, de tipo `audio/mp4`, sin caché.
6. Pide la foto frontal de `burst-demo-0102`, que no ha llegado. Observa que no se encuentra.
7. El device sube esa foto frontal. La persona del panel vuelve a pedir las ráfagas y observa `burst-demo-0102` con
   `front_photo` y `back_photo`; al pedir la foto frontal recibe sus bytes.
8. La persona del panel abre la página de capturas del device. Observa una página con el título «Capturas» y el id
   del device; la página del modo antirrobo del device tiene un enlace a ella.

## 2. Rechazos y listeners

1. La persona del panel pide la foto frontal de `burst-demo-9999`, que nunca se registró. Observa que no se encuentra.
2. Pide un archivo de `burst-demo-0101` con un nombre que no es de la ráfaga. Observa que no se encuentra.
3. Pide las ráfagas de un device que no existe. Observa que no se encuentra.
4. Por el device API, con la huella del device, se piden las ráfagas, la foto frontal de `burst-demo-0101` y la página
   de capturas. Se observa en los tres casos que la ruta no existe.
