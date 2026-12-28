# UC-ANTIALERT-017: Conceder los permisos de aviso al desplegar

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Agente (módulo Magisk), operando como root en el device de referencia. Cambio privilegiado: requiere revisión humana.

## Precondiciones

- El locator está instalado con el manifiesto nuevo.

## Flujo principal

1. El manifiesto del locator declara `SEND_SMS`, `CALL_PHONE` y `ANSWER_PHONE_CALLS`, y ninguno de `RECEIVE_SMS`,
   `READ_SMS`, `READ_CALL_LOG`, `READ_PHONE_STATE` ni el tipo de primer plano `phoneCall`.
2. El agente concede los tres permisos con las reglas de `FR-AGENTPERM`.
3. Si el locator los pierde, el agente los vuelve a conceder en el ciclo siguiente.
4. La lista de comprobación manual del README verifica en el device de referencia el SMS recibido con el enlace, la
   llamada colgada a los 30 s y el aviso del fin sin datos.

## Flujos alternativos

- **A1. Locator actualizado**: se reconceden tras la actualización.

## Flujos de error

- Los de `FR-AGENTPERM` (fallo de concesión) no cambian.

## Postcondiciones

- El locator puede mandar SMS, llamar y colgar sin leer SMS ni el registro de llamadas.

## Requisitos cubiertos

FR-ANTIALERT-053, FR-ANTIALERT-054.
