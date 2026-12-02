# UC-TRACKING-004: Rastrear sin red y enviar al volver la red

Especificación: `docs/specifications/locator-tracking/functional.md`.

## Actor

Locator, sin intervención de nadie. El server recibe los lotes; la persona del panel ve la traza del día.

## Precondiciones

- El servicio de ubicación funciona y el rastreo está en movimiento.
- El device no tiene red (p. ej. modo avión con Wi-Fi apagado, o sin cobertura) y la fuente de ubicación da lecturas.

## Flujo principal

1. La persona camina; el locator guarda puntos del rastreo como en UC-TRACKING-001, pasos 2 a 5.
2. Como no hay red, no hay envío; los puntos se acumulan en la cola offline, que es persistente (FR-TRACKING-013,
   FR-TRACKING-015). La pantalla de estado los cuenta en «Elementos en cola».
3. Vuelve la red. El locator intenta enviar la cola, lo más antiguo primero, en lotes (FR-TRACKING-015,
   FR-OFFQUEUE-007).
4. El server responde `200` a cada lote; el locator borra los puntos confirmados y la cola queda vacía.
5. La persona del panel recarga el mapa del día y ve los puntos del tramo sin red, sin duplicados (FR-TRACKING-015).

## Flujos alternativos

- **A1. Confirmación perdida**: el server guarda un lote pero la respuesta no llega; el locator lo reenvía con los
  mismos ID de cliente y el server no duplica (FR-TRACKING-013, FR-TRACKING-015, UC-OFFQUEUE-003).
- **A2. Muere el proceso o se reinicia el device sin red**: los puntos siguen en la cola al volver el servicio
  (FR-TRACKING-013, UC-TRACKING-005).

## Flujos de error

- **E1. Sin red durante más de 24 horas, o más de 5000 elementos**: los más antiguos se descartan según la cola
  offline (FR-TRACKING-013, UC-OFFQUEUE-004).

## Postcondiciones

- El server tiene cada punto del rastreo una sola vez (salvo los descartados en E1).
- La cola está vacía con red y el server confirmando.

## Requisitos cubiertos

FR-TRACKING-013, FR-TRACKING-015.
