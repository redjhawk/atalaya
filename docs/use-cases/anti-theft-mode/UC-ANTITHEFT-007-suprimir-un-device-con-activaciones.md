# UC-ANTITHEFT-007: Suprimir un device con activaciones del modo antirrobo

Especificación: `docs/specifications/anti-theft-mode/functional.md`; supresión en `docs/specifications/device-deletion/functional.md` (FR-DELETE-012).

## Actor

Persona del panel, que suprime un device (UC-DELETE-001).

## Precondiciones

- El device cumple las condiciones de supresión.
- Tiene activaciones del modo antirrobo con sus eventos, cerradas y, quizá, una vigente.

## Flujo principal

1. La persona suprime el device (UC-DELETE-001).
2. El server borra, en la misma operación, las activaciones del device y sus eventos, también una vigente.
3. Un `device add` posterior con el mismo id empieza con `GET /anti-theft/{device}/history` igual a
   `{"activations": []}`.

## Flujos alternativos

- **A1. Otros devices**: sus activaciones y eventos no cambian.

## Flujos de error

- **E1. Supresión rechazada** (UC-DELETE-002): no se borra ninguna activación ni evento.

## Postcondiciones

- Éxito: no queda ninguna activación ni evento del device.

## Requisitos cubiertos

FR-ANTITHEFT-022, FR-ANTITHEFT-028.
