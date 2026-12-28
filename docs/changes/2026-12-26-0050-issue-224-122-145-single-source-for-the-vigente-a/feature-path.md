# Feature path: una sola regla de vigente (issue #224)

Cambio interno sin comportamiento nuevo: el panel y el device siguen viendo lo que ya define `anti-theft-mode`. Este
recorrido comprueba que ambos coinciden (FR-ANTITHEFT-017, FR-ANTITHEFT-032).

Datos de partida: el device de prueba, dado de alta con su huella de ejemplo al arrancar el server. Valores ficticios.
El device consulta su estado por el device API con su huella.

Quedan para los tests de integración, con el reloj del server controlado: la coincidencia un instante antes del fin,
en el fin exacto y después (criterio 10 de `anti-theft-mode`).

## 1. El panel y el device coinciden

1. Si la persona del panel ve una activación vigente del device de prueba, la desactiva. Pide la activación vigente y
   observa `activation` `null`.
2. El device pide su estado. Observa `active` `false` y `ends_at` `null`.
3. La persona del panel activa el modo antirrobo. Observa una activación vigente con su `ends_at`.
4. Pide la activación vigente. Observa la misma activación, con el mismo `ends_at`.
5. El device pide su estado. Observa `active` `true` y el mismo `ends_at`.
6. La persona del panel renueva. Observa un `ends_at` posterior.
7. El device pide su estado. Observa `active` `true` con ese nuevo `ends_at`.
8. La persona del panel desactiva. Observa la activación cerrada con `DEACTIVATED`.
9. El device pide su estado. Observa `active` `false` y `ends_at` `null`; la persona del panel pide la activación
   vigente y observa `null`, y al renovar observa un rechazo por conflicto.
