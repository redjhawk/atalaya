# UC-HYBRID-002: Volver a precisión equilibrada cuando la precisión vuelve a ser buena

Especificación: `docs/specifications/locator-hybrid-accuracy/functional.md` (issue #84).

## Actor

Locator, sin intervención de nadie. Android da las lecturas de la fuente de ubicación con su `acc`; el operador
comprueba con `dumpsys location` en un shell root qué petición tiene el locator.

## Precondiciones

- El device está en movimiento y el locator tiene la petición de alta precisión de UC-HYBRID-001, con la cuenta de
  lecturas con buena precisión en cero.

## Flujo principal

1. Llega una lectura de la petición en movimiento con `acc` 10 m: buena precisión. El locator la guarda como punto y la
   cuenta pasa a 1 (FR-HYBRID-003, FR-HYBRID-005).
2. Llega otra con `acc` 12 m: se guarda y la cuenta pasa a 2.
3. Llega otra con `acc` 9 m: se guarda y la cuenta llega a 3.
4. El locator termina la petición de alta precisión y abre una de precisión equilibrada con el intervalo y la
   distancia mínima de FR-TRACKING-004; en ningún momento hay dos peticiones activas del rastreo (FR-HYBRID-003,
   FR-HYBRID-007).
5. `dumpsys location` ya no muestra una petición de alta precisión de `com.jorge.locator` (FR-HYBRID-008).
6. El rastreo sigue como en UC-TRACKING-001; si vuelve a llegar una lectura con mala precisión, sigue UC-HYBRID-001
   desde el paso 2.

## Flujos alternativos

- **A1. Lectura intermedia que no es buena**: en alta precisión llegan lecturas con `acc` 10, 80, 12 y 9 m. La de 80 m
  se guarda como punto y vuelve a poner la cuenta en cero; la petición sigue en alta precisión y solo vuelve a
  precisión equilibrada tras la tercera lectura seguida con `acc` ≤ 50 m, la siguiente a la de 9 m (FR-HYBRID-003).
- **A2. Lecturas pasivas con buena precisión**: se guardan o no según FR-TRACKING-011, pero no cuentan: la petición
  sigue en alta precisión (Exclusiones de `FR-HYBRID`).
- **A3. Lectura con `acc` igual a 50 m**: es buena precisión y cuenta (FR-HYBRID-003).
- **A4. Sin Google Play services**: en el paso 4 la petición a `GPS_PROVIDER` se sustituye por una a
  `NETWORK_PROVIDER` (FR-TRACKING-004).
- **A5. El device pasa a quieto antes de la tercera lectura buena**: sigue UC-HYBRID-003.

## Flujos de error

- **E1. Lectura no válida**: no se guarda como punto ni cuenta (FR-TRACKING-012).

## Postcondiciones

- El locator tiene una única petición del rastreo, de precisión equilibrada.
- Todas las lecturas del flujo son puntos del rastreo.

## Requisitos cubiertos

FR-HYBRID-003, FR-HYBRID-005, FR-HYBRID-007, FR-HYBRID-008.
