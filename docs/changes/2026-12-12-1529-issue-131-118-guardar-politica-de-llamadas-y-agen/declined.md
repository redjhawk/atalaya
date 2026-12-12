# Declined: issue #131

## Request

Have the server store a snapshot of the device's address book (`POST /contacts/{device}/sync`, names and E.164 numbers) and a call policy (`GET`/`PUT /policies/{device}/call`: `OFF|ALL_CONTACTS|EXPLICIT_LIST`, allowed numbers, default region), push the policy over the command connection, and add the owner's decision of 2026-12-06 to "Dentro de alcance" in `SCOPE.md`.

## Boundary it crosses

`SCOPE.md` on the base branch has nothing about call policies or address-book sync. Its "Dentro de alcance" covers location, status telemetry, app management through `pm` ("**Gestión / políticas** (mini-EMM): habilitar/deshabilitar/suspender apps vía `pm`, cola de comandos"), SOS, the antirrobo mode, infrastructure and channel security. Its "Fuera de alcance" excludes:

> **Captura o exfiltración de contenido privado**: leer mensajes de apps de mensajería, capturas de pantalla en bucle, interceptar tráfico de red, grabar el micro de forma continua o encubierta.

The glossary also defines telemetry as "**Estado, no contenido privado.**" Sending the address book (names and numbers of third parties) to the server is private content leaving the device. Today's boundary does not allow it. The issue admits this: it asks to widen `SCOPE.md` itself.

`AGENTS.md` says: "`SCOPE.md` is the project boundary. [...] reject any spec, ticket or PR that crosses it." The issue also says the `SCOPE.md` change "Requiere revisión humana". The text of the 2026-12-06 decision is not in the issue or its comments, so the factory cannot write it in the owner's words. It also cannot specify features against a boundary that does not allow them yet.

## What the owner can change for it to be built

1. Merge the `SCOPE.md` amendment with the 2026-12-06 decision into `main`, as with the antirrobo mode (PR #144). It should say explicitly:
   - that a call policy (which calls are allowed) is in scope, and its purpose (Family Link–style contact restriction);
   - that the address-book snapshot (names and E.164 numbers only) may be stored on the server, and why it is not "exfiltración de contenido privado";
   - that no record of calls or call attempts is ever stored.
2. Remove the `SCOPE.md` part from this issue, or leave a comment saying it has been merged, and rerun the stage. The specification will then cover only the three routes, the snapshot replacement and the glossary terms.
