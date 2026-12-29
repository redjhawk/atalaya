# Follow-ups of #238

Non-blocking review findings. Issues were opened only for those with a named consequence.

## R1-01 `server/src/anti_theft.rs:342`: return a `changed` bool from the match arms instead of inf

`server/src/anti_theft.rs:342`: return a `changed` bool from the match arms instead of inferring it from `code == StatusCode::CREATED`.

## R1-02 `server/src/anti_theft.rs:269` and `:517`: extract a `push_notice(&state, device, notice)`

`server/src/anti_theft.rs:269` and `:517`: extract a `push_notice(&state, device, notice)` helper for the duplicated `if let Some(id) = notice { state.connections.deliver(..) }` block.

## R1-03 `server/src/anti_theft.rs:343-350`: rename local `notice` to `notice_id` (or rename the fu

`server/src/anti_theft.rs:343-350`: rename local `notice` to `notice_id` (or rename the function) and consider a small struct for `Outcome::Done` instead of a three-value tuple.
