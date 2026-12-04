---
name: deburr-groom
description: Milestone, design and pack grooming checklist
---

# Grooming

When: at each milestone close, and before the owner accepts a large RFC (GOVERNANCE.md, Grooming).

Milestone grooming, for every open issue in the next milestone and in `Later`:
- [ ] still wanted? duplicates merged? split if it is more than one PR?
- [ ] `size/*` set; `needs-rfc` / `needs-proof` where applicable; `blocked` links its dependency
- [ ] definition of ready: `accepted`, in a milestone, sized, accepted RFC if `needs-rfc`
- [ ] rewrite the milestone description: goal, design link, "Start here, in order", "Exit", non-goals
- [ ] decisions only the owner can take: `needs-owner` with the one question

Design grooming: a dated `YYYY-MM-DD-<rfc>-grooming.md` next to the RFC; one row per claim with
agree / disagree (with the fix) / generalize / tweak; edit the RFC; add a "groomed" line to its
decision log. Keep it a draft until groomed.

Pack grooming (monthly): list packs whose verified range has not advanced; refresh, lower the tier,
or mark unmaintained. Delete nothing without a `declined` decision.
