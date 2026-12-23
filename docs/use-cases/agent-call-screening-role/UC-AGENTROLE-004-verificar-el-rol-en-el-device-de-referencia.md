# UC-AGENTROLE-004: Verificar el rol en el device de referencia

Especificación: `docs/specifications/agent-call-screening-role/functional.md`.

## Actor

Operador, con el módulo instalado en el device de referencia (Android 14).

## Precondiciones

- El módulo y el locator (con el rol, #133) están instalados.
- `agent/README.md` describe el contrato y la lista de comprobación manual.

## Flujo principal

1. El operador lee en `agent/README.md`, en «What it does today» y en «Contract with the locator», que el agente
   comprueba y asigna el rol en cada ciclo y que un ciclo sin cambios también lee quién lo tiene (FR-AGENTROLE-010).
2. El operador quita el rol al locator, asignándolo a otra app o desde los ajustes.
3. En un ciclo como mucho, el log muestra `call screening role assigned` y el locator vuelve a tener el rol
   (FR-AGENTROLE-010, FR-AGENTROLE-005).
4. El operador reinicia el device sin rol; tras el primer ciclo, el locator lo tiene (FR-AGENTROLE-010,
   FR-AGENTROLE-003).

## Flujos alternativos

- El locator no recupera el rol: el operador busca `call screening role failed` en el log (UC-AGENTROLE-003).

## Postcondiciones

- La lista manual se ha ejecutado en el device; los tests de `agent/tests/run.sh` cubren el resto sin device.

## Requisitos

FR-AGENTROLE-010.
