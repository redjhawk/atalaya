# UC-TRKSTATUS-004: Informar el estado del rastreo al arrancar y al cambiar

Especificación: `docs/specifications/tracking-status/functional.md` (issue #86; rastreo:
`docs/specifications/locator-tracking/functional.md`, `docs/specifications/locator-low-battery/functional.md`).

## Actor

Locator, sin intervención de nadie. Android informa de la batería, del permiso de ubicación, del reconocimiento de
actividad y de las lecturas de ubicación; la persona del panel ve la línea «Rastreo: …» al abrir el mapa.

## Precondiciones

- El locator tiene permiso de ubicación y de notificaciones.
- La batería está en 72 % sin cargar (rastreo normal) y hay red.
- El server acepta los lotes del device con `200`.

## Flujo principal

1. El servicio de ubicación arranca (orden del shell root, arranque del device o reanudación tras morir el proceso) y
   empieza en movimiento (FR-TRACKING-002).
2. El locator produce una muestra con batería, red y `"tracking": { "state": "moving" }` (FR-TRKSTATUS-013).
3. La muestra tiene su propio ID de cliente y entra en la cola offline; con red, el locator intenta enviar la cola en
   el momento y el server la confirma (FR-TRKSTATUS-014).
4. A las 10:05, según el reloj del locator, el device pasa a quieto (por `STILL` o por falta de movimiento). Como mucho
   1 min después, el locator produce una muestra con `"tracking": { "state": "still", "since": <10:05 en ms> }` y la
   envía como en el paso 3 (FR-TRKSTATUS-011, FR-TRKSTATUS-012).
5. A las 10:40, todavía quieto, el panel pide «Actualizar ahora». El reporte del one-shot trae una muestra con `still`
   y el mismo `since` de las 10:05 (FR-TRKSTATUS-010, FR-TRKSTATUS-011).
6. A las 11:00 el device vuelve a moverse. Como mucho 1 min después, el locator produce una muestra con `moving`
   (FR-TRKSTATUS-012).
7. Ninguna muestra del locator recibe `400` por su `tracking` (FR-TRKSTATUS-015), y ningún log del locator contiene
   coordenadas; un log puede nombrar el estado del rastreo (FR-TRKSTATUS-016).

## Flujos alternativos

- **A1. Arranque con batería baja**: en el paso 1 la batería está en 10 % sin cargar. El servicio empieza en rastreo
  reducido (FR-LOWBATT-004) y la muestra del arranque trae `reduced` (FR-TRKSTATUS-013).
- **A2. Entrar en rastreo reducido**: en movimiento o quieto, la batería baja a 14 % sin cargar y el rastreo pasa a
  rastreo reducido. Como mucho 1 min después sale una muestra con `reduced`, aunque el device esté quieto
  (FR-TRKSTATUS-010, FR-TRKSTATUS-012).
- **A3. Pasar a quieto en rastreo reducido**: el estado de la muestra sigue siendo `reduced`, así que no sale ninguna
  muestra (FR-TRKSTATUS-012).
- **A4. Salir del rastreo reducido**: el device se pone a cargar o la batería llega a 20 %. Como mucho 1 min después
  sale una muestra con el estado que toque: `still` con la hora de la parada en curso si está quieto, o `moving`
  (FR-TRKSTATUS-010, FR-TRKSTATUS-011, FR-TRKSTATUS-012).
- **A5. Nueva parada**: tras moverse, el device vuelve a quieto a las 12:30. La muestra trae `since` de las 12:30, no el
  de la parada anterior (FR-TRKSTATUS-011).
- **A6. Pierde o recupera el permiso con el servicio funcionando**: se revoca el permiso de ubicación; como mucho 1 min
  después sale una muestra con `no_permission`, sea cual sea la batería o la actividad. Al recuperarlo sale una muestra
  con el estado que toque (FR-TRKSTATUS-010, FR-TRKSTATUS-012).
- **A7. Sin red**: las muestras de los pasos 2, 4 y 6 se guardan en la cola offline y se envían al volver la red, sin
  duplicar tras un reenvío (FR-TRKSTATUS-014, UC-OFFQUEUE-002, UC-OFFQUEUE-003).
- **A8. One-shot sin permiso de ubicación**: sigue UC-TRKSTATUS-005.

## Flujos de error

- **E1. El server no confirma** (red caída, `503`): las muestras siguen en la cola offline y se reenvían con sus reglas
  (FR-TRKSTATUS-014, UC-OFFQUEUE-003).

## Postcondiciones

- Cada muestra que produce el locator trae el estado del rastreo del momento en que la produjo, con la prioridad
  `no_permission` > `reduced` > `still`/`moving`.
- La última muestra que recibe el server refleja el estado del rastreo como mucho 1 min después de cada cambio, si hay
  red.
- Los puntos del rastreo siguen siendo solo fixes.

## Requisitos cubiertos

FR-TRKSTATUS-010, FR-TRKSTATUS-011, FR-TRKSTATUS-012, FR-TRKSTATUS-013, FR-TRKSTATUS-014, FR-TRKSTATUS-015,
FR-TRKSTATUS-016.
