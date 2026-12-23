# UC-LOCCONTACTS-004: Reintentar la sincronización sin red

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Locator.

## Precondiciones

- El locator tiene el permiso `READ_CONTACTS`; hay un motivo de sincronización (arranque, cambio o 24 horas).

## Flujo principal

1. El locator intenta la sincronización y falla: no hay red, no hay respuesta o el server responde distinto de `200`
   (p. ej. `503`).
2. El locator programa un reintento a los 30 s.
3. Si el reintento falla, la espera se dobla: 60 s, 120 s… hasta un máximo de 30 min.
4. El reintento lee la agenda en ese momento y envía la foto actual, no la leída antes.
5. El server responde `200`; la espera vuelve a 30 s.

## Flujos alternativos

- **A1. Vuelve la red con un reintento pendiente** (paso 2 o 3): el locator sincroniza en seguida, sin esperar a que
  acabe la espera.
- **A2. Cambio de la agenda con un reintento pendiente** (paso 2 o 3): tras 10 s sin otro cambio se hace la
  sincronización de UC-LOCCONTACTS-001, que sustituye al reintento.
- **A3. Sin alta** (paso 1): se trata como cualquier otro fallo y se reintenta con la misma espera.

## Flujos de error

- **E1. Se pierde el permiso durante la espera** (paso 4): no se lee la agenda ni se envía nada y no se reintenta
  (UC-LOCCONTACTS-005).

## Postcondiciones

- Los envíos de la agenda no entran en la cola offline ni afectan al rastreo, los fixes one-shot, la conexión de
  comandos ni el kiosko de reloj.
- La persona del device no ve ningún mensaje.

## Requisitos cubiertos

FR-LOCCONTACTS-013, FR-LOCCONTACTS-015, FR-LOCCONTACTS-016, FR-LOCCONTACTS-017, FR-LOCCONTACTS-022.
