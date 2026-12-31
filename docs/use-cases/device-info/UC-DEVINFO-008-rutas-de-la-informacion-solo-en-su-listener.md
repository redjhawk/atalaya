# UC-DEVINFO-008: Las rutas de la información existen solo en su listener

Especificación: `docs/specifications/device-info/functional.md` (#204, parte de #143). Decisión: ADR 0003.

## Actor

Cualquier cliente del device API (puerto 8080) o del panel (puerto 8081).

## Precondiciones

- El server escucha en ambos listeners.

## Flujo principal

1. En el device API, `POST /anti-theft/{device}/device-info/request`, `GET /anti-theft/{device}/device-info` y
   `GET /anti-theft/{device}/device-info/replies` reciben `404`, con o sin cabecera de huella, y no crean ni cambian
   nada (FR-DEVINFO-031).
2. En el panel, `POST /device-info/{device}/replies` recibe `404`, con o sin cabecera de huella, y no cambia nada
   (FR-DEVINFO-032).
3. El device responde por su listener, con mTLS (UC-DEVINFO-004).

## Flujos alternativos

- Ninguno.

## Flujos de error

- Ninguno: el `404` es el comportamiento esperado.

## Postcondiciones

- Ninguna petición ni respuesta cambia por llamar a la ruta en el listener equivocado.

## Requisitos cubiertos

FR-DEVINFO-031, FR-DEVINFO-032.
