# Issue #17 [#2] Server: WebSocket de comandos y botón «actualizar ahora»

## Parent

#2

## What to build

El responsable del device pulsa "actualizar ahora" en el panel y el comando llega al device al instante por WebSocket. Si el device no tiene red, el panel lo dice y el comando se entrega cuando reconecta.

Toca la identificación del device: el PR requiere aprobación humana (`AGENTS.md`).

## Acceptance criteria

- [ ] `GET /ws/{device}` abre un WebSocket solo con la huella registrada para ese device.
- [ ] Con el device conectado, pedir una actualización le entrega `REQUEST_LOCATION` de inmediato.
- [ ] Con el device desconectado, el comando queda pendiente y se entrega al reconectar.
- [ ] El device puede enviar el ack por el WebSocket.
- [ ] El panel tiene el botón, indica si la petición se entregó o quedó pendiente, y refresca el mapa cuando llega el fix nuevo.
- [ ] Una conexión sin huella válida o a la ruta de otro device se rechaza.

## Blocked by

- #14
- #16


## Comments by trusted authors

