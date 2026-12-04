# UC-HIACC-001: Pedir alta precisión en movimiento

Especificación: `docs/specifications/locator-high-accuracy/functional.md` (issue #112).

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de la fuente de
ubicación; el operador comprueba con `dumpsys location` en un shell root qué petición tiene el locator; la persona del
panel ve la traza del día.

## Precondiciones

- El servicio de ubicación funciona en rastreo normal (batería sin estar en modo reducido).
- El device tiene Google Play services, sin ningún one-shot en curso.

## Flujo principal

1. El device pasa a en movimiento: al arrancar el servicio, al pasar de quieto a en movimiento (actividad que no es
   `STILL` o lectura pasiva a 50 m o más) o al llegar tarde el permiso de reconocimiento de actividad (FR-HIACC-001).
2. El locator abre una única petición de alta precisión (`PRIORITY_HIGH_ACCURACY`) con intervalo de como mucho 5 min,
   distancia mínima de 50 m y sin esperar una ubicación precisa (FR-HIACC-001, FR-HIACC-002, FR-HIACC-007).
3. `dumpsys location` muestra una petición de alta precisión de `com.jorge.locator` (FR-HIACC-010).
4. Llegan lecturas con `acc` 8, 150 y 12 m. El locator guarda cada una como punto del rastreo y la entrega a la cola
   offline como en UC-TRACKING-001 (FR-HIACC-004).
5. La petición no cambia con ningún `acc`: sigue siendo la misma, sin terminarla ni abrir otra (FR-HIACC-003).
6. Con red, cada punto llega al server en como mucho 1 min y la traza del día del mapa muestra los puntos sin cambios
   en el panel.
7. Ningún log del locator contiene las coordenadas (FR-HIACC-011).

## Flujos alternativos

- **A1. Volver de rastreo reducido estando en movimiento**: al cargar o llegar al 20 %, la petición de FR-LOWBATT-008
  termina y la sustituye la de alta precisión; nunca hay dos activas (FR-HIACC-001, FR-HIACC-007; UC-LOWBATT-002).
- **A2. Lectura pasiva**: se guarda o no según FR-TRACKING-011 y no cambia la petición (FR-HIACC-003).
- **A3. Sin Google Play services**: la petición en movimiento va a `NETWORK_PROVIDER` de `LocationManager` con el mismo
  intervalo y distancia mínima; nunca al proveedor `gps` (FR-HIACC-009).

## Flujos de error

- **E1. Lectura no válida**: una lectura con proveedor, `lat`, `lon` o `acc` no válidos no se guarda como punto
  (FR-HIACC-004, FR-TRACKING-012).
- **E2. Sin lecturas** (p. ej. sin cielo visible): no hay puntos mientras no lleguen lecturas; la petición sigue hasta
  pasar a quieto o a rastreo reducido.

## Postcondiciones

- En movimiento hay una única petición del rastreo, de alta precisión, y todas las lecturas válidas son puntos.

## Requisitos cubiertos

FR-HIACC-001, FR-HIACC-002, FR-HIACC-003, FR-HIACC-004, FR-HIACC-007, FR-HIACC-009, FR-HIACC-010, FR-HIACC-011.
