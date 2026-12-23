# UC-LOCCONTACTS-003: Sincronizar al arrancar y cada 24 horas

Especificación: `docs/specifications/locator-contact-sync/functional.md`.

## Actor

Locator.

## Precondiciones

- El locator tiene el permiso `READ_CONTACTS`; el device está dado de alta.

## Flujo principal

1. Arranca el servicio de ubicación (también tras arrancar el device o tras morir el proceso).
2. El locator hace una sincronización de la agenda (flujo de UC-LOCCONTACTS-001, pasos 3 a 7).
3. El server responde `200`; el locator anota cuándo fue la última sincronización aceptada.
4. Pasan 24 horas desde esa sincronización aceptada sin que la agenda cambie.
5. El locator vuelve a sincronizar, con la agenda leída en ese momento.

## Flujos alternativos

- **A1. Sincronización en curso** (pasos 1 y 4): un motivo que llega con una sincronización en curso da una más cuando
  esta termina, no varias; nunca hay dos a la vez.
- **A2. Cambio de la agenda antes de las 24 horas** (paso 4): se sincroniza por UC-LOCCONTACTS-001; el plazo de 24 horas
  cuenta desde la última sincronización aceptada.

## Flujos de error

- **E1. Falla la sincronización** (pasos 2 o 5): ver UC-LOCCONTACTS-004; el plazo de 24 horas solo cuenta desde una
  sincronización aceptada.
- **E2. Sin permiso** (paso 2 o 5): ver UC-LOCCONTACTS-005.

## Postcondiciones

- La foto del server no tiene más de 24 horas de antigüedad respecto a la agenda mientras haya permiso y red.
- Solo se guarda lo necesario para saber cuándo toca la siguiente sincronización.

## Requisitos cubiertos

FR-LOCCONTACTS-010, FR-LOCCONTACTS-012, FR-LOCCONTACTS-013, FR-LOCCONTACTS-014, FR-LOCCONTACTS-021.
