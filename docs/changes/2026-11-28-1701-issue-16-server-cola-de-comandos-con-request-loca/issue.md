# Issue #16 [#2] Server: cola de comandos con REQUEST_LOCATION, consulta y ack

## Parent

#2

## What to build

Desde el panel se puede pedir un fix fresco. La petición queda como comando pendiente; el device la recoge por HTTP y confirma con un ack. Es la vía de respaldo que funciona sin WebSocket.

Toca la identificación del device: el PR requiere aprobación humana (`AGENTS.md`).

## Acceptance criteria

- [ ] `POST /locations/{device}/refresh` en el listener del panel crea un comando `REQUEST_LOCATION` pendiente.
- [ ] `GET /commands/{device}` devuelve al device autenticado sus comandos pendientes y los marca como enviados.
- [ ] `POST /commands/{device}/ack` deja el comando en ok o error.
- [ ] Pedir una actualización cuando ya hay una pendiente no acumula comandos duplicados.
- [ ] Un device no puede ver ni confirmar comandos de otro, y las peticiones sin huella válida se rechazan.
- [ ] El formato de comando y de ack queda documentado en `server/README.md`.

## Blocked by

- #12


## Comments by trusted authors

