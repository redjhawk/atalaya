# UC-LOCCONTACTS-002: Normalizar los números con la región de la política

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Locator.

## Precondiciones

- Una sincronización de la agenda empieza (cualquier motivo de FR-LOCCONTACTS-010, 011 o 012).

## Flujo principal

1. El locator pide `GET /policies/{device}/call` antes de leer la agenda.
2. El server responde `200` con la política; su `default_region` (p. ej. `US`) pasa a ser la región por defecto vigente
   y se conserva tras reiniciar el locator o el device.
3. El locator normaliza cada número de la agenda a E.164 con esa región para los números sin prefijo internacional.
   Con región `US`, `555 555 0101` se envía como `+15555550101`.
4. Los números que se pueden normalizar se envían, aunque no estén asignados (p. ej. `+15555550101`).

## Flujos alternativos

- **A1. Política no disponible** (paso 2): sin red, sin respuesta o respuesta distinta de `200`. La sincronización sigue
  con la región por defecto vigente: la última obtenida o `ES` si nunca se obtuvo.
- **A2. Ejemplos con región `ES`** (paso 3): `600 000 001` → `+34600000001`, `+1 555-555-0101` → `+15555550101`,
  `0034 600 000 002` → `+34600000002`.

## Flujos de error

- **E1. Número que no se puede normalizar** (paso 3): `abc`, `12` o un código de servicio como `*123#`. No se envía y no
  impide enviar las demás entradas del contacto ni de la agenda.

## Postcondiciones

- Todo número enviado es E.164 válido; la región por defecto vigente es la de la última política obtenida con `200`.

## Requisitos cubiertos

FR-LOCCONTACTS-007, FR-LOCCONTACTS-008, FR-LOCCONTACTS-009.
