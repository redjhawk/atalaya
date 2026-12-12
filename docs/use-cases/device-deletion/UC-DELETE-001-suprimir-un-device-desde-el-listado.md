# UC-DELETE-001 Suprimir un device desde el listado

Especificación: `docs/specifications/device-deletion/functional.md`.

## Actor

Operador, en el panel tras el login del edge.

## Precondiciones

- Existe un device, p. ej. `phone-1` con nombre «Móvil de ejemplo», con fixes, muestras y comandos.
- Su último contacto es de hace más de 7 días (p. ej. 8 días): es suprimible.
- Otro device, `phone-2`, tiene datos propios.

## Flujo principal

1. El operador abre el listado de devices (`GET /`). `GET /devices` devuelve `deletable: true` para `phone-1`.
2. La entrada de `phone-1` muestra la acción **Suprimir**.
3. El operador pulsa **Suprimir**. No se borra nada todavía.
4. El panel muestra una confirmación con el nombre «Móvil de ejemplo» (como texto), el aviso de que se borran todos
   sus datos y no se puede deshacer, y el recordatorio de revocar su certificado en Cloudflare.
5. El operador confirma. El panel envía `POST /devices/phone-1/delete` y la acción de ese device deja de poder
   pulsarse mientras espera.
6. El server borra en una sola transacción el alta, la huella, los fixes, las muestras, los comandos y sus acks de
   `phone-1`, cierra su conexión de comandos si la tiene y responde `204`.
7. El panel recarga el listado: `phone-1` ya no aparece. Su mapa responde que el device no existe.

## Flujos alternativos

- **A1 Cancelar**: en el paso 4 el operador cancela. No se envía ninguna petición y el listado no cambia.
- **A2 Sin conexión de comandos**: en el paso 6 el device no tiene conexión abierta; no hay nada que cerrar.

## Flujos de error

- **E1 Fallo de la base de datos**: la supresión falla a mitad. El server responde `503`, no cambia nada y el
  device conserva todos sus datos. El panel muestra «No se ha podido suprimir el device.» y recarga el listado, donde
  el device sigue.
- **E2 Otra respuesta o error de red**: el panel muestra el mismo mensaje y recarga el listado.
- **E3 Dejó de ser suprimible**: el device contactó entre la carga del listado y la confirmación. El server
  responde `409`, el panel muestra el mensaje de E1 y recarga el listado, donde el device ya no muestra **Suprimir**.

## Postcondiciones

- Éxito: el server no guarda ninguna fila de `phone-1` en ninguna tabla. Los datos de `phone-2` no cambian.
- Error o cancelación: el device y todos sus datos siguen como estaban.

## Requisitos cubiertos

FR-DELETE-003, FR-DELETE-005, FR-DELETE-006, FR-DELETE-007, FR-DELETE-009, FR-DELETE-012, FR-DELETE-013,
FR-DELETE-014, FR-DELETE-016, FR-DELETE-018, FR-DELETE-020, FR-DELETE-021, FR-DELETE-022, FR-DELETE-023,
FR-DELETE-024, FR-DELETE-025.
