# UC-CALLSCREEN-009: Conceder el rol y el permiso de agenda al desplegar

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Operador.

## Precondiciones

- El locator está instalado en el device de referencia (Android 14) y el operador tiene un shell root.
- `apps/locator/README.md` documenta los comandos.

## Flujo principal

1. El operador lee en `apps/locator/README.md` los comandos root para conceder `READ_CONTACTS` y el rol o roles de
   Android que filtran llamadas.
2. Ejecuta los comandos con root.
3. El locator tiene el rol y el permiso; las llamadas se deciden según UC-CALLSCREEN-001 a 003.

## Flujos alternativos

- **A1. Locator ya en marcha** (paso 3): no hace falta reiniciar el servicio (UC-CALLSCREEN-007).

## Flujos de error

- **E1. No se concede el rol o el permiso**: el locator funciona como en UC-CALLSCREEN-007.

## Postcondiciones

- El manifiesto añade `READ_CONTACTS` y ningún otro permiso, y ningún permiso de llamadas (`CALL_PHONE`,
  `READ_PHONE_STATE`, `READ_CALL_LOG`, `ANSWER_PHONE_CALLS`, `PROCESS_OUTGOING_CALLS`…).
- Que el agente conceda el rol y el permiso queda fuera de este caso.

## Requisitos cubiertos

FR-CALLSCREEN-024.
