# UC-CONTACTS-001: Enviar la foto de la agenda

Especificación: `docs/specifications/contact-sync/functional.md`.

## Actor

Device (a través del locator), identificado por la huella de su certificado de cliente que el edge reenvía en la
cabecera (ADR 0003).

## Precondiciones

- El server está en marcha con sus dos listeners: device API y panel.
- El device está dado de alta con una huella vigente.
- El device puede tener ya una foto de la agenda guardada, o ninguna.

## Flujo principal

1. El device envía `POST /contacts/{device}/sync` en el device API con su cabecera de huella y un cuerpo JSON
   `{"contacts": [{"name": "Ana Ejemplo", "number": "+15555550101"}, ...]}`.
2. El server comprueba la identidad: la huella corresponde al `{device}` de la ruta y no está revocada.
3. El server valida el cuerpo: `contacts` es una lista de 0 a 5000 contactos, cada uno con `name` (texto no vacío, no
   solo espacios, hasta 100 caracteres) y `number` E.164.
4. El server reemplaza en una sola operación la foto anterior del device por los contactos recibidos, con su nombre y
   número tal como llegaron; los campos adicionales se descartan.
5. El server responde `200 OK` con `{"contacts": N}`.

## Flujos alternativos

- **A1. Agenda vacía** (paso 3): `"contacts": []`. La foto del device queda vacía y responde `{"contacts": 0}`.
- **A2. Contactos repetidos** (paso 3): mismo nombre o mismo número en varios contactos. Se guardan tal como llegan.
- **A3. Envíos simultáneos** (paso 4): la foto queda exactamente como la lista de uno de los envíos, nunca mezclada.
- **A4. Otro device** (paso 4): el envío solo cambia la foto del `{device}` de la ruta; la de los demás no cambia.

## Flujos de error

- **E1. Identidad no válida** (paso 2): sin cabecera de huella, huella desconocida, huella de otro device, `{device}`
  inexistente o device revocado. Responde `401 Unauthorized`, idéntico en los cinco casos e idéntico al de
  `POST /telemetry/{device}`, aunque el cuerpo sea inválido; la foto no cambia.
- **E2. Cuerpo inválido** (paso 3): no es JSON, falta `contacts`, no es una lista o tiene más de 5000 elementos, o un
  solo contacto no es válido (no es objeto, sin `name` o `number`, `name` que no es texto, vacío, solo espacios o de
  más de 100 caracteres, `number` que no es texto o no es E.164). Responde `400 Bad Request` y no se guarda ningún
  contacto; la foto anterior sigue entera.
- **E3. Listener equivocado** (paso 1): la petición llega al panel. Responde `404 Not Found`, con o sin cabecera de
  huella, y no cambia ninguna foto.
- **E4. Fallo de la base de datos** (pasos 4 y 5): responde `503 Service Unavailable` y la foto anterior sigue entera.

## Postcondiciones

- Éxito: la foto del device contiene exactamente los contactos del envío; no se guarda ningún otro dato de la agenda
  ni se cambia el último contacto del device.
- Error: la foto anterior sigue entera.
- En ningún caso el server guarda registros de llamadas ni de intentos de llamada.

## Requisitos cubiertos

FR-CONTACTS-001, FR-CONTACTS-002, FR-CONTACTS-003, FR-CONTACTS-004, FR-CONTACTS-005, FR-CONTACTS-006,
FR-CONTACTS-007, FR-CONTACTS-008, FR-CONTACTS-009, FR-CONTACTS-010, FR-CONTACTS-012, FR-CONTACTS-013,
FR-CONTACTS-014.
