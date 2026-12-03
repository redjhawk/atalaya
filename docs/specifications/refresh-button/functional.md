# Botón «Actualizar ahora» del mapa

Origen: issue #17 (padre #2). Amplía la página del mapa de #14
(`docs/specifications/location-map/functional.md`) y usa forzar actualización de #16
(`docs/specifications/command-queue/functional.md`) con la conexión de comandos
(`docs/specifications/command-websocket/functional.md`). #14 y #16 no están fusionados en `main`
todavía.

## Propósito

Desde el mapa de un device, la persona del panel pide un fix fresco con un botón. La página dice si la
petición se envió al device o quedó pendiente porque el device no está conectado, y muestra el fix
nuevo en el mapa en cuanto llega, sin recargar la página.

## Actores

- **Persona del panel**: quien usa el mapa en un navegador, tras el login interactivo del edge.

## Alcance

- Botón «Actualizar ahora» en la página del mapa (`GET /map/{device}`).
- Indicador del resultado de la petición.
- Actualización del mapa al llegar el fix nuevo tras pulsar el botón.

## Exclusiones

- Actualización automática de la página sin haber pulsado el botón: excluida aquí; #87 la añade para
  hoy como consulta periódica (`docs/specifications/live-map/functional.md`), sin cambiar este botón.
- Seguimiento del comando en la página: la página no muestra si un comando pendiente pasa a enviado,
  ni su ack.
- Cancelar una petición o listar comandos.
- Aviso de que el fix no llega: la página espera sin límite de tiempo.

## Comportamiento

- **FR-REFRESH-001**: La página del mapa de un device que existe muestra un botón «Actualizar ahora»,
  sea cual sea el día seleccionado. Si el device no existe (FR-MAP-020), el botón no aparece.
- **FR-REFRESH-002**: Al pulsarlo, la página fuerza una actualización del device. Hasta recibir la
  respuesta, el botón no se puede pulsar y la página indica que está enviando la petición.
- **FR-REFRESH-003**: Si la respuesta trae el comando en `sent`, la página indica que la petición se
  envió al device y que espera el fix nuevo.
- **FR-REFRESH-004**: Si la respuesta trae el comando en `pending`, la página indica que el device no
  está conectado, que la petición queda pendiente y que se le enviará cuando se conecte, y que espera
  el fix nuevo.
- **FR-REFRESH-005**: Si la petición falla (device inexistente, error del server o de red), la página
  indica que no se pudo pedir la actualización, no espera ningún fix, y el botón se puede pulsar de
  nuevo. El mapa no cambia.
- **FR-REFRESH-006**: Tras recibir la respuesta, el botón se puede pulsar de nuevo. Una pulsación nueva
  sustituye el indicador por el resultado de la nueva petición.
- **FR-REFRESH-007**: Un **fix nuevo** es un fix del device que el server recibe después de pulsar el
  botón. Mientras la página espera, cuando el server recibe un fix nuevo, la página lo muestra en menos
  de 10 segundos sin que la persona del panel haga nada: selecciona el día actual si había otro, y
  muestra la última posición, su círculo, su hora y su `acc`, y la traza del día actual con el fix
  nuevo, encuadrados como al cargar el día (FR-MAP-013 a FR-MAP-016).
- **FR-REFRESH-008**: Al mostrar el fix nuevo, el indicador dice que llegó el fix nuevo, con su hora
  local, y la página deja de esperar.
- **FR-REFRESH-009**: La página espera el fix nuevo mientras esté abierta, sin límite de tiempo, también
  si la persona del panel cambia de día. Recargar o cerrar la página deja de esperar; el comando sigue
  en el server.
- **FR-REFRESH-010**: Si la página no puede comprobar si hay un fix nuevo (error del server o de red),
  sigue esperando y vuelve a intentarlo; no borra lo que muestra el mapa.

## Criterios de aceptación

1. La página del mapa de un device existente muestra «Actualizar ahora»; la de un device inexistente
   no.
2. Con el device conectado, pulsar el botón indica que la petición se envió al device; cuando el device
   envía el fix, el mapa muestra en menos de 10 segundos la última posición y la traza con el fix
   nuevo, y el indicador dice que llegó, sin recargar la página.
3. Con el device desconectado, pulsar el botón indica que la petición queda pendiente hasta que el
   device se conecte; cuando el device se conecta, recibe el comando y envía el fix, el mapa lo
   muestra sin recargar la página.
4. Viendo otro día, al llegar el fix nuevo la página pasa al día actual y lo muestra.
5. Si la petición falla, la página lo indica, el mapa no cambia y el botón vuelve a poder pulsarse.
6. El PR incluye una captura del mapa con el indicador, con datos de ejemplo, no reales.
