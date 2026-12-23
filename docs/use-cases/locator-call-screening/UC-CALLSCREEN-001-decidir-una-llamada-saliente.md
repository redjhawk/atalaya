# UC-CALLSCREEN-001: Decidir una llamada saliente

Especificación: `docs/specifications/locator-call-screening/functional.md`.

## Actor

Persona del device, que marca; el locator decide.

## Precondiciones

- El locator tiene el rol de Android que filtra llamadas.
- Hay una política guardada (p. ej. `EXPLICIT_LIST` con `+34600000001`, región `ES`) o ninguna (cuenta `OFF`).
- El device puede estar sin red.

## Flujo principal

1. La persona marca `600 00 00 01`.
2. El locator normaliza el número a E.164 con la región por defecto de la política guardada: `+34600000001`.
3. El número no es de emergencia (UC-CALLSCREEN-004) y la restricción está activa; el número es permitido.
4. La llamada se establece como sin política.
5. La persona marca `600 00 00 02`: no es permitido; el locator corta la llamada antes de que suene en el destino. El
   locator no muestra ningún mensaje propio.

## Flujos alternativos

- **A1. Política `OFF` o ausente** (paso 3): ninguna llamada se corta; las dos llamadas se establecen.
- **A2. Otra región** (paso 2): con región `FR`, el mismo `600 00 00 01` no coincide con `+34600000001` y se corta;
  con prefijo internacional (`+34 600 00 00 01`) coincide con cualquier región.
- **A3. Modo `ALL_CONTACTS`** (paso 3): es permitido si coincide con algún número de la agenda (UC-CALLSCREEN-003).

## Flujos de error

- **E1. Número sin número normalizado** (paso 2): con la restricción activa se corta como no permitido.
- **E2. Sin red** (paso 2): no cambia nada; la decisión no usa red, ni conexión de comandos ni server, también con datos
  móviles y WiFi desactivados.

## Postcondiciones

- La llamada saliente permitida está establecida; la no permitida no se ha establecido.
- No queda ningún dato de la llamada en el locator.

## Requisitos cubiertos

FR-CALLSCREEN-001, FR-CALLSCREEN-002, FR-CALLSCREEN-008, FR-CALLSCREEN-009.
