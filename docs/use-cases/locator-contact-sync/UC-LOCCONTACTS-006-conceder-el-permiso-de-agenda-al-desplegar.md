# UC-LOCCONTACTS-006: Conceder el permiso de la agenda al desplegar

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Operador.

## Precondiciones

- El operador tiene acceso root al device y `apps/locator/README.md`.

## Flujo principal

1. El operador instala el locator; el manifiesto añade a los permisos de FR-FGSERVICE-007 exactamente `READ_CONTACTS`.
2. Ejecuta con root el comando del README para concederlo.
3. El locator sincroniza la agenda (UC-LOCCONTACTS-003).
4. El operador sigue la lista de comprobación manual del README: añade un contacto con dos números y comprueba que la
   foto del server tiene las dos entradas; borra un contacto y comprueba que desaparece; hace un cambio sin red y
   comprueba que se envía al volver la red.

## Flujos alternativos

- **A1. Sin conceder el permiso** (paso 2): no hay sincronización (UC-LOCCONTACTS-005).

## Flujos de error

- **E1. Otro permiso en el manifiesto**: el test del manifiesto falla; solo se acepta `READ_CONTACTS` además de la
  lista aceptada, y siguen sin estar `READ_CALL_LOG` ni `WRITE_CONTACTS`.

## Postcondiciones

- El locator puede leer la agenda; el README describe qué se lee y qué no, la normalización, cuándo se envía, el
  reintento y el comportamiento sin permiso, con valores de ejemplo evidentes.

## Requisitos cubiertos

FR-LOCCONTACTS-023, FR-LOCCONTACTS-024.
