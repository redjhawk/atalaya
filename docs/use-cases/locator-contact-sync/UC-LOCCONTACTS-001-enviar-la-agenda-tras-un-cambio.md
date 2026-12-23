# UC-LOCCONTACTS-001: Enviar la agenda tras un cambio

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Persona del device (cambia la agenda) y locator (envía).

## Precondiciones

- El locator tiene el permiso `READ_CONTACTS` y el servicio de ubicación en marcha.
- El device está dado de alta (id y huella vigentes).

## Flujo principal

1. La persona del device añade, cambia o borra un contacto en la agenda de Android.
2. El locator espera a que pasen 10 s sin otro cambio.
3. El locator pide la política (UC-LOCCONTACTS-002) y lee la agenda en ese momento: solo el nombre visible y los números
   de cada contacto.
4. Da una entrada por cada número válido, con el nombre del contacto sin espacios al principio ni al final. Un contacto
   con varios números da varias entradas; uno sin números válidos, ninguna.
5. Elimina las entradas repetidas (mismo nombre y número) y las ordena por nombre y, con el mismo nombre, por número.
6. Envía `POST /contacts/{device}/sync` con `{"contacts": [{"name": "Ana Ejemplo", "number": "+34600000001"}, ...]}`.
7. El server responde `200`.

## Flujos alternativos

- **A1. Varios cambios seguidos** (paso 2): tres cambios con menos de 10 s entre ellos dan un solo envío, con la agenda
  tal como queda tras el último.
- **A2. Sin nombre** (paso 4): un contacto sin nombre visible, vacío o solo de espacios usa su número E.164 como nombre.
- **A3. Nombre largo** (paso 4): un nombre de más de 100 caracteres se envía con sus 100 primeros.
- **A4. Más de 5000 entradas** (paso 5): se envían las 5000 primeras del orden y las demás no.
- **A5. Agenda sin ninguna entrada** (paso 5): se envía `{"contacts": []}`.
- **A6. Cambio con una sincronización en curso** (paso 1): el cambio da una sincronización más cuando la actual
  termina, no varias.
- **A7. Campos extra en la agenda** (paso 3): correo, notas, foto, dirección, tipo del número y demás no se leen ni se
  envían; el cuerpo solo tiene `contacts` y cada entrada solo `name` y `number`.

## Flujos de error

- **E1. Falla el envío** (paso 7): sin red, sin respuesta o respuesta distinta de `200`: ver UC-LOCCONTACTS-004.
- **E2. Sin permiso** (paso 3): ver UC-LOCCONTACTS-005.

## Postcondiciones

- Éxito: la foto del server contiene las entradas de la agenda actual; el locator no guarda copia de ella ni muestra
  nada a la persona del device.
- No se lee ni se envía ningún registro de llamadas.

## Requisitos cubiertos

FR-LOCCONTACTS-001, FR-LOCCONTACTS-002, FR-LOCCONTACTS-003, FR-LOCCONTACTS-004, FR-LOCCONTACTS-005,
FR-LOCCONTACTS-006, FR-LOCCONTACTS-011, FR-LOCCONTACTS-013, FR-LOCCONTACTS-014, FR-LOCCONTACTS-019.
