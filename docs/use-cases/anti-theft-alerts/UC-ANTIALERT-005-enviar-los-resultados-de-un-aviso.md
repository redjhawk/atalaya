# UC-ANTIALERT-005: El device envía los resultados de un aviso

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Device (a través del locator), con su huella en el device API.

## Precondiciones

- Existe un evento del device, por ejemplo un `ACTIVATED` con «Ejemplo A» y «Ejemplo B» como destinatarios.

## Flujo principal

1. El device envía `POST /anti-theft-alerts/{device}/results` con `activation_id`, `type`, `at` y `results`: para
   «Ejemplo B» `sms` `sent` con su hora.
2. El server identifica el evento y fija el SMS de ese número; lo demás sigue igual.
3. El server responde `200 OK` con el evento (`type`, `at`, `recipients`).
4. El evento deja de estar en `pending` del device.
5. El device envía después la llamada de «Ejemplo B» `done` y, para «Ejemplo A», `sms` `sent` y `call` `failed` por
   `no_service`. El panel muestra esos estados, horas y motivo.

## Flujos alternativos

- **A1. Repetir el mismo resultado** (paso 1): deja lo mismo.
- **A2. Número que no es destinatario** (paso 2): se añade al final de `recipients` con el nombre recibido y
  `pending` en lo que no trae.
- **A3. Solo `call` o los dos** (paso 1): se fija solo lo que trae.

## Flujos de error

- **E1. Cuerpo inválido** (estado `pending`, `failed` sin motivo válido, número no E.164, ni `sms` ni `call`): `400`;
  no cambia nada.
- **E2. Evento inexistente en ese device**: `404 Not Found`.
- **E3. Identidad no válida**: `401 Unauthorized`.
- **E4. Fallo de la base de datos**: `503`; nada queda a medias.

## Postcondiciones

- Los resultados aceptados son visibles en el panel por evento y por número.

## Requisitos cubiertos

FR-ANTIALERT-024, FR-ANTIALERT-032, FR-ANTIALERT-033, FR-ANTIALERT-034, FR-ANTIALERT-035.
