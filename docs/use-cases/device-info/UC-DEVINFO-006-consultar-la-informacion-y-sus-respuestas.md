# UC-DEVINFO-006: Consultar la información y sus respuestas

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143).

## Actor

Persona del panel, con su sesión.

## Precondiciones

- El device existe. Puede no tener peticiones ni respuestas.

## Flujo principal

1. Pide `GET /anti-theft/{device}/device-info`.
2. El server responde `200` con `{"request": <petición actual>, "reply": <última información>}`; cada uno es `null` si
   no hay (FR-DEVINFO-024).
3. Pide `GET /anti-theft/{device}/device-info/replies`.
4. El server responde `200` con `{"replies": [...]}`: todas las respuestas del device, de la más reciente a la más
   antigua, cada una con su `activation_id` (`null` en el historial general); sin respuestas, `[]`
   (FR-DEVINFO-025). Cada lectura queda en el historial del modo si estaba activo al recibirla, y si no, en el general.
5. Lo devuelto coincide con la última respuesta de «Pedir información», de la activación y del device, y con el efecto
   de los acks aceptados (FR-DEVINFO-026). El objeto activación sigue con sus seis campos (FR-DEVINFO-027).

## Flujos alternativos

- **A1. Modo desactivado**: la última información sigue disponible (FR-DEVINFO-024).
- **A2. Consulta sin efectos**: no cambia nada y no tiene en cuenta la cabecera de huella.

## Flujos de error

- **E1. Device inexistente**: `404` (FR-DEVINFO-028).
- **E2. Fallo de la base de datos**: `503` (FR-DEVINFO-030).

## Postcondiciones

- Ninguna: son consultas.

## Requisitos cubiertos

FR-DEVINFO-024 a FR-DEVINFO-030.
