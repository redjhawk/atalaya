# UC-CALLPOLICY-002: Cambiar la política de llamadas desde el panel

Especificación: `docs/specifications/call-policy/functional.md`.

## Actor

Persona del panel, tras el login interactivo del edge.

## Precondiciones

- El server está en marcha con sus dos listeners.
- El device está dado de alta (con huella o revocado).

## Flujo principal

1. La persona envía `PUT /policies/{device}/call` en el panel con
   `{"mode": "EXPLICIT_LIST", "allowed_numbers": ["+15555550101", "+15555550102"], "default_region": "ES"}`.
2. El server comprueba que el device existe.
3. El server valida el cuerpo: `mode` es `OFF`, `ALL_CONTACTS` o `EXPLICIT_LIST`; `allowed_numbers` es una lista de 0
   a 1000 números E.164; `default_region` son dos letras mayúsculas ASCII. Los demás campos se ignoran.
4. El server compara la política con la vigente (la guardada o, si no hay, la por defecto). Difiere.
5. En una sola transacción, el server guarda la política reemplazando la anterior y crea un comando
   `UPDATE_CALL_POLICY` en estado `pending` para el device.
6. El server responde `200 OK` con la política guardada.
7. El device recibe el aviso como en UC-CALLPOLICY-003 y consulta la política (UC-CALLPOLICY-001), que es
   exactamente la guardada.

## Flujos alternativos

- **A1. Política igual a la vigente** (paso 4): el server responde `200 OK` con la política y no crea ningún comando.
- **A2. Ya hay un `UPDATE_CALL_POLICY` pendiente** (paso 5): el server guarda la política pero no crea otro comando;
  el device, al consultar, obtiene la última política guardada.
- **A3. Otros comandos pendientes** (pasos 4 y 5): un `REQUEST_LOCATION` pendiente no impide crear el
  `UPDATE_CALL_POLICY`, y un `UPDATE_CALL_POLICY` pendiente no cuenta para forzar actualización.
- **A4. Cambios simultáneos** (paso 5): queda como mucho un `UPDATE_CALL_POLICY` en `pending` y la política guardada
  es exactamente la de uno de los cambios.
- **A5. Cabecera de huella** (paso 1): no se tiene en cuenta; la respuesta es la misma con o sin ella.
- **A6. Otros devices** (paso 5): la política y los comandos de los demás devices no cambian.

## Flujos de error

- **E1. Device inexistente** (paso 2): responde `404 Not Found` y no guarda nada ni crea ningún comando.
- **E2. Cuerpo inválido** (paso 3): no es JSON, falta alguno de los tres campos, `mode` desconocido,
  `allowed_numbers` que no es lista, con más de 1000 elementos o con un elemento no E.164, o `default_region` que no
  son dos letras mayúsculas (`es`, `ESP`, `E1`). Responde `400 Bad Request`; no cambia la política ni se crea ningún
  comando.
- **E3. Listener equivocado** (paso 1): `PUT /policies/{device}/call` llega al device API. Responde `404 Not Found` o
  `405 Method Not Allowed` y no cambia nada.
- **E4. Fallo de la base de datos** (pasos 2 a 6): responde `503 Service Unavailable`; no queda la política cambiada
  sin su comando ni un comando sin la política cambiada.

## Postcondiciones

- Éxito: la política del device es la enviada; si difería de la vigente, el device tiene un comando
  `UPDATE_CALL_POLICY` en `pending` (como mucho uno).
- Error: la política y los comandos no han cambiado.
- No se guarda ningún registro de llamadas ni de intentos.

## Requisitos cubiertos

FR-CALLPOLICY-004, FR-CALLPOLICY-005, FR-CALLPOLICY-006, FR-CALLPOLICY-007, FR-CALLPOLICY-008, FR-CALLPOLICY-009,
FR-CALLPOLICY-010, FR-CALLPOLICY-011, FR-CALLPOLICY-013, FR-CALLPOLICY-014, FR-CALLPOLICY-016, FR-CALLPOLICY-017.
