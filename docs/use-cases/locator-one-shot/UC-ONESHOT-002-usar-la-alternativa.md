# UC-ONESHOT-002: Usar la alternativa cuando no hay fix de alta precisión a tiempo

Especificación: `docs/specifications/locator-one-shot/functional.md`.

## Actor

Agente (o el operador con un shell root). La persona del device solo ve la notificación.

## Precondiciones

- El agente ha arrancado el servicio de ubicación y el one-shot está en curso (UC-ONESHOT-001, pasos 1 a 3).
- La fuente de alta precisión no da una lectura (interior, arranque en frío).

## Flujo principal

1. Pasan 30 s desde la petición según el reloj sin lectura de alta precisión (FR-ONESHOT-001, FR-ONESHOT-003).
2. El locator mira la última posición conocida. Existe y su antigüedad (hora del reloj menos su `ts`) no supera
   2 minutos; una de exactamente 2 minutos se usa (FR-ONESHOT-003).
3. El locator produce un único reporte con un fix cuyos `lat`, `lon`, `acc`, `ts` y `prov` son los de esa posición,
   sin cambiarlos; `prov` es el que la posición ya tenía (`gps`, `fused` o `network`) (FR-ONESHOT-004,
   FR-LOCSTATUS-012).
4. El reporte lleva su muestra con batería y red (FR-ONESHOT-006, FR-ONESHOT-007).
5. El locator sustituye entera la caché del último fix por `last.json` con ese fix (FR-ONESHOT-008, FR-ONESHOT-010).
6. La notificación vuelve a «Atalaya activo» y el servicio sigue funcionando en reposo (FR-ONESHOT-019, corregido por
   #30: FR-FGSERVICE-012, FR-FGSERVICE-016).

## Flujos alternativos

- **A1. Última posición conocida antigua o ausente**: no hay última posición conocida o tiene más de 2 minutos. El
  locator usa la ubicación por red obtenida dentro del tiempo límite; el fix lleva sus `lat`, `lon`, `acc` y `ts`, y
  `prov` `network` (FR-ONESHOT-003, FR-ONESHOT-004). Continúa en el paso 4.
- **A2. La alta precisión responde sin posición o con error**: dentro del tiempo límite, la fuente de alta precisión
  responde sin posición o con un error. La alternativa se aplica en ese momento, sin esperar a los 30 s; si no hay
  última posición conocida reciente, el locator espera la ubicación por red como mucho hasta el tiempo límite
  (FR-ONESHOT-003).
- **A3. Tampoco hay ubicación por red**: ni última posición conocida reciente ni ubicación por red dentro del tiempo
  límite. Continúa en UC-ONESHOT-003.
- **A4. Sin Google Play services**: la última posición conocida y la ubicación por red salen de la API de ubicación
  de la plataforma Android, con el mismo comportamiento (FR-ONESHOT-020).

## Flujos de error

- **E1. La caché no se puede escribir**: el reporte se produce igual con su fix y el servicio vuelve igual al reposo
  (FR-ONESHOT-012).

## Postcondiciones

- Se ha producido exactamente un reporte, con el fix de la alternativa y una muestra, como mucho 30 s después de la
  petición.
- `last.json` contiene ese fix (salvo E1).

## Requisitos cubiertos

FR-ONESHOT-001, FR-ONESHOT-003, FR-ONESHOT-004, FR-ONESHOT-006, FR-ONESHOT-007, FR-ONESHOT-008, FR-ONESHOT-010,
FR-ONESHOT-012, FR-ONESHOT-019, FR-ONESHOT-020, FR-LOCSTATUS-012.
