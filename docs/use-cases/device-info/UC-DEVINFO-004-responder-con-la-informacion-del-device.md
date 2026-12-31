# UC-DEVINFO-004: Responder con la información del device

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Device (simulado), identificado por la huella que reenvía el edge (ADR 0003).

## Precondiciones

- Hay una petición del device en `pending`.

## Flujo principal

1. El device envía `POST /device-info/{device}/replies` con `request_id`, `battery`, `network`, `operator`, `sim` e
   `imei`.
2. El server guarda una respuesta con `received_at` la hora de la petición HTTP, `activation_id` la activación vigente
   en ese instante y los datos enviados; los que faltan, `null` (FR-DEVINFO-002, FR-DEVINFO-016).
3. La petición pasa a `answered` con `ended_at` esa hora, y el server responde `201 Created` con la respuesta. El IMEI,
   el ICCID y el número se guardan y devuelven completos (FR-DEVINFO-003).
4. Si el comando seguía `pending`, queda anulado: no se entrega y su ack recibe `404` (FR-DEVINFO-016).
5. La respuesta no cambia el último contacto, el estado del device, las muestras ni los fixes (FR-DEVINFO-023), y no
   manda SMS ni llamadas (FR-DEVINFO-022).

## Flujos alternativos

- **A1. Sin activación vigente** (p. ej. 3 horas después, con el modo terminado): se guarda con `activation_id` `null`,
  en el historial general, y pasa a ser la última información (FR-DEVINFO-017).
- **A2. Dato que falta o `null`** (p. ej. sin ICCID): se guarda `null`; el panel lo muestra «no disponible»
  (FR-DEVINFO-002).
- **A3. Reintento con la petición ya `answered`**: `200 OK` con la respuesta ya guardada; no guarda otra aunque el
  cuerpo cambie (FR-DEVINFO-018).
- **A4. Dos peticiones, una por device**: no se afectan entre sí (FR-DEVINFO-029).

## Flujos de error

- **E1. Cuerpo inválido** (no JSON, `request_id` no entero ≥ 1, tipo o valor no permitido, texto vacío o demasiado
  largo, `generation` sin `type` `mobile`, `iccid` o `number` con `inserted` `false`): `400`; no cambia nada. Se valida
  antes de buscar la petición (FR-DEVINFO-019, FR-DEVINFO-020).
- **E2. `request_id` inexistente o de otro device**: `404`, idéntico en ambos casos (FR-DEVINFO-020).
- **E3. Petición en `error`**: `409`; no cambia nada (FR-DEVINFO-018).
- **E4. Identidad incorrecta** (sin huella, desconocida, de otro device, device inexistente o revocado): `401`,
  idéntico al de `POST /telemetry/{device}`, antes de mirar el cuerpo (FR-DEVINFO-020).
- **E5. Fallo de la base de datos**: `503`; no queda una respuesta con la petición en `pending` ni una petición
  `answered` sin respuesta (FR-DEVINFO-030).

## Postcondiciones

- La petición está `answered` con su respuesta guardada, que es la última información.

## Requisitos cubiertos

FR-DEVINFO-002, FR-DEVINFO-003, FR-DEVINFO-016 a FR-DEVINFO-020, FR-DEVINFO-022, FR-DEVINFO-023, FR-DEVINFO-029,
FR-DEVINFO-030.
