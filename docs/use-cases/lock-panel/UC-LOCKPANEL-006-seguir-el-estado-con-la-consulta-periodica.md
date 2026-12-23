# UC-LOCKPANEL-006: Seguir el estado con la consulta periódica

Especificación: `docs/specifications/lock-panel/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página de bloqueo de un device que existe está abierta con la pestaña visible.

## Flujo principal

1. La página vuelve a pedir el estado de bloqueo cada 10 s.
2. Un ack del device llega con la página abierta.
3. En la siguiente consulta, sin recargar, la página actualiza el estado de bloqueo, el estado deseado, el estado de la
   política y el último comando de bloqueo.
4. La lista de franjas que se edita y los indicadores de guardado y de bloqueo manual no cambian.

## Flujos alternativos

- **A1. Pestaña oculta** (paso 1; en segundo plano, ventana minimizada o pantalla bloqueada): no hay consultas
  periódicas. Al volver a ser visible, la página pide el estado al momento y sigue cada 10 s.

## Flujos de error

- **E1. Falla una consulta** (paso 1): la página deja a la vista el último estado cargado e indica que no se pudo
  actualizar el estado; la siguiente consulta que funciona quita el aviso.
- **E2. Device inexistente**: no hay consultas periódicas.

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-LOCKPANEL-033, FR-LOCKPANEL-034, FR-LOCKPANEL-035.
