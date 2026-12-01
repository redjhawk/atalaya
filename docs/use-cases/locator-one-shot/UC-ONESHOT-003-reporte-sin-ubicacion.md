# UC-ONESHOT-003: Producir un reporte sin ubicación

Especificación: `docs/specifications/locator-one-shot/functional.md`.

## Actor

Agente (o el operador con un shell root). La persona del device solo ve la notificación.

## Precondiciones

- El agente ha arrancado el servicio de ubicación y el one-shot está en curso (UC-ONESHOT-001, pasos 1 a 3).
- No hay lectura de alta precisión, ni última posición conocida de hasta 2 minutos, ni ubicación por red (por
  ejemplo, la ubicación del device está desactivada o no concedida al locator).

## Flujo principal

1. Como mucho a los 30 s de la petición según el reloj, el locator sabe que no hay lectura de alta precisión a tiempo
   ni ninguna posición en la alternativa (FR-ONESHOT-001, FR-ONESHOT-003).
2. El locator produce un único reporte sin fix, con su muestra: batería (`level`, `charging`) y red (`type` y, con
   `wifi` o `mobile`, `signal` opcional), sin SSID ni otro identificador de red (FR-ONESHOT-005, FR-ONESHOT-006,
   FR-ONESHOT-007).
3. El locator sustituye entera la caché del último fix por exactamente `{ "error": "no_fix" }`; el fix anterior ya no
   está (FR-ONESHOT-009, FR-ONESHOT-010).
4. La notificación vuelve a «Atalaya activo» y el servicio sigue funcionando en reposo (corregido por #30:
   FR-FGSERVICE-012, FR-FGSERVICE-016; sin permiso de ubicación, UC-FGSERVICE-005). El locator no reintenta ni avisa de otra forma a la persona
   del device (FR-ONESHOT-005, FR-ONESHOT-019).

## Flujos alternativos

- **A1. La alta precisión responde sin posición antes de tiempo**: la alternativa se aplica en ese momento; el
  locator espera la ubicación por red como mucho hasta los 30 s y, si no llega, sigue en el paso 2 (FR-ONESHOT-003).

## Flujos de error

- **E1. La caché no se puede escribir**: el reporte sin fix se produce igual y el servicio vuelve igual al reposo; la caché
  conserva su contenido anterior completo (FR-ONESHOT-010, FR-ONESHOT-012).

## Postcondiciones

- Se ha producido exactamente un reporte, sin fix y con una muestra, como mucho 30 s después de la petición.
- `last.json` contiene `{ "error": "no_fix" }` (salvo E1).

## Requisitos cubiertos

FR-ONESHOT-001, FR-ONESHOT-003, FR-ONESHOT-005, FR-ONESHOT-006, FR-ONESHOT-007, FR-ONESHOT-009, FR-ONESHOT-010,
FR-ONESHOT-012, FR-ONESHOT-019.
