# Issue #132 [#118] Sincronizar la agenda del locator con el server

Part of #118

**Outcome**
El locator envía nombres y números de la agenda al server cuando cambia y de forma periódica.

**Comportamiento**
- Lectura de `ContactsContract` solo de nombre y números (nada de notas, correos, fotos).
- `ContentObserver` más sincronización periódica; normalización a E.164 con libphonenumber y región por defecto del device.
- Un contacto con varios números los envía todos.

**Criterios de aceptación**
- Tests JVM con fake de agenda y servidor local: solo se envían los campos permitidos; reintento sin red.
- Si libphonenumber requiere una dependencia nueva, queda bloqueado: el catálogo de versiones lo cambia un humano.

**Componente:** locator.

## Blocked by

- #131

## Comments by trusted authors

### redjhawk at 2026-12-23T21:31:20Z

`libphonenumber` 9.0.46 (`com.googlecode.libphonenumber:libphonenumber`, la de Google, que funciona en los tests de JVM sin `Context`) ya está en `main` (PR #210): `libs.libphonenumber` en el catálogo y `implementation` en `app/build.gradle.kts`. Puedes seguir.

