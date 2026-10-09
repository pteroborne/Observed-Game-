# Solo playtest — 2026-10-09

Will's solo session on `main` at `8c109d26`, Desktop preset, 5120 × 1352. This is the
first session with playtest markers (F8) and automatic pacing reports. Everything the game
wrote is preserved in [the evidence folder](../evidence/playtest_2026_10_09/). Screenshots
are scaled to half width; [a full-resolution crop](../evidence/playtest_2026_10_09/marker-001-ceiling-crop.png)
keeps the ceiling defect.

## The three matches, from the pacing reports

| Match | Seat | Match time | Outcome | What happened |
|---|---|---|---|---|
| 1 | Observer | 1.8 min | Rogue victory | Still on floor 1. The body fell into true void on the last tick (`corrupted_minutes` is one tick), and the solo team had no one left. The Rogue desk appeared on that final frame, so the report says `architect`. |
| 2 | Observer | 7.3 min | Rogue victory | Floors 2, 3 and 4 reached at 0.6, 1.1 and 2.5 min. 4.2 min moving, 3.1 min still, 0.6 min below the best floor. Caught once at the end, which in solo decides the match. The bot Architect played 10 cards and sat ready for 6.5 of 7.3 minutes. |
| 3 | Architect | 0.4 min (1.2 min real) | Left | About 48 s paused on the Architect help screens, then 22 s of play. No markers. |

## Findings

1. **Architect seat unusable: fixed.** Will reported a body's view with no desk and no
   "looking through eyes" bar, after closing the help with the mouse. The desk's
   build-once resources (`Board`, `Stack`, `CardArt`, `Building`) were never removed
   when a match ended, but the cameras and entities they guard leave with it. After
   match 1 ended at the Rogue desk, match 3's Architect desk found the old board, built
   no camera, and so never appeared. They are now removed on exit
   (`architect::cleanup`). The regression test
   `a_second_desk_is_built_after_a_first_match_ends` failed before the fix (no board
   camera in the second match) and passes after. Two further tests cover the solo seat
   after its help, and V and Esc returning from an Observer's eyes. A capture at
   5120 × 1352 ruled out resolution.
2. **Ceiling z-fighting along cell borders: fixed.** Marker 1: seed
   `1791573757426465040`, tick 311, spawn cell `[0,0,0]`. An ignored diagnostic
   (`geometry::tests::playtest_ceiling_overlaps_near_spawn`) rebuilt that facility,
   with a matching content hash, and found 0.5 m strips untagged at exactly ceiling
   height along doorways. Backrooms low editions squeeze a tall module's 72-128
   lintels into the 56-58 ceiling band, and the authored low modules' door headers
   started at the slab's underside. Both drew another material in the ceiling's plane.
   Squeezed lintels are now tagged as ceiling, so they merge with it, and headers stand
   on the slab. After the rebuild, every overlap at that height is ceiling against
   ceiling. [The replay of marker 1's pose](../evidence/playtest_2026_10_09/marker-001-replay-after-fix.png)
   shows the same corridor without the wedges.
   **Distant flicker (markers 3 and 4): fixed.** A new `OBSERVED2_MARKER_SWEEP=<n>` takes
   `n` stills turning 0.002 rad apart from a marker's pose. The differences
   ([marker 3](../evidence/playtest_2026_10_09/marker-003-sweep-difference.png)) show no
   fighting surfaces. They show sub-pixel shimmer on thin detail: Library slats, distant
   shelves, light strips. Temporal anti-aliasing exists to settle exactly that, but it
   discarded its history on any frame the stream spawned or removed a cell anywhere. In
   the 7,200-tick workload that was 1,074 of 7,658 frames, one walking frame in seven
   shown unfiltered. Now only changes within 24 m and one storey of the eye reset it,
   along with rewrites and camera jumps as before: 22 frames in the same workload, in two
   runs. `only_nearby_streaming_discards_temporal_history` covers the rule.
3. **The anchor does not hold a Guardian off: changed.** A Guardian was
   `FrozenByAnchor` only while it stood in the anchored room, so it walked up to and
   over the lantern and stuck there (marker 5). Will chose a 360-degree watcher, majors
   only: an anchored lantern now freezes a major it can see in any direction, within
   an Observer's sight reach (56 m), not through walls. Minors are unaffected.
   `HEX_INPUT_VERSION` is now 14. A new test fails under the old rule.
4. **Kinetic lance and plumb: tuned, for the next session to judge.** Reach 8 → 12 m,
   push 10 → 12.5 m/s (a slide of about 7.5 m), pull 8 → 10 m/s. A push or pull costs
   7 charge instead of 10 (14 a charge), and a plumb 18 instead of 25 (5 a charge). The
   plumb's direction indicator is **not** changed yet. On the lance, the bob can grow
   only about 7% before an upward-armed bob leaves the hand's bounds
   (`observed_tool`'s `every_design_fits_in_a_hand`). A longer indicator needs a
   different form, such as a short line projected from the muzzle along the armed
   direction. Open, pending Will's preference.
5. **Minor Guardian: first pass, for the next session to judge.** It did not fall
   cleanly onto its side, and it was not frightening the way the major's eye is.
   Behaviour was correct.
   - *The tumble leapt.* Walking a centimetre a frame, the drawn cage jumped
     0.5-0.9 m on every landing, at every heading. Each tip was corrected along the
     walk, but an octahedron tips over one of three edges, up to sixty degrees off it.
     A sharp turn also finished a half-done tip in one frame. Now the tip's own
     displacement is taken off. A tip keeps its direction until it lands, and turning
     back rolls it back down. `the_cage_never_leaps_between_frames` fails on the old code.
   - *Menace.* The minor's struts now wear the major's seam materials, so it is a red-lit
     wire cage rather than brass. Its windows are open from 0.62 to 0.40 of each face, and
     its eye is 1.4 times larger, so the slit pupil that tracks its prey reads through
     the cage. Within 12 m of its prey the cage and eye flare once a beat, quickening from
     0.8 to 2.5 beats a second: under 3 Hz, for photosensitive players. No light is added,
     since up to eight minors may share a floor. [Before and after](../evidence/playtest_2026_10_09/minor-before-after.png),
     [the eye up close](../evidence/playtest_2026_10_09/minor-eye-close.png).
6. **Wanting curiosities: first one built.** A lone "box" in the Backrooms read as
   interesting. Will wants more in-tile variation that asks "why is this here?", like
   Severance's incidental rooms. He chose authored rooms with collision, in a
   mundane-but-wrong tone. The first is [the Backrooms waiting room](../evidence/curiosities/README.md):
   chairs facing a wall, a door with no handle on a wall with nothing behind it, a water
   cooler and an empty coat stand. It turns up in 12 of 24 survey matches. More
   districts are to follow.
7. **View distance resolved.** Questions about what should be visible at a distance
   were answered by walking closer: the space really is open. The pop-in issue reads as
   fixed.

## Accepted as working

- The major Guardian moves only when unobserved, its approach is telegraphed by sound,
  and it was "really cool" and intimidating.
- Performance "seemed really good" and the game "looked great visually" at 5120 × 1352.
  The markers' frame windows put the median at 13–25 ms, with up to 21 frames over
  33 ms in five seconds (marker 5, floor 4). This is a large framebuffer; the feel was
  good, but the numbers are not the Desktop budget.
- View-distance pop-in.

## Process notes

- The markers did their job: the ceiling defect and the anchor state each came with a
  seed, tick, cell and Guardian status.
- The checklist's floor table was not filled in. The pacing reports gave floor times
  without it.
