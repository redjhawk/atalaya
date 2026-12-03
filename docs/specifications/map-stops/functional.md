# Mapa del panel: paradas y detalle de cada punto

Origen: issue #88 (padre #79, decisión Q5). Amplía la página del mapa de
`docs/specifications/location-map/functional.md` (`FR-MAP`) y usa los fixes que guarda
`docs/specifications/telemetry-batch/functional.md`.

## Propósito

En el mapa de un día, la persona del panel ve dónde estuvo el device parado y cuánto tiempo, y la hora y la precisión
de cualquier punto de la traza.

## Actores

- **Persona del panel**: quien usa el mapa en un navegador, tras el login interactivo del edge.

## Alcance

- `GET /locations/{device}/stops?from=&to=` en el panel: paradas de un device en un rango de tiempo, calculadas por el
  server a partir de los fixes del rango.
- En la página del mapa (`GET /map/{device}`): un marcador por cada parada del día seleccionado y un punto pulsable por
  cada fix del día.
- Documentación de la ruta en `server/README.md`.

## Exclusiones

- Nombres de lugares (geocodificación inversa).
- Paradas que cruzan el cambio de día: cada día se calcula solo con sus fixes (FR-STOPS-006).
- Ajustes de los umbrales (100 m, 10 min): son fijos.
- Cambios en la traza, la última posición, el encuadre, el cambio de día y el botón «Actualizar ahora», salvo lo que
  dice esta especificación.
- Cambios en el locator.

## Definición de parada

Los fixes de un rango se toman en el orden de FR-MAP-002 (por `ts` ascendente; a igualdad de `ts`, en el orden en que
el server los recibió). La distancia entre dos fixes es la distancia sobre la superficie terrestre entre sus
`lat`/`lon`; `acc` no se usa.

- **FR-STOPS-001**: Una **parada** es una secuencia de fixes consecutivos del rango en la que todos están a 100 m o
  menos del primero (el **fix de partida**) y en la que entre el `ts` del primero y el del último hay más de 10 min
  (más de 600 000 ms). Exactamente 10 min no es una parada.
- **FR-STOPS-002**: Las paradas se buscan así, desde el primer fix del rango: con el fix actual como fix de partida, la
  secuencia se alarga con cada fix siguiente mientras esté a 100 m o menos del fix de partida, y se corta en el primero
  que esté a más de 100 m o al acabar el rango. Si la secuencia cumple FR-STOPS-001, es una parada y la búsqueda sigue
  con el fix siguiente a su último fix como fix de partida; si no, sigue con el fix siguiente al fix de partida. Así,
  dos paradas nunca comparten un fix.
- **FR-STOPS-003**: Una parada empieza en el `ts` de su fix de partida y termina en el `ts` de su último fix, también
  cuando sigue en curso al final del rango.
- **FR-STOPS-004**: La posición de una parada es la `lat`/`lon` de su fix de partida.

## Paradas por rango (`GET /locations/{device}/stops`)

Parámetros `from` y `to` con las mismas reglas que `GET /locations/{device}` (FR-MAP-006): obligatorios, enteros
decimales mayores o iguales que 0, en milisegundos Unix, `from` incluido y `to` excluido, y `to` mayor que `from`.

Respuesta:

```json
{ "stops": [ { "from": 1700000000000, "to": 1700001200000, "lat": 40.0, "lon": -3.0 } ] }
```

- **FR-STOPS-005**: Para un device dado de alta (con huella o revocado), la ruta responde `200 OK` con un objeto
  `{"stops": [...]}` con las paradas (FR-STOPS-001 a FR-STOPS-004) de los fixes del device con `from <= ts < to`, y
  ninguna más. Cada parada es un objeto con exactamente los campos `from` (inicio, ms Unix), `to` (fin, ms Unix), `lat` y
  `lon`.
- **FR-STOPS-006**: Solo cuentan los fixes del rango: un fix fuera del rango ni alarga ni empieza una parada, aunque
  esté en el mismo sitio.
- **FR-STOPS-007**: Las paradas van ordenadas por `from` ascendente.
- **FR-STOPS-008**: Solo cuentan los fixes del device de la ruta, nunca los de otro device.
- **FR-STOPS-009**: Sin paradas en el rango (sin fixes, o ninguna secuencia que cumpla FR-STOPS-001), la respuesta es
  `200 OK` con `{"stops": []}`.
