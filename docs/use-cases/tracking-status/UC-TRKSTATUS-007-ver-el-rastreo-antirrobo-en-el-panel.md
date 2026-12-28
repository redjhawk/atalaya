# UC-TRKSTATUS-007: Enviar y ver el estado de rastreo `anti_theft`

Especificación: `docs/specifications/tracking-status/functional.md` (sección «Estado antirrobo», #146; rastreo:
`docs/specifications/locator-anti-theft-tracking/functional.md`).

## Actor

Locator (envía la muestra). Persona del panel (ve el estado).

## Precondiciones

- El device está dado de alta y el locator está en rastreo de alta frecuencia (UC-ATTRACK-001).
- La persona del panel tiene sesión y abre el mapa del device.

## Flujo principal

1. El locator envía un lote con una muestra con `"tracking": { "state": "anti_theft" }`, sin `since`. El server lo
   acepta y guarda la muestra (FR-TRKSTATUS-022).
2. El panel pide `GET /status/{device}`: `sample.tracking` es `{"state": "anti_theft"}` si la última muestra lo trajo
   (FR-TRKSTATUS-023).
3. El bloque de estado del mapa muestra la línea «Rastreo: antirrobo» (FR-TRKSTATUS-025).
4. Cuando el locator sale de alta frecuencia, su muestra siguiente trae el estado nuevo (`moving`, `still` o `reduced`)
   y la línea del mapa cambia (FR-TRKSTATUS-024, FR-TRKSTATUS-012).

## Flujos alternativos

- **A1. Prioridad del locator**: sin permiso de ubicación, `no_permission`; si no, en alta frecuencia, `anti_theft`; si
  no, en rastreo reducido, `reduced` (también con activación y por debajo del 5 % sin cargar); si no, `still` o `moving`
  (FR-TRKSTATUS-024).
- **A2. Muestra posterior sin `tracking`**: sigue las reglas de FR-TRKSTATUS-005 y FR-TRKSTATUS-006.

## Flujos de error

- **E1. `anti_theft` con `since`** o un `state` fuera de los cinco valores: el lote es inválido y el server responde
  `400` sin guardar nada (FR-TRKSTATUS-022, FR-TRKSTATUS-003).

## Postcondiciones

- La última muestra refleja el estado del rastreo, incluido `anti_theft`, y el panel lo muestra.

## Requisitos cubiertos

FR-TRKSTATUS-022, FR-TRKSTATUS-023, FR-TRKSTATUS-024, FR-TRKSTATUS-025.
