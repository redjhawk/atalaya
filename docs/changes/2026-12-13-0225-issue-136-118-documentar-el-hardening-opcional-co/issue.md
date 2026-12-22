# Issue #136 [#118] Documentar el hardening opcional con FDN

Part of #118

**Outcome**
`docs/OPERATIONS.md` describe la activación manual, una sola vez, de Fixed Dialing Numbers en la SIM con PIN2, como capa extra e independiente que no se gestiona en remoto.

**Componente:** docs.

## Comments by trusted authors

### redjhawk at 2026-12-21T20:58:51Z

La sección de FDN ya está en `docs/OPERATIONS.md` de `main` (sección 9, PR #178) y cubre FR-FDN-001..010. Trae `main` a la rama y apunta en `apps/locator/README.md` a `docs/OPERATIONS.md`, sección 9. No hay más pasos que verificar en el sistema en marcha.

### redjhawk at 2026-12-21T21:15:32Z

El check `checks` del Locator falló por `MutualTlsTest > a replaced key no longer presents the old certificate`, un test inestable que este PR no toca (solo cambia documentación). Lo he relanzado y ha pasado. Sigue con el merge.

