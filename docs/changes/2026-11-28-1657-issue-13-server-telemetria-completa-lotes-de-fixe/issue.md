# Issue #13 Server: telemetría completa, lotes de fixes e idempotencia

## Parent

#2

## What to build

El device envía en una sola petición varios fixes acumulados junto con su batería y su estado de red, y puede reenviarla tras un ack perdido sin crear duplicados. Es lo que hace segura la cola offline del locator.

## Acceptance criteria

- [ ] `POST /telemetry/{device}` acepta varios fixes en una petición y los guarda todos.
- [ ] La petición acepta y guarda batería (nivel, cargando) y red (WiFi o datos, señal).
- [ ] Cada fix y cada muestra llevan un ID generado por el device; reenviar uno ya recibido no lo duplica y devuelve la misma respuesta que la primera vez.
- [ ] Un lote con parte de los IDs ya recibidos guarda solo los nuevos.
- [ ] Un cuerpo inválido se rechaza con un error claro y sin guardar nada a medias.
- [ ] El formato del cuerpo queda documentado en `server/README.md` como contrato para el locator.

## Blocked by

- #12


## Comments by trusted authors

### redjhawk at 2026-11-29T10:58:14Z

PUedes continuar, las issues que bloquean ya están hechas

### redjhawk at 2026-11-29T10:59:21Z

Puedes volver a intentarlo ?

### redjhawk at 2026-11-29T11:47:40Z

continua

