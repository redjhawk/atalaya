# UC-HYBRID-001: Pasar a alta precisión cuando la precisión es mala

Especificación: `docs/specifications/locator-hybrid-accuracy/functional.md` (issue #84).

## Actor

Locator, sin intervención de nadie. Android da el reconocimiento de actividad y las lecturas de la fuente de ubicación
con su `acc`; el operador comprueba con `dumpsys location` en un shell root qué petición tiene el locator; la persona
del panel ve la traza del día.

## Precondiciones

- El servicio de ubicación funciona y el device está en movimiento con la petición en movimiento de precisión
  equilibrada (UC-TRACKING-001, FR-HYBRID-001).
- El device tiene Google Play services, sin ningún one-shot en curso.
- La persona del device va en coche por una carretera sin Wi-Fi cerca: la ubicación por red solo tiene celdas.

## Flujo principal

1. Llega una lectura de la petición en movimiento con `acc` 40 m. El locator la guarda como punto del rastreo y la
   petición sigue en precisión equilibrada (FR-HYBRID-002, FR-HYBRID-005).
2. Llega una lectura de la petición en movimiento con `acc` 150 m: es una lectura con mala precisión.
3. El locator la guarda como punto del rastreo, como cualquier otra lectura válida (FR-HYBRID-005, FR-TRACKING-005,
   FR-TRACKING-012), y entra en la cola offline como en UC-TRACKING-001, pasos 5 y 6.
4. El locator termina la petición de precisión equilibrada y abre una de alta precisión (`PRIORITY_HIGH_ACCURACY`): en
   ningún momento hay dos peticiones activas del rastreo (FR-HYBRID-002, FR-HYBRID-007).
5. La petición de alta precisión tiene el mismo intervalo (como mucho 5 min) y la misma distancia mínima (50 m) que la
   de precisión equilibrada y no espera una ubicación precisa (`waitForAccurateLocation` desactivado) (FR-HYBRID-004).
   La cuenta de lecturas con buena precisión empieza en cero (FR-HYBRID-003).
6. `dumpsys location` muestra una petición de alta precisión de `com.jorge.locator` (FR-HYBRID-008).
7. Las lecturas siguientes llegan con pocos metros de error; cada una se guarda como punto y se envía como en
   UC-TRACKING-001, y la traza del día del mapa ya no salta cientos de metros (FR-HYBRID-005).
8. El log del cambio de precisión, si lo hay, nombra la precisión nueva y el `acc`, nunca las coordenadas
   (FR-HYBRID-009).
9. La notificación sigue diciendo «Rastreo activo».

## Flujos alternativos

- **A1. `acc` en el límite**: en el paso 2 la lectura llega con `acc` 100 m (o cualquier valor de 100 m o menos). Se
  guarda como punto y la petición sigue en precisión equilibrada (FR-HYBRID-002).
- **A2. Lectura pasiva con mala precisión**: en lugar del paso 2 llega una lectura pasiva con `acc` mayor que 100 m. Se
  guarda o no según FR-TRACKING-011, pero no cuenta: la petición sigue en precisión equilibrada (Exclusiones de
  `FR-HYBRID`, UC-TRACKING-003).
- **A3. Sin Google Play services**: la petición en movimiento va a `NETWORK_PROVIDER` y, en el paso 4, el locator la
  sustituye por una a `GPS_PROVIDER` de `LocationManager` con el mismo intervalo y la misma distancia mínima. Sin
  reconocimiento de actividad el device nunca pasa a quieto, así que la alta precisión solo termina por UC-HYBRID-002
  (FR-HYBRID-002, FR-HYBRID-004, FR-TRACKING-010).
- **A4. El device pasa a quieto en alta precisión**: sigue UC-HYBRID-003.
- **A5. Vuelve la buena precisión**: sigue UC-HYBRID-002.

## Flujos de error

- **E1. Lectura no válida**: una lectura con proveedor o `lat`, `lon` o `acc` no válidos no se guarda como punto ni
  cambia la precisión (FR-TRACKING-012).
- **E2. La alta precisión no da lecturas** (p. ej. sin cielo visible): no hay puntos mientras no haya lecturas; la
  petición sigue en alta precisión hasta pasar a quieto (UC-HYBRID-003) o hasta 3 lecturas seguidas con buena
  precisión (UC-HYBRID-002) (FR-HYBRID-008, FR-TRACKING-005).

## Postcondiciones

- La lectura con mala precisión y todas las siguientes son puntos del rastreo y llegan al server como fixes normales.
- El locator tiene una única petición del rastreo, de alta precisión, mientras el device sigue en movimiento.

## Requisitos cubiertos

FR-HYBRID-001, FR-HYBRID-002, FR-HYBRID-003, FR-HYBRID-004, FR-HYBRID-005, FR-HYBRID-007, FR-HYBRID-008,
FR-HYBRID-009.
