# Hardening opcional con marcación fija (FDN)

Origen: issue #136 (parte de #118).

## Propósito

El operador puede añadir a la SIM del device una capa de protección extra, la **marcación fija** (FDN, *Fixed Dialing
Numbers*), que limita las llamadas y los SMS salientes a una lista de números guardada en la propia SIM. Se activa a mano
en el device una sola vez, con el PIN2 de la SIM. Es independiente de Atalaya: ningún componente la activa, la cambia ni
la comprueba, y Atalaya funciona igual con ella o sin ella. `docs/OPERATIONS.md` explica cómo hacerlo.

## Actores

- **Operador**: activa, comprueba y, si hace falta, desactiva la marcación fija en el device. Lee `docs/OPERATIONS.md`.

## Alcance

- Una sección de `docs/OPERATIONS.md` sobre la marcación fija: qué es, cuándo conviene, cómo se activa, cómo se comprueba
  y cómo se deshace.

## Exclusiones

- Gestionar la marcación fija en remoto o desde Atalaya: activarla, desactivarla, cambiar su lista o informar de su
  estado desde el server, el panel, el locator o el agente.
- Guardar el PIN2, el PUK2 o la lista de números en Atalaya o en el repositorio.
- Cambios de código en cualquier componente.

## Requisitos

- **FR-FDN-001**: `docs/OPERATIONS.md` tiene una sección propia sobre la marcación fija. Su título o su primera frase dice
  que es **opcional**.
- **FR-FDN-002**: La sección explica en una o dos frases qué hace la marcación fija: limita las llamadas y los SMS
  salientes a los números de una lista guardada en la SIM, y por eso sigue valiendo aunque la SIM se ponga en otro móvil.
- **FR-FDN-003**: La sección dice que es una capa **extra e independiente**: Atalaya no la necesita, y el locator, el
  agente, el server y el panel funcionan igual con ella activada o sin ella.
- **FR-FDN-004**: La sección dice que **no se gestiona en remoto**. Ni el server, ni el panel, ni el locator, ni el agente
  la activan, la desactivan, cambian su lista ni muestran su estado. Cualquier cambio se hace a mano en el device.
- **FR-FDN-005**: La sección dice que la activación es **manual y una sola vez**, en el device y con el PIN2 de la SIM.
  Da pasos numerados desde los ajustes de llamada del device: primero añadir a la lista los números permitidos y después
  activar la marcación fija con el PIN2. Avisa de que el nombre de los menús puede variar según la versión de Android y
  de que la SIM o el operador pueden no admitirla.
- **FR-FDN-006**: La sección dice qué números añadir a la lista antes de activarla: aquellos a los que el device tenga que
  llamar o enviar SMS. Avisa de que una llamada o un SMS a un número que no está en la lista no sale.
- **FR-FDN-007**: La sección avisa de que el PIN2 es distinto del PIN de la SIM, de que se bloquea tras varios intentos
  fallidos y de que entonces hace falta el PUK2 del operador. Dice que el PIN2 y el PUK2 se guardan fuera del repositorio
  y no se escriben en issues.
- **FR-FDN-008**: La sección explica cómo comprobar el resultado tras activarla, sin llamar a un número de emergencia:
  una llamada a un número de la lista sale, una llamada a un número que no está en la lista no sale, y la pantalla de
  estado del locator sigue mostrando «Conexión de comandos: conectada» con datos móviles.
- **FR-FDN-009**: La sección explica cómo deshacerla: desactivarla desde el mismo menú con el PIN2.
- **FR-FDN-010**: La sección no contiene números de teléfono reales, PIN2, PUK2 ni ningún identificador de la SIM. Usa
  valores entre `<…>`, como el resto de `docs/OPERATIONS.md`.

## Criterios de aceptación

- Al leer `docs/OPERATIONS.md`, el operador encuentra la sección y puede activar, comprobar y desactivar la marcación fija
  sin otra fuente, salvo los menús concretos de su versión de Android (FR-FDN-001, 005, 008, 009).
- La sección deja claro que es opcional, independiente y que no se gestiona en remoto (FR-FDN-001, 003, 004).
- Ningún otro fichero del repositorio cambia, salvo la documentación de la factoría y del glosario.
- Una búsqueda en la sección no encuentra números de teléfono, PIN ni PUK reales (FR-FDN-010).
