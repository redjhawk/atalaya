# UC-BURSTRET-003 Registrar una ráfaga antigua o ya purgada

Especificación: `docs/specifications/burst-retention/functional.md`.

## Actor

Device (con su huella registrada).

## Precondiciones

- El device está dado de alta y no revocado.

## Flujo principal

1. El device registra una ráfaga con `ts` de hace 31 días (p. ej. tras estar sin red).
2. El server la acepta como cualquier otra (UC-BURST-001) y el device sube sus archivos (UC-BURST-002).
3. La persona del panel la ve en la página de capturas hasta la siguiente purga.
4. La siguiente purga borra la ráfaga con todos sus archivos (UC-BURSTRET-001).

## Flujos alternativos

- **A1. Registrar otra vez un ID purgado**: el device registra el mismo ID de una ráfaga ya purgada; el server lo
  registra como ráfaga nueva, sin archivos. Si su `ts` sigue superando los 30 días, la siguiente purga la borra de nuevo.
- **A2. Subir un archivo a una ráfaga purgada** sin registrarla de nuevo: el server responde `404`.

## Flujos de error

- Ninguno propio.

## Postcondiciones

- Una ráfaga que ya supera los 30 días no se rechaza al recibirla, pero no sobrevive a la siguiente purga.

## Requisitos cubiertos

FR-BURSTRET-001, FR-BURSTRET-002, FR-BURSTRET-004.
