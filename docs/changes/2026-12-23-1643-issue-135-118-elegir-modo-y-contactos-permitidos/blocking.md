# Blocking review findings (round 1)

## R1-01 [spec] `server/static/call_policy.js:61`

FR-CALLPANEL-028: 'Con 1000 números permitidos, la página no añade ninguno más y muestra un mensaje que dice que se alcanzó el máximo.' The MAX_NUMBERS check only exists in addNumber (the «Añadir» button). Ticking a contact checkbox pushes its number with no limit check, so with 1000 allowed numbers the page still adds a 1001st, and the save then fails on the server with a generic 'No se guardó' message. Suggested fix: in the checkbox change handler, when allowed.length >= MAX_NUMBERS and the number is not already allowed, revert box.checked to false and show the same maximum message.

Triage: Confirmed: call_policy.js:59-66 pushes a contact's number on checkbox change without the MAX_NUMBERS check that addNumber (line 161) has, so FR-CALLPANEL-028 is unmet when adding via a contact.

