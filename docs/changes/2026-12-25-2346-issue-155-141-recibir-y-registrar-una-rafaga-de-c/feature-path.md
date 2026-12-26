# Feature path: recepción de una ráfaga de captura (issue #155)

Precondición: el server está en marcha con el device de prueba dado de alta con su huella de ejemplo. Coordenadas
ficticias; los archivos son unos pocos bytes de relleno, no fotos ni audios reales.

Por HTTP el verificador ve el estado de la ráfaga en las respuestas (`files`), no el contenido guardado. Los tests de
integración cubren el resto: bytes y fix guardados (criterios 1 a 3 de `burst-intake`), el fix fuera del mapa
(criterio 7), la supresión (criterio 8), los cuerpos y tipos rechazados (criterio 6), los casos `401` de device
inexistente o revocado y el fallo de la base de datos.

## El device registra una ráfaga y sube sus archivos

1. El device, con su huella, registra la ráfaga `burst-demo-0001` con su fecha y hora y un fix ficticio. Observa `200`
   con `{"id": "burst-demo-0001", "files": []}`.
2. El device sube la foto trasera de esa ráfaga como `image/jpeg`. Observa `200` con `files` `["back_photo"]`.
3. El device sube la foto frontal como `image/jpeg`. Observa `200` con `files` `["front_photo", "back_photo"]`.
4. El device sube el audio como `audio/mp4`. Observa `200` con `files` `["front_photo", "back_photo", "audio"]`.
5. El device repite el registro de `burst-demo-0001` con otro fix. Observa `200` con los tres archivos en `files`.
6. El device sube otra vez la foto frontal con otros bytes. Observa `200` con el mismo `files`.

## Peticiones rechazadas

1. El device sube la foto frontal de la ráfaga `burst-demo-9999`, que nunca registró. Observa `404`.
2. El device sube a `burst-demo-0001` un archivo con un nombre que no es de la ráfaga. Observa `404`.
3. Alguien registra la ráfaga `burst-demo-0002` con una huella que no es la de ningún device. Observa el mismo `401`
   que da la telemetría con esa huella.
4. El device sube la foto frontal de `burst-demo-0002` con su huella. Observa `404`: la ráfaga rechazada no quedó
   registrada.
5. La persona del panel envía el registro de una ráfaga al panel. Observa `404`.
