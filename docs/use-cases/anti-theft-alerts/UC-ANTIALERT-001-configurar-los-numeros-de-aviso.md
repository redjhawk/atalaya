# UC-ANTIALERT-001: Configurar los números de aviso de un device

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta.

## Flujo principal

1. La persona pide `GET /anti-theft/{device}/alert-numbers` en el panel y recibe `200 OK` con `{"numbers": []}`.
2. La persona envía `PUT /anti-theft/{device}/alert-numbers` con «Ejemplo A» `600 000 000` y «Ejemplo B»
   `06 00 00 00 00`.
3. El server convierte cada número a E.164 (`+34600000000`, `+33600000000`), recorta los nombres y sustituye la lista
   entera, en ese orden.
4. El server crea un comando `RELOAD_ANTI_THEFT` para el device.
5. El server responde `200 OK` con la lista guardada.
6. La persona vuelve a pedir la lista y recibe la misma, en E.164 y en ese orden.

## Flujos alternativos

- **A1. Otro orden** (paso 2): la lista enviada con «Ejemplo B» primero se guarda en ese orden, que es el de las
  llamadas.
- **A2. Formas admitidas** (paso 3): `+34 600 000 000`, `0034 600 000 000`, `+33 6 00 00 00 00`,
  `0033 6 00 00 00 00` y `07 00 00 00 00` (→ `+33700000000`).
- **A3. Lista vacía** (paso 2): deja el device sin números.
- **A4. Otro device**: su lista no cambia (FR-ANTIALERT-001).
- **A5. Comando pendiente** (paso 4): si el device ya tiene un `RELOAD_ANTI_THEFT` en `pending`, no se crea otro.

## Flujos de error

- Lista inválida: ver UC-ANTIALERT-002.

## Postcondiciones

- La lista del device es exactamente la enviada, en E.164.
- Los eventos ya registrados conservan sus destinatarios.

## Requisitos cubiertos

FR-ANTIALERT-001, FR-ANTIALERT-002, FR-ANTIALERT-003, FR-ANTIALERT-004, FR-ANTIALERT-011, FR-ANTIALERT-012,
FR-ANTIALERT-015, FR-ANTIALERT-016, FR-ANTIALERT-017, FR-ANTIALERT-020, FR-ANTIALERT-028.
