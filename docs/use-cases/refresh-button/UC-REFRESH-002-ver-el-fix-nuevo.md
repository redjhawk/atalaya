# UC-REFRESH-002: Ver el fix nuevo en el mapa

Especificación: `docs/specifications/refresh-button/functional.md`.

## Actores

- Persona del panel, en un navegador, tras el login interactivo del edge.
- Device, a través del locator: envía el fix por el device API tras recibir el comando.

## Precondiciones

- La persona del panel ha pulsado «Actualizar ahora» y la página espera el fix nuevo (UC-REFRESH-001).

## Flujo principal

1. La página comprueba periódicamente con el panel si el server ha recibido un fix del device después
   de pulsar el botón.
2. El device recibe el comando, por la conexión de comandos (UC-WS-002) o al conectarse (UC-WS-001), y
   envía un fix de ejemplo por el device API (UC-TELEMETRY-001).
3. En menos de 10 segundos desde que el server recibe el fix nuevo, sin que la persona del panel haga
   nada, la página muestra la última posición en ese fix, con su círculo de radio `acc`, su hora y su
   `acc`, y la traza del día actual con el fix nuevo, encuadradas como al cargar el día.
4. El indicador dice que llegó el fix nuevo, con su hora local.
5. La página deja de esperar.

## Flujos alternativos

- **A1. Otro día seleccionado** (paso 3): la persona del panel estaba viendo otro día, antes o después
  de pulsar el botón. La página selecciona el día actual y lo muestra con el fix nuevo.
- **A2. El fix tarda** (paso 2): el device no está conectado o tarda en responder. La página sigue
  esperando sin límite de tiempo mientras esté abierta.
- **A3. Recargar o cerrar la página** (pasos 1 a 3): la página deja de esperar. El comando sigue en el
  server y se entrega igual al device.

## Flujos de error

- **E1. No se puede comprobar** (paso 1): el server responde con error o falla la red. La página sigue
  esperando y vuelve a intentarlo; no borra lo que muestra el mapa.

## Postcondiciones

- Éxito: la página muestra el fix nuevo como última posición del día actual, el indicador dice que
  llegó y la página ya no espera.
- Mientras no llega: la página sigue esperando y el mapa conserva lo que mostraba.

## Requisitos cubiertos

FR-REFRESH-007, FR-REFRESH-008, FR-REFRESH-009, FR-REFRESH-010.
