# UC-LOCKPANEL-002: Ir entre el listado, el mapa y la página de bloqueo

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- Hay al menos un device dado de alta.

## Flujo principal

1. En el listado de devices, la persona ve en cada entrada el enlace a su mapa y el enlace «Bloqueo» a `/lock/{id}`.
2. Pulsa «Bloqueo» y se abre la página de bloqueo de ese device (UC-LOCKPANEL-001).
3. Pulsa «← Mapa» y vuelve a `/map/{device}` del mismo device.
4. En la página del mapa ve el enlace «Bloqueo» a `/lock/{device}` del mismo device y lo pulsa para volver a la página
   de bloqueo.

## Flujos alternativos

- **A1. Entrada desde el mapa** (paso 1): la persona empieza en el mapa y usa su enlace «Bloqueo» (paso 4).

## Flujos de error

- Ninguno: los enlaces son estáticos; un device inexistente se trata en UC-LOCKPANEL-001 (E3).

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-LOCKPANEL-024, FR-LOCKPANEL-025, FR-LOCKPANEL-026.
