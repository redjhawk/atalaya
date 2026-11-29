# Issue #15 [#2] Server: estado del device en el panel (batería, cobertura, última vez visto)

## Parent

#2

## What to build

Junto al mapa, el responsable del device ve su batería, su cobertura y hace cuánto se supo de él por última vez, para distinguir un device apagado de uno sin cobertura.

## Acceptance criteria

- [ ] Un endpoint del panel devuelve la última batería, el último estado de red y el último contacto del device.
- [ ] El panel muestra nivel de batería y si está cargando, tipo de red y señal, y "última vez visto" como tiempo transcurrido.
- [ ] Si el device nunca ha reportado, el panel lo indica.
- [ ] El último contacto se conserva aunque sus fixes ya se hayan purgado.

## Blocked by

- #13
- #14


## Comments by trusted authors

