# UC-FGSERVICE-003: Ver y descartar la notificación del servicio

Especificación: `docs/specifications/locator-foreground-service/functional.md`.

## Actor

Persona del device.

## Precondiciones

- El servicio de ubicación funciona (UC-FGSERVICE-001 o UC-FGSERVICE-002).

## Flujo principal

1. La persona del device abre la barra de notificaciones y ve una única notificación del locator, en español:
   «Atalaya activo» en reposo u «Obteniendo la ubicación» si hay un one-shot en curso (FR-FGSERVICE-001,
   FR-FGSERVICE-012, FR-FGSERVICE-015).
2. La notificación no ha sonado, vibrado ni aparecido como aviso emergente; no muestra coordenadas, horas ni otro dato,
   no se despliega con contenido adicional y no tiene botones ni acciones (FR-FGSERVICE-013).
3. La persona del device descarta la notificación.
4. En cuanto Android avisa del descarte, el locator vuelve a mostrar la notificación, con el texto que corresponda en
   ese momento y sin sonido, vibración ni aviso emergente (FR-FGSERVICE-013, FR-FGSERVICE-014).
5. El servicio sigue funcionando; descartar la notificación no lo para (FR-FGSERVICE-016).

## Flujos alternativos

- **A1. Termina un one-shot con la notificación a la vista**: la misma notificación cambia de «Obteniendo la
  ubicación» a «Atalaya activo» sin crear otra ni sonar (FR-FGSERVICE-012, FR-FGSERVICE-013).
- **A2. La persona del device busca cómo parar el servicio**: ni la notificación ni la pantalla de estado del locator
  tienen botón ni acción para pararlo (FR-FGSERVICE-016).

## Flujos de error

Ninguno.

## Postcondiciones

- Mientras el servicio funciona, su notificación está visible en la barra de notificaciones.
- El locator no ha mostrado ninguna otra notificación.

## Requisitos cubiertos

FR-FGSERVICE-001, FR-FGSERVICE-012, FR-FGSERVICE-013, FR-FGSERVICE-014, FR-FGSERVICE-015, FR-FGSERVICE-016.
