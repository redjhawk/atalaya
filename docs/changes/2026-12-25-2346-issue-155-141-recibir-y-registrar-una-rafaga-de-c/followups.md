# Follow-ups of #155

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 `server/src/telemetry/batch.rs:176`: `read_burst_fix` builds a `Fix` with `String::new()`

`server/src/telemetry/batch.rs:176`: `read_burst_fix` builds a `Fix` with `String::new()` as id to reuse `read_fix`. Split the id out of the fix reader so the burst path does not fabricate one.

## R1-02 `server/src/bursts.rs:87`: `upload` rebuilds `Result<Path<String>,_>` and placeholder stri

`server/src/bursts.rs:87`: `upload` rebuilds `Result<Path<String>,_>` and placeholder strings to call `identity::authenticate`. Add an identity helper that takes the device id directly.

## R1-03 `server/src/bursts.rs:225`: document on `burst_exists` that it exists for the 404-before-4

`server/src/bursts.rs:225`: document on `burst_exists` that it exists for the 404-before-415 ordering, while `store_file` re-checks inside the transaction.

## R1-04 `server/src/bursts.rs:71`: `store_burst` returns `Option<Vec<..>>` while `store_file` retu

`server/src/bursts.rs:71`: `store_burst` returns `Option<Vec<..>>` while `store_file` returns `Stored`. Use one outcome enum for both.
