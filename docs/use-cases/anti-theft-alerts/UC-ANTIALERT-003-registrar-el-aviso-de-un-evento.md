# UC-ANTIALERT-003: Registrar el aviso de cada evento del modo antirrobo

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel (o el propio server, en la expiración).

## Precondiciones

- El device está dado de alta, con o sin números de aviso.

## Flujo principal

1. La persona activa, renueva o desactiva el modo antirrobo (`FR-ANTITHEFT`), o el server expira la activación al
   llegar el fin (también al arrancar).
2. El server registra el evento (`ACTIVATED`, `RENEWED`, `DEACTIVATED` o `EXPIRED`) con las mismas respuestas y el mismo
   objeto activación de seis campos de siempre.
3. El server fija como destinatarios del evento los números de aviso guardados en ese momento, con su nombre y en su
   orden, cada uno con el SMS y la llamada en `pending`.
4. El server crea un comando `RELOAD_ANTI_THEFT` para el device.
5. El comando se entrega, se envía y se confirma con las reglas de cualquier comando.

## Flujos alternativos

- **A1. Sin números** (paso 3): el evento se registra igual, sin destinatarios, y no queda en `pending` del device. El
  ciclo no cambia.
- **A2. Activar con una activación vigente** (`200`): no hay evento, ni aviso, ni comando.
- **A3. Lista cambiada después** (paso 3): los eventos ya registrados conservan sus destinatarios.
- **A4. Comando pendiente** (paso 4): no se crea otro `RELOAD_ANTI_THEFT` si ya hay uno en `pending`.
- **A5. Sin forma de suprimir el aviso**: ni el panel ni el device API tienen ruta que lo desactive o se lo salte.

## Flujos de error

- Los de `FR-ANTITHEFT` (`404`, `409`, `503`) no cambian.

## Postcondiciones

- El evento queda registrado con sus destinatarios y hay un `RELOAD_ANTI_THEFT` para el device.

## Requisitos cubiertos

FR-ANTIALERT-007, FR-ANTIALERT-008, FR-ANTIALERT-009, FR-ANTIALERT-021, FR-ANTIALERT-022, FR-ANTIALERT-027,
FR-ANTIALERT-028.
