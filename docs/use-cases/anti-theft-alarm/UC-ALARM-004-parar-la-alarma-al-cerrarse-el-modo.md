# UC-ALARM-004: Parar la alarma al cerrarse el modo

Especificación: `docs/specifications/anti-theft-alarm/functional.md` (#199, parte de #142).

## Actor

Server, al cerrarse una activación: por desactivación (UC-ANTITHEFT-003) o por expiración (UC-ANTITHEFT-004), también la
registrada al arrancar el server. Secundario: device (simulado).

## Precondiciones

- La activación tiene una alarma actual en `pending` o `ringing`.

## Flujo principal

1. La activación se cierra.
2. Con la alarma en `pending` y su `SOUND_ALARM` sin entregar, el server anula ese comando (no se entrega nunca) y deja
   la alarma `stopped` con `stop_reason` `mode_ended` y `ended_at` el de la activación (FR-ALARM-019).
3. Con la alarma `ringing`, o `pending` con el `SOUND_ALARM` entregado, el server crea un `STOP_ALARM` con
   `stop_request.by` `server`; la alarma sigue en su estado (FR-ALARM-020).
4. El device confirma con ack `ok`: la alarma pasa a `stopped` con `mode_ended` (FR-ALARM-017), o informa de la parada
   (UC-ALARM-005).
5. El panel muestra «Parada: por fin del modo» y, sin activación vigente, los botones desaparecen (UC-ALARM-007).

## Flujos alternativos

- **A1. Ya hay un `STOP_ALARM` `pending` o `sent`**: no se crea otro y `stop_request` no cambia (FR-ALARM-020).
- **A2. Expiración**: no crea `ANTI_THEFT_CHANGED`, pero sí el `STOP_ALARM` de `server` (FR-ALARM-021).

## Flujos de error

- **E1. Fallo de la base de datos**: el cierre y su efecto en la alarma se guardan juntos; no queda uno sin el otro
  (FR-ALARM-021).

## Postcondiciones

- Ninguna orden de hacer sonar sin entregar sobrevive al cierre; una alarma sonando recibe la orden de parar.

## Requisitos cubiertos

FR-ALARM-019, FR-ALARM-020, FR-ALARM-021, FR-ALARM-017, FR-ALARM-022.
