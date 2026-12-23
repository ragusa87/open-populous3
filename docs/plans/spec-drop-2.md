# Plan: the spec commit 8a2b2519 (vehicle passengers, native tasks 1/3/5/15, ring)

**Status (2026-12-23):** steps 1-9 done. Next: step 10.

The spec commit `8a2b2519` corrected the vehicle passenger rule and traced the native AI's remaining tasks. Each
step is one commit: code, tests, the matching `docs/specs/*.md`, the backlog line removed, the tick here.

1. [x] Riders given an order stay aboard (todo/ai.md): an attack given to a rider drives the vehicle there
   (`order_aboard`); a balloon puts him off within 1040 of his target, a boat once parked by the shore; a
   firewarrior fights from the vehicle (already ours). Seat swapping (seat 0) left out: our vehicles move whoever
   drives.
2. [x] `ATTACK_BY_BOAT`/`_BALLOON` landing (todo/ai.md): the voyage gives its riders their attack orders aboard
   (step 1) instead of putting them off itself; firewarriors stay aboard.
3. [x] A shaman aboard casting out of range (todo/units.md): her vehicle carries her towards the target until in
   range (the shore stop answered: a boat parks just off the target shore).
4. [x] `STATE_FETCH_LOST_VEHICLE`'s ferry (todo/ai.md).
5. [x] `STATE_FIREWARRIOR_DEFEND` (task 15) in `ai_post_defender` (todo/ai.md).
6. [x] `STATE_HOUSE_A_PERSON` (task 3).
7. [x] `STATE_BRING_NEW_PEOPLE_BACK` (task 5).
8. [x] `STATE_FETCH_WOOD` (task 1).
9. [x] The goal sweep order (todo/ai.md).
10. [ ] The guard post ring (todo/campfire.md), now measured.
