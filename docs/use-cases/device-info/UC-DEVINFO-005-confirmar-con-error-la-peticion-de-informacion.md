# UC-DEVINFO-005: Confirmar con error la petición de información

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Device (simulado).

## Precondiciones

- Hay una petición `pending` con su `REQUEST_DEVICE_INFO` entregado.

## Flujo principal

1. El device confirma el comando con ack `error`.
2. La petición pasa a `error` con `ended_at` la hora del ack (FR-DEVINFO-021).
3. La página muestra «Información: el device no pudo darla» y sigue mostrando la última información.
4. Con el modo vigente, «Pedir información» puede crear otra petición (UC-DEVINFO-002).

## Flujos alternativos

- **A1. Ack `ok`**: no cambia la petición, que sigue `pending` hasta la respuesta (FR-DEVINFO-021).
- **A2. Ack de un comando cuya petición ya está `answered` o `error`**: sigue las reglas del ack para el comando, pero
  no cambia la petición (FR-DEVINFO-021).

## Flujos de error

- **E1. Fallo de la base de datos**: `503`; el ack no cambia el comando sin la petición ni al revés (FR-DEVINFO-030).

## Postcondiciones

- La petición queda en `error` (o sin cambios con ack `ok`).

## Requisitos cubiertos

FR-DEVINFO-021, FR-DEVINFO-030.
