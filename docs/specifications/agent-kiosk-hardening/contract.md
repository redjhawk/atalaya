# Contract: agent kiosk hardening ↔ locator

Shared by the `agent` change (consumer) and the `locator` change (producer). Neither side depends on the other's code:
the agent is tested with a fake state file and fake Android commands; the locator is tested by reading its manifest and
the file it writes. Nothing here crosses the network (ADR 0003): both sides are on the same device.

## 1. Kiosk state file

The locator publishes the kiosk state it decided (`FR-KIOSK-008`) so the agent can follow it
(`FR-AGENTKIOSK-001`).

| Item | Value |
| --- | --- |
| Path | `<locator filesDir>/kiosk-state`, i.e. `/data/data/com.jorge.locator/files/kiosk-state` on the device |
| Type | UTF-8 text file |
| Content | exactly one of the two lines `LOCKED\n` or `NORMAL\n` (string, no spaces, no other text) |
| Writer | the locator only; the agent only reads it (as root) and never writes or deletes it |
| Reader | the agent, with `cat`, every second while it follows the kiosk state |

Rules:

- `KioskController.reevaluate()` writes it on every evaluation, **before** it shows or hides the kiosk, with the same
  decision it applies: `LOCKED` when `locked` is true, else `NORMAL`. It is rewritten only when the content differs
  from the last content written by this process, and always on the first evaluation of a process (so a stale value from
  before a reboot is replaced).
- The write is atomic (temporary file in the same directory, then rename), so the agent never reads a partial value.
- The state is the decision, not what is on screen: it stays `LOCKED` when Android refused to show the kiosk.
- A file that is absent, empty, or any other content is **unreadable** for the agent (locator not started yet, locator
  uninstalled, older locator). The agent never infers `LOCKED` from it.
- The file holds no ids, times, locations or schedules.

Examples (file content): `LOCKED\n` · `NORMAL\n`.

## 2. Kiosk as a home screen

So that Android can make the kiosk the home screen (`FR-AGENTKIOSK-003`), the locator manifest declares an alias of the
existing kiosk activity:

| Attribute | Value |
| --- | --- |
| Element | `<activity-alias>` inside `<application>` |
| `android:name` | `.kiosk.KioskHome` (class `com.jorge.locator.kiosk.KioskHome`) |
| `android:targetActivity` | `.kiosk.ClockLockActivity` |
| `android:exported` | `true` |
| `android:enabled` | `true` (the agent never enables or disables components) |
| Intent filter | one, with action `android.intent.action.MAIN` and categories `android.intent.category.HOME` and `android.intent.category.DEFAULT` |

`ClockLockActivity` itself is unchanged: `exported="false"`, `singleInstance`, `excludeFromRecents`. The alias adds no
permission. With the agent not hardening, the alias is never the home holder; it only makes the locator eligible for the
home role.

## 3. Components the agent uses on the locator

| Use | Value |
| --- | --- |
| Return the kiosk to the front | `am start -n com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity` (as root; the activity stays non-exported) |
| Home role holder while hardened | package `com.jorge.locator` (`LOCATOR_PACKAGE`), through the alias of section 2 |
| Foreground the agent treats as the kiosk | component `com.jorge.locator/com.jorge.locator.kiosk.ClockLockActivity`, or the alias `com.jorge.locator/com.jorge.locator.kiosk.KioskHome` |

The package part follows `LOCATOR_PACKAGE`; the class names are fixed.

## 4. Compatibility and errors

- A locator without section 1 (older build): the file never exists; the agent treats the state as unreadable, so it
  applies no hardening and removes any recorded one after its start-up grace (technical specification, "State
  source").
- A locator without section 2: setting the home role holder to the locator fails; the agent logs one line, applies the
  other steps and retries the home step each second while `LOCKED` (`FR-AGENTKIOSK-016`).
- The agent change and the locator change may merge in any order; hardening works only when both are on the device.
