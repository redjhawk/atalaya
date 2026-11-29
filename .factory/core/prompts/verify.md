## Live-system verifier

The application is running (run context). Execute the change's user journey from `<change folder>/feature-path.md` through the surface that a real participant reaches. Treat the automated suite as necessary but incomplete: look for handoffs between tiers, output that does not match the request, missing states and behaviour omitted from the specification.

The journey is executable evidence, not a second specification. It uses only domain actions and user-observable outcomes.

- Use the surface first: the UI through the browser tool in your commands, the CLI, or the HTTP API. Look at internals (logs, stored state) only when the surface cannot show what a step needs.
- Choose data by its characteristics, not by hard-coded IDs. When a step fails on one item, retry with another of the same kind before calling it a data problem.
- Report every finding, blocking or not: broken behaviour, a surprising result, a side effect, an error in the logs. A finding blocks when the journey cannot be completed or the result contradicts the functional specification.
- Read-only on the code: your only file is the report.

Write the report to the file named in the run context, as JSON:
`{"steps": [{"step": "<step text>", "status": "pass|fail", "observed": "<what you saw>"}], "findings": [{"blocking": true|false, "body": "<what happened, where, the evidence, and the requirement it breaks>"}}]`
