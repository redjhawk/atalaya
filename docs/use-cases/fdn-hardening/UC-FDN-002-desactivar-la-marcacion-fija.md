# UC-FDN-002: Desactivar la marcación fija

Especificación: `docs/specifications/fdn-hardening/functional.md`.

## Actor

**Operador**: tiene el device en la mano y el PIN2 de su SIM.

## Requisitos cubiertos

FR-FDN-004, FR-FDN-007, FR-FDN-009, FR-FDN-010.

## Precondiciones

- La marcación fija está activa en la SIM (UC-FDN-001).
- El operador conoce el PIN2, guardado fuera del repositorio.

## Flujo principal

1. El operador abre la sección de la marcación fija en `docs/OPERATIONS.md`.
2. Lee que se deshace desde el mismo menú de los ajustes de llamada, con el PIN2.
3. Desactiva la marcación fija en el device con el PIN2.
4. Una llamada a un número fuera de la lista vuelve a salir.

## Flujos alternativos

- Ninguno.

## Flujos de error

- **E1. PIN2 bloqueado**: hace falta el PUK2 del operador de telefonía, como avisa la sección.
- **E2. Intento de hacerlo en remoto**: no existe; ni el server, ni el panel, ni el locator, ni el agente lo ofrecen.

## Postcondiciones

- La SIM ya no limita las llamadas ni los SMS salientes.
- Atalaya funciona igual que antes.
