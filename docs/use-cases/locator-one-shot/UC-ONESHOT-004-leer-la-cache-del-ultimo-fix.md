# UC-ONESHOT-004: Leer la caché del último fix

Especificación: `docs/specifications/locator-one-shot/functional.md`.

## Actor

Agente (o el operador con un shell root).

## Precondiciones

- El locator ha terminado al menos un one-shot (UC-ONESHOT-001, UC-ONESHOT-002 o UC-ONESHOT-003), o hay uno en curso.

## Flujo principal

1. El agente lee con root `/data/data/com.jorge.locator/files/last.json` (FR-ONESHOT-008).
2. Si el último reporte tenía fix, obtiene un objeto JSON con exactamente `lat`, `lon`, `acc`, `ts` y `prov`, por
   ejemplo con valores ficticios `{ "lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps" }`
   (FR-ONESHOT-008).
3. El agente usa esos valores (su uso queda fuera de esta especificación).

## Flujos alternativos

- **A1. Último reporte sin fix**: el agente obtiene exactamente `{ "error": "no_fix" }`, sin el fix anterior
  (FR-ONESHOT-009).
- **A2. Lectura durante una escritura**: el agente lee mientras el locator escribe. Obtiene el contenido completo de la
  escritura anterior o el de la nueva, nunca un fichero a medias ni vacío (FR-ONESHOT-010).

## Flujos de error

- **E1. Lectura sin root**: otra app sin root intenta leer la caché y no puede: está en el almacenamiento privado del
  locator (FR-ONESHOT-011).

## Postcondiciones

- La caché no cambia por la lectura.

## Requisitos cubiertos

FR-ONESHOT-008, FR-ONESHOT-009, FR-ONESHOT-010, FR-ONESHOT-011.
