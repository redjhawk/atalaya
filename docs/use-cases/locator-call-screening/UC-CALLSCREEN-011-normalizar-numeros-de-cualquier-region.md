# UC-CALLSCREEN-011: Normalizar los números de cualquier región

Especificación: `docs/specifications/locator-call-screening/functional.md` (#197).

## Actor

Persona del device, que marca o recibe llamadas; el locator normaliza y decide. La persona del panel fija la región por
defecto de la política.

## Precondiciones

- El locator tiene el rol de Android que filtra llamadas.
- La política guardada tiene la restricción activa y una región por defecto cualquiera (p. ej. `JP`, `GB`, `ES`).
- El device puede estar sin red.

## Flujo principal

1. La política guardada es `EXPLICIT_LIST` con `+81312345678`, región `JP`.
2. La persona marca `03-1234-5678`. El locator lo normaliza con el plan de numeración de `JP`: `+81312345678`.
3. El número es permitido: la llamada se establece.
4. La persona marca `03-1234-5679`: es otro número normalizado, no es permitido; el locator la corta antes de que suene
   en el destino.

## Flujos alternativos

- **A1. Prefijo internacional con región desconocida** (paso 2): con región `JP` y permitido `+34600000001`, una saliente
  a `+34 600 00 00 01` y una entrante de `0034600000001` se normalizan igual y son permitidas.
- **A2. Longitudes variables** (paso 2): con región `GB`, `01632 960 001` → `+441632960001` y `016977 0123` →
  `+44169770123`, con o sin el `0` inicial. En `ALL_CONTACTS`, un contacto con `016977 0123` permite una entrante de
  `+44169770123`.
- **A3. Números sin asignar** (paso 2): `(555) 555-0101` con `US` se normaliza a `+15555550101`; los casos de ES y FR
  de UC-CALLSCREEN-001 dan el mismo resultado que antes.

## Flujos de error

- **E1. Longitud imposible en la región** (paso 2): `600 00 00` con `ES` no tiene número normalizado; con la
  restricción activa se corta o se rechaza, aunque sus dígitos coincidan con la parte nacional de un permitido o de un
  contacto.
- **E2. Región sin plan de numeración** (paso 2): con `ZZ` (que el server acepta) un número nacional no tiene número
  normalizado y se corta o rechaza; los números con prefijo internacional siguen A1.

## Postcondiciones

- Las llamadas permitidas se establecen o suenan; las demás se cortan o rechazan.
- No queda ningún dato de la llamada ni de la agenda en el locator; el server y su contrato no cambian.

## Requisitos cubiertos

FR-CALLSCREEN-026, FR-CALLSCREEN-027, FR-CALLSCREEN-028, FR-CALLSCREEN-029, FR-CALLSCREEN-030.
