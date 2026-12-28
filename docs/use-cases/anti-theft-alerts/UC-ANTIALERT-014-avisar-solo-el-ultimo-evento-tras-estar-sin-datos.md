# UC-ANTIALERT-014: Avisar solo el último evento tras estar sin datos

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Locator (device), al recuperar los datos.

## Precondiciones

- El device estuvo sin datos mientras el modo antirrobo se activaba y se renovaba.

## Flujo principal

1. Al volver los datos, el locator consulta los avisos y recibe dos eventos nuevos en `pending`: `ACTIVATED` y
   `RENEWED`.
2. Avisa solo el más reciente (`RENEWED`): un SMS a cada número y una ronda de llamadas (UC-ANTIALERT-013).
3. Envía el `ACTIVATED` con el SMS y la llamada de cada destinatario en `not_sent_offline`.
4. El panel muestra el `ACTIVATED` como «no enviado: móvil sin datos» y el `RENEWED` con sus resultados.

## Flujos alternativos

- **A1. Se activó y se cerró mientras tanto** (paso 2): si el más reciente es `DEACTIVATED` o `EXPIRED` y el
  `ACTIVATED` de esa activación también es nuevo, el locator no manda ningún SMS ni llamada y todos esos eventos van en
  `not_sent_offline`.
- **A2. Un solo evento nuevo**: se avisa normalmente.
- **A3. Eventos nuevos tras el fin avisado en local** (paso 1): si una consulta trae eventos de esa activación que el
  device no conocía (por ejemplo un `RENEWED` que la vuelve vigente), se avisan con estas mismas reglas y el locator
  guarda la activación vigente que dice la consulta.
- **A4. Resultado de un evento aún no registrado**: si una consulta muestra la activación cerrada o renovada sin ese
  evento, el locator descarta el resultado.

## Flujos de error

- **E1. La consulta falla**: el locator no avisa nada y reintenta al volver a tener datos.

## Postcondiciones

- Cada evento tiene resultado en el server, enviado o `not_sent_offline`.

## Requisitos cubiertos

FR-ANTIALERT-024, FR-ANTIALERT-040, FR-ANTIALERT-041, FR-ANTIALERT-043, FR-ANTIALERT-052.
