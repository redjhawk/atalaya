# UC-LOCCONTACTS-007: Verificar la sincronización de la agenda

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Desarrollador o revisor.

## Precondiciones

- El código está en la rama; no hay device ni emulador.

## Flujo principal

1. Ejecuta los tests de JVM del locator, que usan una agenda falsa, el reloj sustituible y un servidor HTTP local.
2. Los tests comprueban: campos enviados, varios números, normalización y región, nombres, repetidos, orden y límite,
   momentos de envío, reintento con espera creciente, sin permiso y agenda vacía.
3. Los tests capturan los logs y comprueban que ningún nombre ni número de la agenda falsa aparece en ellos, ni en
   mensajes de error.
4. El test del manifiesto acepta `READ_CONTACTS` y falla con cualquier otro permiso fuera de la lista.
5. Todos usan ids, huellas, nombres y números de ejemplo evidentes.

## Flujos alternativos

- Ninguno.

## Flujos de error

- **E1. Un test falla**: el cambio no se acepta.

## Postcondiciones

- Verificado sin device: la comprobación en el device de referencia queda en la lista manual del README.
- El repositorio no contiene datos reales; el locator no guarda copia de la agenda.

## Requisitos cubiertos

FR-LOCCONTACTS-020, FR-LOCCONTACTS-021, FR-LOCCONTACTS-022, FR-LOCCONTACTS-023.
