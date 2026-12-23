# UC-CALLPANEL-006: Guardar la política desde la página

Especificación: `docs/specifications/call-policy-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de la política de llamadas está cargada con el formulario visible (UC-CALLPANEL-004).
- La persona ha elegido modo, números permitidos y región (UC-CALLPANEL-005).

## Flujo principal

1. La persona pulsa «Guardar».
2. La página comprueba que la región son dos letras mayúsculas ASCII.
3. La página envía `PUT /policies/{device}/call` con el modo seleccionado, los números permitidos sin repetidos y la
   región (como en UC-CALLPOLICY-002). Mientras se guarda, el botón no se puede volver a pulsar.
4. El server acepta la política.
5. La página dice que se guardó, muestra la política guardada y vuelve a leer el estado de aplicación y el último ack
   (normalmente «Pendiente»).

## Flujos alternativos

- **A1. Política igual a la vigente** (paso 4): el server no crea comando; el estado y el último ack no cambian.
- **A2. Ack posterior**: la persona vuelve a cargar la página y ve «Aplicada» y el último ack «Correcto» con su hora.

## Flujos de error

- **E1. Región inválida** (paso 2): `es`, `ESP`, `E1` o vacía; la página no envía nada y muestra un mensaje que lo
  dice.
- **E2. El server rechaza o falla** (paso 4): error del server o de red; la página muestra un mensaje de error que
  dice que no se guardó, y el formulario conserva lo que la persona había elegido.

## Postcondiciones

- Éxito: la política guardada es la de la página y la foto de la agenda no ha cambiado.
- Error: la política guardada no cambia.

## Requisitos cubiertos

FR-CALLPANEL-032, FR-CALLPANEL-033, FR-CALLPANEL-034, FR-CALLPANEL-035, FR-CALLPANEL-036.
