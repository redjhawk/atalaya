# UC-AGENTROLE-003: Fallo al asignar el rol

Especificación: `docs/specifications/agent-call-screening-role/functional.md`.

## Actor

Agente (`atalaya-agent`), en el ciclo de cada 5 minutos.

## Precondiciones

- El locator está instalado y no tiene el rol.
- La asignación falla, p. ej. porque el locator es anterior a #133 y no puede tener el rol.

## Flujo principal

1. El agente intenta asignar el rol y la asignación falla.
2. Si no ha escrito ya el fallo para esta versión del locator (ruta de su APK), escribe `call screening role failed`
   en el log (FR-AGENTROLE-007).
3. El agente sigue con el resto del ciclo: permisos, copia del APK y arranque del locator (FR-AGENTROLE-007).
4. En cada ciclo siguiente lo vuelve a intentar, sin repetir la línea de log mientras la ruta del APK no cambie
   (FR-AGENTROLE-007).

## Flujos alternativos

- La ruta del APK cambia (nueva versión del locator) y la asignación vuelve a fallar: la línea
  `call screening role failed` se escribe de nuevo (FR-AGENTROLE-007).
- La asignación funciona en un intento posterior: el agente escribe `call screening role assigned`
  (FR-AGENTROLE-001).

## Postcondiciones

- El log tiene como mucho una línea de fallo por versión del locator y ninguna con números de teléfono, ids, huellas
  ni ubicaciones (FR-AGENTROLE-009).
- Los permisos y el arranque del locator no dependen del rol.

## Requisitos

FR-AGENTROLE-001, FR-AGENTROLE-007, FR-AGENTROLE-009.
