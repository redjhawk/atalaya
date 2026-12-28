# UC-LOCANTITHEFT-001: Ver el estado del modo antirrobo en la pantalla del locator

Especificación: `docs/specifications/locator-anti-theft-button/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Persona del device, en el device.

## Precondiciones

- El locator está instalado y el device dado de alta con su huella.
- El idioma del device puede ser cualquiera.

## Flujo principal

1. La persona abre el locator desde el lanzador.
2. La pantalla de estado muestra el apartado «Modo antirrobo» (FR-LOCANTITHEFT-001) con la línea «Modo antirrobo:
   consultando…» y sin botón que se pueda pulsar. El locator pide `GET /anti-theft-status/{device}` al device API con
   la identidad del device.
3. Con respuesta `active` `true`, la línea dice «Modo antirrobo: activo hasta HH:MM» (el `ends_at` en la hora local
   del device, 24 horas) y el apartado no muestra ningún botón: no ofrece desactivar ni ninguna otra acción.

## Flujos alternativos

- **A1. Modo inactivo**: con `active` `false`, la línea dice «Modo antirrobo: inactivo» y el botón dice «Activar modo
  antirrobo» (continúa en UC-LOCANTITHEFT-002).
- **A2. Cambio hecho desde el panel**: tras activar o desactivar el modo desde el panel, la persona vuelve a la
  pantalla; al volver a primer plano el locator consulta de nuevo y muestra el estado nuevo. Con la pantalla en primer
  plano el apartado no se actualiza solo, tampoco al llegar el fin.
- **A3. Idioma**: todos los textos del apartado están en español (FR-LOCANTITHEFT-002).
- **A4. Desde el apartado no se desactiva**: con el modo activo la persona busca cómo desactivarlo; no hay botón ni
  texto para ello, y el locator no envía nunca una petición de desactivar ni de renovar (FR-LOCANTITHEFT-015).

## Flujos de error

- **E1. La consulta falla** (sin red, sin respuesta en 15 s, `401`, `5xx` o respuesta que no se entiende): la línea
  dice «Modo antirrobo: no se pudo consultar» y el botón dice «Reintentar». Pulsarlo repite la consulta del paso 2. El
  locator no supone ningún estado ni activa nada (FR-LOCANTITHEFT-011).
- **E2. Consulta en curso**: pulsar de nuevo no envía nada; nunca hay dos peticiones del apartado a la vez.

## Postcondiciones

- La persona sabe si el modo está activo y hasta cuándo, según la última respuesta del server.
- Abrir la pantalla no ha pedido permisos ni cambiado ajustes; el locator no ha escrito en sus logs el fin, la huella ni
  el contenido de las respuestas.

## Requisitos cubiertos

FR-LOCANTITHEFT-001, FR-LOCANTITHEFT-002, FR-LOCANTITHEFT-003, FR-LOCANTITHEFT-004, FR-LOCANTITHEFT-005,
FR-LOCANTITHEFT-006, FR-LOCANTITHEFT-009, FR-LOCANTITHEFT-011, FR-LOCANTITHEFT-012, FR-LOCANTITHEFT-015.
