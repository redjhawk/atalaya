# UC-LOCCONTACTS-005: No sincronizar sin el permiso de la agenda

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Locator.

## Precondiciones

- El locator no tiene concedido `READ_CONTACTS`.

## Flujo principal

1. Llega un motivo de sincronización (arranque, cambio de la agenda o 24 horas).
2. El locator comprueba el permiso, no lo tiene y no lee la agenda.
3. No hace ninguna petición a `/contacts/{device}/sync` (nunca envía una lista vacía por falta de permiso) y no
   reintenta.
4. La persona del device no ve ningún mensaje; el resto del locator funciona igual.

## Flujos alternativos

- **A1. El permiso se concede después** (paso 1): el operador lo concede con root; el locator sincroniza en el
  siguiente arranque del servicio o a las 24 horas.
- **A2. Permiso concedido y agenda sin entradas**: se envía `{"contacts": []}`.

## Flujos de error

- Ninguno.

## Postcondiciones

- La foto del server no cambia; no hay envíos ni reintentos pendientes por falta de permiso.

## Requisitos cubiertos

FR-LOCCONTACTS-018, FR-LOCCONTACTS-019, FR-LOCCONTACTS-022.
