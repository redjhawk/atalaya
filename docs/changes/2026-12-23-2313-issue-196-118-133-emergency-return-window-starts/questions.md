# Questions for #196

Context: FR-CALLSCREEN-011 promises that no incoming call is rejected for 5 minutes after an outgoing emergency call
**ends**. Today the locator only sees the call when it is dialled, so the 5 minutes count from dial time: after a call
of more than 5 minutes no window is left once the person hangs up. Without these answers the specification cannot
change, because each answer leads to a different requirement.

1. **How should the return window be measured?** Options:
   - **(a) Longer window counted from dial time.** No new permission. Say how long (e.g. 60 minutes, or 2 hours,
     which is the usual Android default for turning off its own call blocking after an emergency call). A call longer
     than this window still leaves no window after hang-up.
   - **(b) Count 5 minutes from the real end of the call, detected by the locator.** On Android 14, apps can only get
     call state (when a call ends) with `READ_PHONE_STATE`, which FR-CALLSCREEN-024 and FR-FGSERVICE-008 forbid today.
     Choosing this means adding `READ_PHONE_STATE` to the permissions the locator may hold (an amendment to those two
     requirements) and having the operator grant it at deploy time.
   - **(c) Count 5 minutes from the real end of the call, detected by the agent with root** and passed to the
     locator. No new app permission, but this touches the agent (a privileged Magisk change, needs human review) and
     a new local channel from the agent to the locator. It would be split into its own issue.
   - **(d) Keep 5 minutes from dial time** and amend FR-CALLSCREEN-011 to say so, accepting the limitation (Android's
     own emergency-callback handling stays the only protection after long calls).

2. **Should the window survive a restart of the locator process or of the device?** Today it lives only in memory: if
   the process dies or the device restarts during the window, the window is lost and calls are rejected again.
   - **(a) Lose it on restart.** FR-CALLSCREEN-018 (nothing about any call is stored) stays as it is.
   - **(b) Keep it across restarts** by storing only the moment the window closes (no number, no direction). This
     amends FR-CALLSCREEN-018 with that single exception.

3. **Only if you choose 1(b) or 1(c): what happens if the end of the call is never seen** (e.g. the locator process
   dies during the call, or the signal is lost)? Options: (a) the window opens anyway at dial time and lasts a fixed
   maximum (say how long); (b) no window opens until an end is seen.
