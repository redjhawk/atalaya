# UC-REFRESH-001: Pedir una actualización desde el mapa

Especificación: `docs/specifications/refresh-button/functional.md`.

## Actor

Persona del panel, en un navegador, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- La persona del panel tiene abierta la página del mapa de un device de ejemplo que existe,
  `GET /map/{device}` (UC-MAP-001), con cualquier día seleccionado.

## Flujo principal

1. La página muestra el botón «Actualizar ahora».
2. La persona del panel lo pulsa.
3. La página fuerza la actualización del device (`POST /locations/{device}/refresh`). Hasta recibir la
   respuesta, el botón no se puede pulsar y la página indica que está enviando la petición.
4. La respuesta trae el comando en `sent` (el device está conectado, UC-WS-002).
5. La página indica que la petición se envió al device y que espera el fix nuevo.
6. El botón se puede pulsar de nuevo. La página espera el fix nuevo (UC-REFRESH-002).

## Flujos alternativos

- **A1. Device no conectado** (paso 4): la respuesta trae el comando en `pending`. La página indica que
  el device no está conectado, que la petición queda pendiente y se le enviará cuando se conecte, y que
  espera el fix nuevo. Sigue en el paso 6.
- **A2. Pulsación nueva** (paso 6): la persona del panel vuelve a pulsar el botón. El flujo vuelve al
  paso 3 y el indicador se sustituye por el resultado de la nueva petición.

## Flujos de error

- **E1. Device inexistente** (paso 1): la página del mapa dice que el device no existe (UC-MAP-001, E1)
  y no muestra el botón.
- **E2. Falla la petición** (paso 4): el device no existe, el server responde con error o falla la red.
  La página indica que no se pudo pedir la actualización, no espera ningún fix, el mapa no cambia y el
  botón se puede pulsar de nuevo.

## Postcondiciones

- Éxito: el device tiene un comando `REQUEST_LOCATION` en `sent` o en `pending`, la página dice cuál de
  los dos casos es y espera el fix nuevo.
- Error: la página lo indica y no espera ningún fix; lo que muestra el mapa no ha cambiado.

## Requisitos cubiertos

FR-REFRESH-001, FR-REFRESH-002, FR-REFRESH-003, FR-REFRESH-004, FR-REFRESH-005, FR-REFRESH-006.
