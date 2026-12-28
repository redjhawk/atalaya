# UC-ANTIALERT-011: Ver el resultado de los avisos en el panel

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página del modo antirrobo está abierta.

## Flujo principal

1. La página pide `GET /anti-theft/{device}/alerts`.
2. El server responde `200 OK` con los eventos de la activación más reciente, en orden, cada uno con `type`, `at` y
   `recipients` (nombre, número, `sms` y `call` con `status`, `at` y `reason`).
3. La página muestra cada evento con su tipo («Activado», «Renovado», «Desactivado», «Terminado (1 hora sin renovar)»)
   y su hora, y por destinatario el SMS («enviado HH:MM», «pendiente», «fallido: <motivo>», «no enviado: móvil sin
   datos») y la llamada («hecha HH:MM», «pendiente», «fallida: <motivo>», «no hecha: móvil sin datos»).
4. Con la pestaña visible, la página vuelve a pedir el estado y los avisos cada 10 s y los actualiza sin recargar; el
   SMS pasa de «pendiente» a «enviado».

## Flujos alternativos

- **A1. Evento sin destinatarios** (paso 3): «Sin destinatarios».
- **A2. Sin activaciones** (paso 2: `{"activation_id": null, "events": []}`): «Sin activaciones del modo antirrobo».
- **A3. Pestaña oculta** (paso 4): no hace consultas; al volver a verse consulta al momento.
- **A4. Destinatario añadido por un resultado** (paso 2): aparece al final de la lista del evento.

## Flujos de error

- **E1. Falla la carga del estado, de los números o de los avisos**: la página dice qué no se pudo cargar y lo demás
  sigue funcionando.
- **E2. Falla una consulta periódica**: deja lo último cargado e indica que no se pudo actualizar, hasta la siguiente
  que funciona.
- **E3. Device inexistente**: `404` (UC-ANTIALERT-008, E1).

## Postcondiciones

- Nada ha cambiado en el server.

## Requisitos cubiertos

FR-ANTIALERT-023, FR-ANTIALERT-024, FR-ANTIALERT-064, FR-ANTIALERT-065, FR-ANTIALERT-066, FR-ANTIALERT-067.
