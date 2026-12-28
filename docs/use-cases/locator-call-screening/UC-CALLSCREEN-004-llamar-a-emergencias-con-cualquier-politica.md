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
2. La llamada se establece, esté o no en los números permitidos o en la agenda. La ventana de devolución de emergencia
   se abre en ese momento y dura 2 horas desde que se marca.
3. Durante esas 2 horas, también mientras dura la llamada y después de colgar, ninguna llamada entrante se rechaza,
   tampoco con número oculto, para que los servicios de emergencia puedan devolver la llamada.
4. Pasadas las 2 horas desde que se marcó, las entrantes vuelven a decidirse con la política guardada.

## Flujos alternativos

- **A1. Entrante a 1 h 59 min 59 s de marcar** (paso 3): una entrante de un número no permitido suena, aunque la
  llamada de emergencia haya durado más de 5 minutos.
- **A2. Entrante a 2 h 0 min 1 s de marcar** (paso 4): se rechaza como no permitida.
- **A3. Otra llamada de emergencia dentro de la ventana** (paso 3): la ventana se reinicia y pasa a durar 2 horas desde
  ese nuevo momento, no se suma a la anterior.
- **A4. Llamada de emergencia de más de 2 horas** (paso 4): al colgar no queda ventana; las entrantes se deciden con la
  política guardada.

## Flujos de error

- **E1. Política ilegible** (paso 2): la saliente de emergencia se establece igualmente.
- **E2. Falla la decisión, p. ej. no se puede leer la agenda** (paso 2): la saliente de emergencia se establece
  igualmente; el resto de llamadas sigue la regla de UC-CALLSCREEN-007.

## Postcondiciones

- Una llamada saliente de emergencia nunca se corta.
- El locator no escribe en ningún fichero ni base de datos la llamada de emergencia salvo la hora a la que termina la
  ventana (UC-CALLSCREEN-012), y no envía ningún dato de ella a ningún destino.

## Requisitos cubiertos

FR-CALLSCREEN-010, FR-CALLSCREEN-011, FR-CALLSCREEN-012, FR-CALLSCREEN-031.
