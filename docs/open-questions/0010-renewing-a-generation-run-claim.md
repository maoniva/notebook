# Renewing a generation run claim

**Comes up again when:** two devices are found to have transcribed the same pages of one generation run; or a run
on one device is often taken over from another while it was only slow; or the limit on the free plan's rows written
in a day stops mattering.

**The idea:** the device that holds a generation run claim writes the run's record again before each commit, with a
new time. The Worker's compare-and-swap then orders that write against any takeover: a device that takes the run
over in the same instant is refused, because the version it read is no longer the server's, and it sees a claim
that is fresh.

**For it:**

- It closes the one race `docs/design/transcriptions-across-devices.md` leaves open ("The run, step by step"): a
  takeover that lands between a device agreeing on its claim and committing lets both devices read the same pages.
- "Quiet" would be measured from the claim's own time, written by one device, and a run that waits fifteen minutes
  for one provider call could renew on a timer and never look quiet.

**Against it:**

- The spec decides that the run's record changes only when the run is claimed and released (#188), so that another
  device's progress strip is worked out from the generations that arrive and the record stays still.
- Each renewal is a push of about five rows written on the free plan, for a run that is nearly always alone on its
  device.
- The race needs a press of Continue on a second device within milliseconds of the first device's answer, after ten
  minutes with no generation.

**Decided for now** (the design note of Phase 4.4, 23 November 2026): no renewal. A device agrees on its claim with
the server before its first request and before each commit, which costs a pull that writes nothing, and the race is
a row in `docs/not-yet.md`.