- **FR-STOPS-010**: Los parámetros inválidos reciben `400 Bad Request` como en FR-MAP-006, también para un device
  inexistente; con parámetros válidos, un `{device}` que no existe recibe `404 Not Found`; si la base de datos falla,
  `503 Service Unavailable`.
- **FR-STOPS-011**: La cabecera de huella no se tiene en cuenta: con o sin ella, la respuesta es la misma. La ruta no
  cambia ningún dato.
- **FR-STOPS-012**: La ruta solo existe en el panel: en el device API recibe `404 Not Found`, con o sin cabecera de
  huella.

## Página del mapa

Las horas se muestran en la zona horaria del navegador. `HH:MM` son la hora y los minutos sin los segundos (10:20:45 se
muestra 10:20); `HH:MM:SS` incluye los segundos. Todas con dos cifras.

- **FR-STOPS-013**: Al cargar un día con fixes, la página muestra un marcador de parada en la posición de cada parada
  del día seleccionado, distinguible a simple vista del marcador de la última posición.
- **FR-STOPS-014**: Al pulsar un marcador de parada, la página muestra el texto «parado de HH:MM a HH:MM» con la hora
  de inicio y la de fin de esa parada.
- **FR-STOPS-015**: Cada fix del día se dibuja como un punto pulsable en su `lat`/`lon`, el de la última posición
  incluido. Al pulsarlo, la página muestra «HH:MM:SS · ±N m», con la hora de su `ts` y `N` su `acc` redondeado al metro
  más próximo (como FR-MAP-014).
- **FR-STOPS-016**: Un día con fixes y sin paradas muestra la traza, la última posición y los puntos, sin ningún
  marcador de parada.
- **FR-STOPS-017**: Al cambiar de día, los marcadores de parada y los puntos del día anterior desaparecen y se muestran
  los del nuevo. Al mostrar un fix nuevo tras «Actualizar ahora» (FR-REFRESH-007), también se muestran las paradas y
  los puntos del día actual con ese fix.
- **FR-STOPS-018**: Un día sin fixes, un device inexistente o una carga fallida se muestran como en FR-MAP-018,
  FR-MAP-020 y FR-MAP-021, sin marcadores de parada ni puntos. Si falla la carga de los fixes o la de las paradas, la
  página muestra el mensaje de error de FR-MAP-021.

## Documentación

- **FR-STOPS-019**: `server/README.md` documenta `GET /locations/{device}/stops`: listener, parámetros, definición de
  parada, formato de respuesta y cada código con su causa, con valores de ejemplo evidentes.

## Criterios de aceptación

1. Fixes a 10:00, 10:05, 10:12 y 10:20 en el mismo sitio → una parada de 10:00 a 10:20 en la posición del fix de las
   10:00; en el mapa, su marcador dice «parado de 10:00 a 10:20».
2. Fixes a 10:00 y 10:08 en el mismo sitio → `{"stops": []}` y ningún marcador de parada.
3. Fixes a 10:00 y 10:10 exactamente en el mismo sitio → sin parada; a 10:00 y 10:10:01 → parada.
4. Un fix a más de 100 m del fix de partida corta la secuencia: fixes a 10:00 y 10:06 en un sitio, 10:08 a 150 m y
   10:20 de vuelta en el primer sitio → sin parada. Un fix a 90 m del fix de partida la mantiene.
5. Dos paradas en sitios distintos del mismo día salen las dos, ordenadas por inicio, sin compartir fixes.
6. Una parada que sigue en curso al final del rango termina en el `ts` de su último fix del rango; los fixes de fuera del
   rango no cuentan.
7. Parámetros inválidos: `400`; device inexistente con parámetros válidos: `404`; las paradas de otro device no salen;
   la ruta recibe `404` en el device API.
8. Pulsar un punto de las 11:03:20 con `acc` 35 muestra «11:03:20 · ±35 m».
9. El PR incluye una captura del mapa con fixes de ejemplo, no reales, que muestra un marcador de parada con su texto y
   el detalle de un punto.
10. Los tests y ejemplos usan ids, huellas y coordenadas de ejemplo evidentes; el repo no contiene ubicaciones reales.
