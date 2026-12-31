# UC-BURSTPANEL-003: Rutas de capturas solo en el panel

Especificación: `docs/specifications/burst-panel/functional.md`.

## Actor

Cliente del device API (device o quien tenga su huella) y persona del panel.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device tiene la ráfaga `burst-demo-0101` con su foto frontal.

## Flujo principal

1. Un cliente envía por el device API (con o sin cabecera de huella) `GET /anti-theft/{device}/bursts`,
   `GET /anti-theft/{device}/bursts/{burst}/{file}` o `GET /anti-theft-captures/{device}` (o un fichero de la página).
2. El server no tiene esas rutas en el device API y responde `404 Not Found`, sin ninguna ráfaga ni archivo.
3. La misma petición en el panel sí se sirve (UC-BURSTPANEL-001, 002 y 004).

## Flujos alternativos

- **A1. Sin sesión de panel**: el edge no deja llegar la petición al panel y redirige al login; el server no tiene
  sesiones. Se comprueba en el despliegue (`server/README.md`), no en el server.

## Flujos de error

- Ninguno propio: cualquier petición a esas rutas por el device API da `404`.

## Postcondiciones

- Nada cambia en el server.

## Requisitos cubiertos

FR-BURSTPANEL-016.
