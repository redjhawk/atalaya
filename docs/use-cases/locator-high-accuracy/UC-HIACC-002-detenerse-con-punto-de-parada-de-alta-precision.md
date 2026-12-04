# UC-HIACC-002: Detenerse con un punto de parada de alta precisión

Especificación: `docs/specifications/locator-high-accuracy/functional.md` (issue #112).

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas; el operador comprueba con
`dumpsys location`.

## Precondiciones

- Rastreo normal, con Google Play services, device en movimiento con la petición de alta precisión de UC-HIACC-001.

## Flujo principal

1. El device pasa a quieto, por `STILL` o por falta de movimiento (UC-TRACKING-002, UC-TRACKING-008).
2. El locator termina la petición en movimiento y pide el punto de parada con alta precisión, sin esperar una ubicación
   precisa; nunca hay dos peticiones activas a la vez (FR-HIACC-005, FR-HIACC-007).
3. Llega la lectura. El locator la guarda como punto aunque esté a menos de 50 m del anterior (FR-HIACC-005,
   FR-TRACKING-007).
4. La petición termina. Quieto, el locator no tiene ninguna petición activa y `dumpsys location` no muestra peticiones
   del locator (FR-HIACC-006, FR-HIACC-010).
5. Al volver a moverse sigue UC-HIACC-001.

## Flujos alternativos

- **A1. Sin Google Play services**: el punto de parada se pide a la ubicación por red, nunca al proveedor `gps`
  (FR-HIACC-009).

## Flujos de error

- **E1. Sin lectura en 30 s** (medidos con el reloj): no se guarda punto de parada y la petición termina; no queda
  ninguna petición activa (FR-HIACC-005, FR-HIACC-006).

## Postcondiciones

- Como mucho una petición de alta precisión de parada, de duración limitada; después ninguna hasta volver a moverse.

## Requisitos cubiertos

FR-HIACC-005, FR-HIACC-006, FR-HIACC-007, FR-HIACC-009, FR-HIACC-010.
