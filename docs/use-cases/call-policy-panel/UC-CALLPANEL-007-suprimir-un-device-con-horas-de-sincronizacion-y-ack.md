# UC-CALLPANEL-007: Suprimir un device con horas de sincronización y de ack

Especificación: `docs/specifications/call-policy-panel/functional.md`. Amplía UC-CALLPOLICY-004.

## Actor

Persona del panel (supresión como en UC-DELETE-001) y operador (`device add`).

## Precondiciones

- El device tiene una sincronización de agenda aceptada y acks de la política con hora.
- El device cumple las condiciones de supresión de `device-deletion`.

## Flujo principal

1. La persona suprime el device desde el panel.
2. El server borra el device y, con él, la hora de su última sincronización de la agenda y las horas de sus acks de
   la política.
3. El operador da de alta de nuevo un device con el mismo id (`device add`).
4. `GET /contacts/{device}` responde `{"synced_at": null, "contacts": []}` y `GET /policies/{device}/call-state`
   responde `{"state": "NONE", "last_ack": null}`.

## Flujos de error

- **E1. Supresión rechazada** (paso 2): no se borra nada, tampoco las horas.

## Postcondiciones

- Del device suprimido no queda ninguna hora de sincronización ni de ack.

## Requisitos cubiertos

FR-CALLPANEL-042.
