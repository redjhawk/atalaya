# UC-FDN-001: Activar la marcación fija en la SIM

Especificación: `docs/specifications/fdn-hardening/functional.md`.

## Actor

**Operador**: tiene el device en la mano y el PIN2 de su SIM.

## Requisitos cubiertos

FR-FDN-001, FR-FDN-002, FR-FDN-003, FR-FDN-004, FR-FDN-005, FR-FDN-006, FR-FDN-007, FR-FDN-008, FR-FDN-010.

## Precondiciones

- `docs/OPERATIONS.md` incluye la sección opcional sobre la marcación fija.
- El operador conoce el PIN2, guardado fuera del repositorio.
- El locator está instalado y conectado.

## Flujo principal

1. El operador abre `docs/OPERATIONS.md` y encuentra la sección, marcada como opcional.
2. Lee qué hace la marcación fija y que es una capa extra e independiente: Atalaya funciona igual con ella o sin ella.
3. Lee que no se gestiona en remoto: ni el server, ni el panel, ni el locator, ni el agente la tocan ni muestran su estado.
4. Decide qué números necesita el device para llamar o enviar SMS, sabiendo que lo que no está en la lista no sale.
5. Lee el aviso sobre el PIN2: distinto del PIN, se bloquea tras varios fallos y entonces hace falta el PUK2.
6. Sigue los pasos numerados en los ajustes de llamada del device: añade los números a la lista y activa la marcación
   fija con el PIN2.
7. Comprueba el resultado sin llamar a emergencias: una llamada a un número de la lista sale, una a un número fuera de
   la lista no sale, y la pantalla de estado del locator sigue mostrando «Conexión de comandos: conectada» con datos
   móviles.

## Flujos alternativos

- **A1. Menús distintos**: si los menús tienen otro nombre en su versión de Android, el operador adapta los pasos con
  el aviso de la sección.

## Flujos de error

- **E1. SIM u operador sin soporte**: la activación no es posible; el operador lo ve por el aviso de la sección y
  Atalaya sigue funcionando.
- **E2. PIN2 bloqueado**: el operador pide el PUK2 al operador de telefonía.
- **E3. Una llamada fuera de la lista sale**: la marcación fija no quedó activa; repite los pasos.

## Postcondiciones

- La SIM limita las llamadas y los SMS salientes a la lista, también en otro móvil.
- Ningún componente de Atalaya cambia ni conoce el estado de la marcación fija.
- La sección no contiene números reales, PIN2, PUK2 ni identificadores de la SIM.
