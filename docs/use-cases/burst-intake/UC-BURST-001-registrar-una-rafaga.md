# UC-BURST-001: Registrar una ráfaga

Especificación: `docs/specifications/burst-intake/functional.md`.

## Actor

Device (a través del locator), identificado por la huella de su certificado de cliente que el edge reenvía en la
cabecera (ADR 0003).

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta con una huella vigente.
- El device ha capturado una ráfaga del modo antirrobo y tiene su fecha y hora y su fix.

## Flujo principal

1. El device envía `POST /bursts/{device}` en el device API con su cabecera de huella y un cuerpo JSON
   `{"id": "burst-demo-0001", "ts": 1700000000000, "fix": {"lat": 40.0, "lon": -3.0, "acc": 12.5, "ts": 1700000000000, "prov": "gps"}}`.
2. El server comprueba la identidad (UC-BURST-003).
3. El server valida el cuerpo: `id` de 1 a 64 caracteres `A-Z a-z 0-9 - _`, `ts` entero mayor que 0, `fix` válido
   según las reglas de un fix del lote.
4. El server registra la ráfaga del device con su `id`, su `ts`, su fix tal como llegaron y el momento de recepción.
5. El server fija el último contacto del device en el momento de recepción.
6. El server responde `200 OK` con `{"id": "burst-demo-0001", "files": []}`.

## Flujos alternativos

- **A1. Ráfaga sin archivos** (paso 6): la ráfaga queda registrada con su fix aunque no llegue ningún archivo.
- **A2. Registro repetido** (paso 4): el `id` ya estaba registrado para el device. No cambia nada: se conservan `ts`,
  fix y momento de recepción de la primera vez, y responde `200` con el estado actual, archivos ya recibidos incluidos.
- **A3. Mismo `id` en otro device o con otras mayúsculas** (paso 4): es otra ráfaga; las demás no cambian.
- **A4. Campos desconocidos** (paso 3): se ignoran y no se guardan.

## Flujos de error

- **E1. Cuerpo inválido** (paso 3): no es JSON, mayor de 64 KiB, sin `id`, `ts` o `fix`, o una regla incumplida (por
  ejemplo `fix.lat` 91). Responde `400 Bad Request` con un mensaje que nombra el primer problema; no se registra nada.
- **E2. Fallo de la base de datos** (pasos 4 a 6): responde `503 Service Unavailable`; no se guarda nada y el device
  puede repetir la petición.

## Postcondiciones

- Éxito: la ráfaga existe para el device con su `ts`, su fix y el momento de recepción; el fix no aparece en el mapa ni
  en la consulta de fixes del panel, ni cambia la última posición; el último contacto del device es el de la
  recepción.
- Error: la ráfaga y sus archivos quedan como estaban y el último contacto no cambia.

## Requisitos cubiertos

FR-BURST-003, FR-BURST-004, FR-BURST-005, FR-BURST-006, FR-BURST-007, FR-BURST-013, FR-BURST-016, FR-BURST-017,
FR-BURST-020.
