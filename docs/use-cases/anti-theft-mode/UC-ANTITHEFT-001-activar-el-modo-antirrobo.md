# UC-ANTITHEFT-001: Activar el modo antirrobo de un device

Especificación: `docs/specifications/anti-theft-mode/functional.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona pide `POST /anti-theft/{device}/activate` en el panel.
2. El server comprueba que el device existe.
3. El server comprueba que el device no tiene una activación vigente.
4. El server crea una activación con `started_at` la hora de la petición, `ends_at` esa hora más 1 hora, `ended_at` y
   `end_reason` `null`, y un único evento `ACTIVATED` de `panel` con esa hora.
5. El server responde `201 Created` con la activación.

## Flujos alternativos

- **A1. Ya hay una activación vigente** (paso 3): no crea otra ni cambia la existente, ni registra ningún evento;
  responde `200 OK` con la vigente (mismo `id`, mismo `ends_at`, mismos eventos).
- **A2. La anterior está cerrada** (paso 3): por desactivación o expiración no cuenta como vigente; se crea una nueva
  con otro `id` (`201`) y la cerrada no cambia.
- **A3. Peticiones simultáneas** (pasos 3 y 4): dos activaciones simultáneas dan un `201` y un `200` con el mismo `id`.
- **A4. Cuerpo o cabecera de huella** (paso 1): se ignoran; la respuesta es la misma con o sin ellos.
- **A5. Otro device con activación**: no afecta; las activaciones de un device no cambian lo que devuelven las rutas
  para otro.

## Flujos de error

- **E1. Device inexistente** (paso 2): `404 Not Found`; no crea nada.
- **E2. Listener equivocado** (paso 1): llega al device API; `404 Not Found` con o sin huella; no crea nada.
- **E3. Fallo de la base de datos** (pasos 2 a 4): `503 Service Unavailable`; nunca queda una activación sin su
  `ACTIVATED`, ni al revés.

## Postcondiciones

- Éxito: el device tiene como mucho una activación vigente, con fin; nunca una activación sin `ends_at`.
- Error: nada se ha creado ni cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-001, FR-ANTITHEFT-002, FR-ANTITHEFT-003, FR-ANTITHEFT-021, FR-ANTITHEFT-022, FR-ANTITHEFT-023,
FR-ANTITHEFT-024, FR-ANTITHEFT-025, FR-ANTITHEFT-026.
