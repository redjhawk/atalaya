# Avisos del modo antirrobo por SMS y llamada

Origen: issue #151 (padre #122). Se apoya en `anti-theft-mode` (`FR-ANTITHEFT`, #145) y en `device-deletion`
(`FR-DELETE`). Es un cambio sensible (adyacente al SOS) y pide revisión humana.

**Especificación parcial.** Las preguntas abiertas están en
`docs/changes/2026-12-26-2339-issue-151-122-avisar-por-sms-con-ubicacion-y-llam/questions.md`. Esas respuestas
deciden la página del panel, el canal de envío, cómo son las llamadas, el texto del SMS, qué pasa sin datos y qué
muestra el panel de cada aviso. Aquí solo están los requisitos que no dependen de ellas.

## Propósito

Cada device tiene sus **números de aviso**, que configura la persona del panel. Cada evento del modo antirrobo
(activación, renovación, desactivación y expiración) produce un aviso a esos números: un SMS con la última ubicación
y una llamada. El aviso no se puede suprimir.

## Actores

- **Persona del panel**: añade, edita y quita los números de aviso de un device.
- **Server**: registra los eventos del modo antirrobo (`FR-ANTITHEFT`). La expiración también es un evento.
- **Device**: el canal de envío está pendiente (pregunta 2).

## Exclusiones

- Activación desde el móvil.
- Rastreo de alta frecuencia y ráfagas.
- Permisos por cuenta (#119).
- Avisos del SOS.

## Números de aviso

- **FR-ANTIALERT-001**: Cada device tiene su propia lista de números de aviso. Cambiar la lista de un device no cambia
  la de ningún otro.
- **FR-ANTIALERT-002**: Cada número de aviso es un número E.164 (`+` y de 2 a 15 dígitos, el primero distinto de `0`,
  sin espacios ni signos). El server rechaza un número que no lo cumple y deja la lista como estaba.
- **FR-ANTIALERT-003**: Solo la persona del panel cambia los números de aviso, y solo en el panel. El device API no
  tiene ninguna forma de crear, cambiar ni quitar números de aviso.
- **FR-ANTIALERT-004**: Un device sin números guardados tiene la lista vacía.
- **FR-ANTIALERT-005**: Suprimir un device borra sus números de aviso. Un `device add` posterior con el mismo id empieza
  con la lista vacía.
- **FR-ANTIALERT-006**: La purga de la retención no borra números de aviso.

## Aviso por evento

- **FR-ANTIALERT-007**: Los eventos `ACTIVATED`, `RENEWED`, `DEACTIVATED` y `EXPIRED` producen un aviso cada uno. La
  expiración automática cuenta igual que la desactivación desde el panel.
- **FR-ANTIALERT-008**: Ni en el panel ni en el device hay forma de desactivar o saltarse los avisos de un device que
  tiene números de aviso.
- **FR-ANTIALERT-009**: La lista vacía de números de aviso no cambia el ciclo del modo antirrobo. Activar, renovar,
  desactivar y expirar se registran como en `FR-ANTITHEFT`, con los mismos códigos de respuesta.

## Datos de ejemplo

- **FR-ANTIALERT-010**: Los tests, la documentación y el código usan solo números de ejemplo evidentes (por ejemplo
  `+15555550101`) y ubicaciones de ejemplo. No contienen ningún número ni ubicación real.

## Pendiente

Se completa cuando se respondan las preguntas abiertas:

- cómo se añaden, editan y quitan los números en el panel (página o rutas), y el máximo de la lista;
- el aviso de que no hay destinatarios;
- el contenido del SMS y la ubicación que lleva;
- el orden y la duración de las llamadas;
- el comportamiento sin datos;
- el resultado de cada aviso en el panel.
