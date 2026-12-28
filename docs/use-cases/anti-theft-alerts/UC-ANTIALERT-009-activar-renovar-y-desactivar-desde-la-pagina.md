# UC-ANTIALERT-009: Activar, renovar y desactivar desde la página

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- La página del modo antirrobo del device está abierta (UC-ANTIALERT-008).

## Flujo principal

1. La página muestra «Inactivo».
2. La persona pulsa «Activar». Mientras espera la respuesta, ningún botón se puede pulsar.
3. El server activa (`FR-ANTITHEFT`) y registra el aviso (UC-ANTIALERT-003).
4. La página muestra «Activo hasta HH:MM» y vuelve a cargar los avisos, donde el evento aparece con sus destinatarios.
5. La persona pulsa «Renovar» o «Desactivar» y la página muestra el estado nuevo de la misma forma.

## Flujos alternativos

- **A1. Fin que no es de hoy** (paso 4): «Activo hasta dd/mm/aaaa hh:mm», en la zona del navegador.

## Flujos de error

- **E1. `409`** (paso 5): la página muestra «No hay activación vigente»; el estado mostrado no cambia.
- **E2. Otro fallo**: la página dice que no se pudo hacer la acción; el estado mostrado no cambia.

## Postcondiciones

- La página muestra el estado que dice el server tras la acción.

## Requisitos cubiertos

FR-ANTIALERT-059, FR-ANTIALERT-060.
