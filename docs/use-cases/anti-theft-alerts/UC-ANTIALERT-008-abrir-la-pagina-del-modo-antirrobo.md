# UC-ANTIALERT-008: Abrir la página del modo antirrobo

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La persona está en el listado de devices o en el mapa de un device.

## Flujo principal

1. La persona pulsa «Modo antirrobo» en la entrada del device en el listado (o en la página del mapa).
2. El navegador pide `GET /anti-theft-mode/{device}` al panel.
3. El panel sirve la página con el título «Modo antirrobo» y el id del device, con los mismos límites de origen que el
   mapa.
4. La página pide el estado, los números y los avisos y muestra cada parte (UC-ANTIALERT-009, 010 y 011).
5. La persona pulsa «← Mapa» y vuelve a `/map/{device}`.

## Flujos alternativos

- **A1. Mientras carga por primera vez** (paso 4): la página indica que está cargando.

## Flujos de error

- **E1. Device inexistente**: la página dice que el device no existe y no muestra botones, números ni avisos.
- **E2. Listener equivocado**: la página y sus ficheros dan `404` en el device API.

## Postcondiciones

- Nada ha cambiado.

## Requisitos cubiertos

FR-ANTIALERT-057, FR-ANTIALERT-058, FR-ANTIALERT-067, FR-ANTIALERT-068.
