# UC-ATTRACK-008: Rastrear con el proveedor `gps` sin Google Play services

Especificación: `docs/specifications/locator-anti-theft-tracking/functional.md` (issue #146).

## Actor

Locator, sin intervención de nadie.

## Precondiciones

- El device no tiene Google Play services.
- El locator tiene una activación conocida y la batería no está por debajo del 5 % sin cargar.

## Flujo principal

1. El locator entra en rastreo de alta frecuencia (UC-ATTRACK-001).
2. La única petición de ubicación del rastreo va al proveedor `gps` de la plataforma, con intervalo de 30 s y distancia
   mínima 0 m (FR-ATTRACK-029).
3. Cada lectura se guarda como punto y se envía como en UC-ATTRACK-002; el reconocimiento de actividad no cambia la
   petición (FR-ATTRACK-009, FR-ATTRACK-010).
4. Al salir de alta frecuencia, la petición `gps` termina antes o al abrir la del modo siguiente (FR-ATTRACK-029).

## Flujos alternativos

- **A1. Rastreo reducido por batería** (4 % sin cargar con activación): no se usa el proveedor `gps`; sigue
  FR-LOWBATT-009 (FR-ATTRACK-029).
- **A2. Fuera de la activación**: sigue FR-HIACC-009; el proveedor `gps` nunca se usa (FR-ATTRACK-029).

## Flujos de error

- Ninguno propio; si no hay lecturas, no hay puntos.

## Postcondiciones

- El proveedor `gps` solo se pide durante el rastreo de alta frecuencia sin Google Play services.

## Requisitos cubiertos

FR-ATTRACK-029, FR-ATTRACK-009, FR-ATTRACK-010.
