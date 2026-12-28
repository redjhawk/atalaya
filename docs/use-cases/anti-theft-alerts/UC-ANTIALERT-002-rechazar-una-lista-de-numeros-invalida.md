# UC-ANTIALERT-002: Rechazar una lista de números de aviso inválida

Especificación: `docs/specifications/anti-theft-alerts/functional.md`.

## Actor

Persona del panel.

## Precondiciones

- El device está dado de alta y tiene una lista guardada (por ejemplo «Ejemplo A» y «Ejemplo B»).

## Flujo principal

1. La persona envía `PUT /anti-theft/{device}/alert-numbers` con «Ejemplo A», «Ejemplo B» y «Ejemplo C» escrito
   `+34 600 000 000`.
2. El server detecta que el tercer número es igual al primero, comparados en E.164.
3. El server responde `400 Bad Request` con un texto en español que dice que el número está repetido y cuál es (su
   posición y lo escrito).
4. La lista guardada no cambia y no se crea ningún comando.

## Flujos alternativos

- **A1. Número no válido** (paso 2): un número alemán (`+49 30 000000`), de otra longitud, con letras o con un `0` tras
  el prefijo. El texto dice que no es válido, con su posición y lo escrito.
- **A2. Nombre no válido** (paso 2): vacío, solo espacios o de más de 50 caracteres. El texto dice cuál es y qué se
  escribió.
- **A3. Más de 5 números** (paso 2): el texto lo dice.
- **A4. Cuerpo que no es JSON con la forma `{"numbers": [...]}`**: `400` igual.

## Flujos de error

- **E1. Device inexistente**: `404 Not Found`; no se crea nada.
- **E2. Fallo de la base de datos**: `503 Service Unavailable`; la lista no queda a medias.

## Postcondiciones

- La lista guardada y los comandos del device no han cambiado.

## Requisitos cubiertos

FR-ANTIALERT-002, FR-ANTIALERT-011, FR-ANTIALERT-012, FR-ANTIALERT-013, FR-ANTIALERT-014, FR-ANTIALERT-018,
FR-ANTIALERT-019.
