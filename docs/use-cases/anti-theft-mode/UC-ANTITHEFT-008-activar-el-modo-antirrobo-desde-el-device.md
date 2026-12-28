# UC-ANTITHEFT-008: Activar el modo antirrobo desde el device

Especificación: `docs/specifications/anti-theft-mode/functional.md` (sección «Activar desde el device (#150)»). Decisión de identidad: `docs/adr/0003-device-mtls-behind-cloudflare.md`. Cambio sensible (adyacente al SOS): requiere revisión humana.

## Actor

Device, a través del locator, identificado por la huella que reenvía el edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta con su huella.

## Flujo principal

1. El device pide `POST /anti-theft-status/{device}/activate` en el device API con su huella. El cuerpo, si lo hay, se
   ignora.
2. El server comprueba que la huella es exactamente la registrada para el `{device}` de la ruta.
3. El server comprueba que el device no tiene una activación vigente.
4. El server crea una activación con `started_at` la hora de la petición, `ends_at` esa hora más 1 hora, y un único
   evento `ACTIVATED` de `device`.
5. El server responde `201 Created` con `{"active": true, "ends_at": <fin>}`.
6. La persona del panel ve la activación en `GET /anti-theft/{device}` y en `history` con su `ACTIVATED` de `device`;
   `GET /anti-theft-status/{device}` devuelve lo mismo que respondió la acción.

## Flujos alternativos

- **A1. Ya hay una activación vigente** (paso 3), activada por el panel o por el device: no crea otra, no la cambia ni
  registra ningún evento; responde `200 OK` con `{"active": true, "ends_at": <fin de la vigente>}`.
- **A2. Peticiones simultáneas** (pasos 3 y 4), del panel y del device o de dos del device: dejan una sola activación
  vigente; un `201` y un `200` con el mismo fin.
- **A3. Lo activado por el device lo gestiona el panel**: la persona del panel puede renovarla y desactivarla; tras
  desactivarla, el device ve `active` `false`.
- **A4. Expiración y supresión**: la activación del device expira y se suprime con el device igual que las del panel.
- **A5. Último contacto**: la ruta no lo cambia.

## Flujos de error

- **E1. Identidad incorrecta** (paso 2): sin cabecera de huella, huella desconocida, huella de otro device, `{device}`
  inexistente o device revocado: `401 Unauthorized`, idéntico en los cinco casos e idéntico al de
  `POST /telemetry/{device}`; no crea ni cambia nada. Un device nunca activa el modo de otro.
- **E2. Listener equivocado** (paso 1): llega al panel; `404 Not Found` con o sin huella; no crea nada.
- **E3. Fallo de la base de datos** (pasos 3 y 4): `503 Service Unavailable`; nunca queda una activación sin su
  `ACTIVATED`, ni al revés.

## Postcondiciones

- Éxito: el device tiene como mucho una activación vigente, con fin a +1 h de su activación.
- Error: nada se ha creado ni cambiado.

## Requisitos cubiertos

FR-ANTITHEFT-043, FR-ANTITHEFT-033, FR-ANTITHEFT-036, FR-ANTITHEFT-037, FR-ANTITHEFT-038, FR-ANTITHEFT-039,
FR-ANTITHEFT-041.
