# Follow-ups of #13

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-03 Problem:** `server/src/telemetry/batch.rs:23,36,209` keeps the client id as a bare `String

**Problem:** `server/src/telemetry/batch.rs:23,36,209` keeps the client id as a bare `String`, while `server/src/devices.rs` wraps validated identifiers in newtypes (`DeviceId`, `Fingerprint`).

**Suggested work:** add `ClientId(String)` with `parse` and `as_str`, and use it for `Fix::id` and `Sample::id`.

## R1-04 Problem:** `server/src/telemetry/batch.rs:55-78,158-184` lists each enum's wire values thr

**Problem:** `server/src/telemetry/batch.rs:55-78,158-184` lists each enum's wire values three times (`as_str`, the parse match, the rule message).

**Suggested work:** add `fn parse(&str) -> Option<Self>` (or `const ALL`) next to `as_str`, use it in `read_fix`/`read_sample`, and derive the rule text from it.

## R1-05 Problem:** `server/src/telemetry/batch.rs:228-231,185`: the struct `Fields` has a field na

**Problem:** `server/src/telemetry/batch.rs:228-231,185`: the struct `Fields` has a field named `fields`.

**Suggested work:** rename the field to `map` (or the struct to `Object`), and add `fn has(&self, name: &str) -> bool` for the `signal` check.

## R1-06 Problem:** `server/src/telemetry.rs:200` `invalid(...) -> Response` and `server/src/teleme

**Problem:** `server/src/telemetry.rs:200` `invalid(...) -> Response` and `server/src/telemetry/batch.rs:91` `invalid(...) -> Invalid` share a name.

**Suggested work:** rename the response builder (e.g. `rejected_batch`), next to `unauthorized` and `database_unavailable`.

## R1-07 Problem:** `server/src/telemetry.rs:85` repeats the body limit as the literal "1 MiB" besi

**Problem:** `server/src/telemetry.rs:85` repeats the body limit as the literal "1 MiB" beside `BODY_LIMIT` (line 22).

**Suggested work:** build the message from the constant, or keep a `BODY_LIMIT_TEXT` constant beside it.

## R1-08 Problem:** `server/tests/operator_flows.rs:99,205` duplicate `Db::fix_ids` and `Reply::jso

**Problem:** `server/tests/operator_flows.rs:99,205` duplicate `Db::fix_ids` and `Reply::json` from `server/tests/common/mod.rs`.

**Suggested work:** move a path-based `fix_ids` and a `json_or_text(&[u8]) -> Value` into `common/mod.rs`, have the existing helpers delegate to them, and drop the local copies.

## R1-09 Problem:** `server/tests/telemetry.rs:13` (`fixes_of_batch_3_2`, `samples_of_batch_3_2`) a

**Problem:** `server/tests/telemetry.rs:13` (`fixes_of_batch_3_2`, `samples_of_batch_3_2`) and `server/tests/telemetry_batch.rs:37-90` (tc_042) spell out the same stored rows of `BATCH_3_2`.

**Suggested work:** move the two helpers next to `BATCH_3_2` in `server/tests/common/mod.rs` and reuse them in tc_042.

## R1-10 Problem:** `server/tests/contract.rs:119-145` (TC-065) finds the retry guidance with keywo

**Problem:** `server/tests/contract.rs:119-145` (TC-065) finds the retry guidance with keyword heuristics (`contains("not")`, any "401"/"503" on a line about resending). A rewording that keeps the contract can break it, and some wrong text can pass.

**Suggested work:** give the README contract a structured element (e.g. a status table with a `Resend?` yes/no column) and parse that in TC-065.

## R1-11 Problem:** `server/src/telemetry/batch.rs:316,329`: `the_body_is_checked_before_its_items`

**Problem:** `server/src/telemetry/batch.rs:316,329`: `the_body_is_checked_before_its_items` and `the_first_problem_is_named_with_its_path` each assert 4-5 unrelated messages, and they duplicate integration cases TC-036/TC-055/TC-056.

**Suggested work:** drop the duplicated unit cases, or split them into one test per rule, or use a table that collects the mismatches.

## R2-03 Problem:** `server/tests/common/mod.rs:55,61`: `VALID` and `VALID_2` copy the `F1` and `F2

**Problem:** `server/tests/common/mod.rs:55,61`: `VALID` and `VALID_2` copy the `F1` and `F2` literals (lines 44, 48) inside `{"fixes":[...]}`; editing a fix leaves its batch silently different.

**Suggested work:** build the batches from the fix literals (a shared literal macro with `concat!`, or functions like `fixes_only(&[F1])`), as `fix(id)` and `sample(id)` already do.
