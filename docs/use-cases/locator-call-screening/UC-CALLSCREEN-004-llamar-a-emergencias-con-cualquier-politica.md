# UC-CALLSCREEN-004: Llamar a emergencias con cualquier política

Especificación: `docs/specifications/locator-call-screening/functional.md`. **Toca emergencias: requiere revisión
humana.**

## Actor

Persona del device; los servicios de emergencia.

## Precondiciones

- La política guardada es cualquiera (`OFF`, `ALL_CONTACTS`, `EXPLICIT_LIST`) o el fichero es ilegible.
- El locator tiene el rol de Android que filtra llamadas.

## Flujo principal

1. La persona marca `112` (un número que Android reconoce como de emergencia para la SIM y el país del device).
2. La llamada se establece, esté o no en los números permitidos o en la agenda.
3. La persona cuelga. Durante los 5 minutos siguientes ninguna llamada entrante se rechaza, tampoco con número
   oculto, para que los servicios de emergencia puedan devolver la llamada.
4. Pasados los 5 minutos, las entrantes vuelven a decidirse con la política guardada.

## Flujos alternativos

- **A1. Entrante a los 4 min 59 s** (paso 3): una entrante de un número no permitido suena.
- **A2. Entrante a los 5 min 1 s** (paso 4): se rechaza como no permitida.

## Flujos de error

- **E1. Política ilegible** (paso 2): la saliente de emergencia se establece igualmente.
- **E2. Falla la decisión, p. ej. no se puede leer la agenda** (paso 2): la saliente de emergencia se establece
  igualmente; el resto de llamadas sigue la regla de UC-CALLSCREEN-007.

## Postcondiciones

- Una llamada saliente de emergencia nunca se corta.
- El locator no escribe en ningún fichero ni base de datos la llamada de emergencia, y no envía ningún dato de ella a
  ningún destino.

## Requisitos cubiertos

FR-CALLSCREEN-010, FR-CALLSCREEN-011, FR-CALLSCREEN-012.
