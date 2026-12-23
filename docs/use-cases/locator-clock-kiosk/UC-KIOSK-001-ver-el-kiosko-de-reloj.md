# UC-KIOSK-001: Ver el kiosko de reloj

Especificación: `docs/specifications/locator-clock-kiosk/functional.md`.

## Actor

Persona del device.

## Precondiciones

- El estado del kiosko es `LOCKED` (por franja o por orden en vigor).
- El locator tiene el permiso de mostrar sobre otras apps (FR-KIOSK-026).

## Flujo principal

1. El locator muestra el kiosko a pantalla completa inmersiva, sin barra de estado ni de navegación.
2. La persona ve solo la hora `HH:MM`, la fecha en español con día de la semana y el nivel de batería en porcentaje
   (con «cargando» si carga).
3. La hora, la fecha y la batería se actualizan como mucho 1 minuto después de cambiar.
4. La persona pulsa Atrás (botón o gesto): el kiosko sigue visible.
5. La persona abre Recientes: el kiosko no aparece en la lista.
6. El estado pasa a `NORMAL`: el kiosko desaparece y la persona ve lo que había debajo o el lanzador.

## Flujos alternativos

- **A1. Entrar con el kiosko ya visible** (paso 1): no se abre otro kiosko; Atrás nunca descubre un segundo kiosko.
- **A2. Gesto desde el borde** (paso 1): las barras se ven un momento y el kiosko sigue debajo.

## Flujos de error

- **E1. Sin contactos ni controles** (paso 2): el kiosko no muestra contactos, marcador, notificaciones, apps ni
  controles.

## Postcondiciones

- Con `LOCKED` hay exactamente un kiosko visible; con `NORMAL`, ninguno.

## Requisitos cubiertos

FR-KIOSK-001, FR-KIOSK-002, FR-KIOSK-003, FR-KIOSK-004, FR-KIOSK-005, FR-KIOSK-006, FR-KIOSK-007.
