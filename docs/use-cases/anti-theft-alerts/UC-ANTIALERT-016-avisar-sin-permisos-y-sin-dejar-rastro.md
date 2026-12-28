# UC-ANTIALERT-016: Avisar sin permisos y sin dejar datos personales en los logs

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Locator (device).

## Precondiciones

- Hay un evento por avisar con números guardados.
- Falta `SEND_SMS`, `CALL_PHONE` o `ANSWER_PHONE_CALLS`.

## Flujo principal

1. El locator intenta el aviso.
2. Sin `SEND_SMS`, cada SMS queda `failed` con `no_permission`.
3. Sin `CALL_PHONE`, cada llamada queda `failed` con `no_permission`.
4. El locator envía esos resultados al server y el panel muestra «fallido: sin permiso».
5. El resto del locator funciona igual.

## Flujos alternativos

- **A1. Sin `ANSWER_PHONE_CALLS`**: la llamada se hace igual (`done`) y el locator no puede colgarla; el README lo
  explica.
- **A2. Logs**: en cualquier caso los logs no contienen números de aviso, nombres, textos de SMS ni coordenadas; el
  locator solo guarda la lista de números y los resultados pendientes de enviar.
- **A3. Ningún otro SMS ni llamada** del device se registra.

## Flujos de error

- Fallo de envío por red o modo avión: ver UC-ANTIALERT-013 A6.

## Postcondiciones

- Cada fallo por permiso queda registrado en el panel; no se guarda nada más.

## Requisitos cubiertos

FR-ANTIALERT-055, FR-ANTIALERT-056.
