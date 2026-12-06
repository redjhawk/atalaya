# UC-HIACC-003: No usar alta precisión en rastreo reducido

Especificación: `docs/specifications/locator-high-accuracy/functional.md` (issue #112).

## Actor

Locator, sin intervención de nadie. Android da la batería y el reconocimiento de actividad.

## Precondiciones

- Google Play services disponible y device en movimiento.

## Flujo principal

1. El rastreo está en normal con la petición de alta precisión (UC-HIACC-001) y la batería baja de 15 % sin cargar.
2. El locator pasa a rastreo reducido: termina la petición de alta precisión y la sustituye por la de FR-LOWBATT-008
   (precisión equilibrada, cada 15 min); no quedan dos activas (FR-HIACC-007, FR-HIACC-008, UC-LOWBATT-001).
3. Llega una lectura con `acc` 150: se guarda y no cambia la petición (FR-HIACC-008).
4. El device se detiene: el punto de parada se pide con precisión equilibrada, nunca con alta precisión
   (FR-HIACC-008, UC-LOWBATT-003).
5. Al cargar o llegar al 20 %, el rastreo vuelve a normal y, estando en movimiento, la petición es de alta precisión
   (FR-HIACC-001, UC-LOWBATT-002).

## Flujos alternativos

- **A1. Arrancar con batería baja**: el servicio arranca ya en reducido y nunca pide alta precisión (UC-LOWBATT-004).

## Flujos de error

Ninguno.

## Postcondiciones

- En rastreo reducido ninguna petición del locator es de alta precisión.

## Requisitos cubiertos

FR-HIACC-001, FR-HIACC-007, FR-HIACC-008, FR-HIACC-010.
