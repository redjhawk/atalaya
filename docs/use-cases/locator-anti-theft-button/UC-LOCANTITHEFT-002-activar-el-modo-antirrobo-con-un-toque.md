# UC-LOCANTITHEFT-002: Activar el modo antirrobo con un toque

Especificación: `docs/specifications/locator-anti-theft-button/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Persona del device, en el device.

## Precondiciones

- La pantalla de estado muestra «Modo antirrobo: inactivo» y el botón «Activar modo antirrobo» (UC-LOCANTITHEFT-001, A1).

## Flujo principal

1. La persona toca «Activar modo antirrobo». No hay diálogo de confirmación ni se pide credencial.
2. El locator envía al momento una única petición `POST /anti-theft-status/{device}/activate` al device API con la
   identidad del device.
3. Mientras espera, la línea dice «Modo antirrobo: activando…» y no hay botón que se pueda pulsar.
4. El server responde `201` y el apartado muestra «Modo antirrobo: activo hasta HH:MM» con el `ends_at` de la
   respuesta, sin botón.
5. El server ha registrado la activación con su `ACTIVATED` de `device` (UC-ANTITHEFT-008); la persona del panel la ve
   en el historial.

## Flujos alternativos

- **A1. El modo ya estaba activo en el server** (p. ej. lo activó el panel tras la última consulta): el server responde
  `200` con el fin vigente; el apartado muestra «activo hasta HH:MM» sin botón, sin segunda activación.
- **A2. Pulsar durante la espera**: pulsar de nuevo (o intentar otra acción del apartado) no envía nada; nunca hay dos
  peticiones a la vez.
- **A3. Sin desactivar**: tras activar, el apartado no ofrece desactivar ni renovar; el locator no envía esas
  peticiones. Hasta #140 se desactiva solo desde el panel.

## Flujos de error

- **E1. La activación falla** (sin red, sin respuesta en 15 s, `401`, `5xx` o respuesta que no se entiende): el
  apartado muestra «No se pudo activar el modo antirrobo» junto a «Modo antirrobo: inactivo» y el botón «Activar modo
  antirrobo». No queda nada pendiente: el locator no repite la petición solo, no la guarda, no la mete en la cola
  offline ni la envía después, tampoco al volver la red. La persona puede volver a pulsar.
- **E2. Estado no inventado**: ante el fallo, el locator no muestra el modo como activo (FR-LOCANTITHEFT-011).

## Postcondiciones

- Éxito: el modo está activo en el server por 1 hora desde la activación, registrada como hecha por el device.
- Error: el server no ha recibido nada que activar después; no hay petición pendiente en el locator.
- Los logs del locator no contienen el fin, coordenadas, la huella ni el contenido de las respuestas.

## Requisitos cubiertos

FR-LOCANTITHEFT-007, FR-LOCANTITHEFT-009, FR-LOCANTITHEFT-010, FR-LOCANTITHEFT-011, FR-LOCANTITHEFT-012,
FR-LOCANTITHEFT-015.
