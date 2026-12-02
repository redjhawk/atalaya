# UC-DEVLIST-001: Elegir un device del listado y abrir su mapa

Especificación: `docs/specifications/device-list/functional.md`.

## Actor

Persona del panel, en su navegador, tras el login del edge.

## Precondiciones

- El server está en marcha con el panel.
- Están dados de alta `dev-a` («Alfa»), `dev-b` («beta», con un lote aceptado) y `dev-c` («gamma», revocado).

## Flujo principal

1. La persona abre la raíz del panel, `/` (FR-DEVLIST-007).
2. La página pide `GET /devices` y muestra, en este orden, «Alfa», «beta» y «gamma», cada uno con su id
   (FR-DEVLIST-001, FR-DEVLIST-002).
3. «gamma» aparece marcado «Revocado» (FR-DEVLIST-003). «beta» muestra su último contacto; los demás, «Sin contacto
   todavía».
4. Ninguna huella aparece en la página ni en la respuesta (FR-DEVLIST-004).
5. La persona pulsa «Alfa» y se abre `/map/dev-a` (FR-DEVLIST-008).

## Flujos alternativos

- **A1. Sin devices**: la página dice «No hay devices dados de alta.» (FR-DEVLIST-005).
- **A2. Nombre con caracteres de HTML**: un nombre como `Beta <b>x</b>` se muestra tal cual, como texto
  (FR-DEVLIST-007).

## Flujos de error

- **E1. Base de datos no disponible**: `GET /devices` da `503` y la página dice «No se han podido cargar los
  devices.» (FR-DEVLIST-006, FR-DEVLIST-011).

## Postcondiciones

- Nada cambia en el server: la lista es de solo lectura.

## Requisitos cubiertos

FR-DEVLIST-001 a FR-DEVLIST-008, FR-DEVLIST-011.
