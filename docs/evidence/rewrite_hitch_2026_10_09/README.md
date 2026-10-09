# Architect rewrite hitch — 2026-10-09

The solo Ascent workload commits a facility rewrite every 180 ticks (3 s). Each one
made a 28–51 ms frame, a regular stutter well over the Desktop event budget of
33.3 ms. This record attributes that frame and measures three changes against it.

## Method

Four screenshot-free 7,200-tick runs of the same workload on the same development
machine, Desktop preset, seed 1, 24 × 17 × 8 grid:

```bash
OBSERVED2_ASSET_ROOT="$PWD/assets" OBSERVED2_CONFIG_DIR=<empty dir> OBSERVED2_SEED=1 \
OBSERVED2_CAPTURE_SOLO_ROUTE=<out dir> OBSERVED2_CAPTURE_HEX_WFC_UNCAPPED=1 \
cargo dev-run -p observed_game
python3 tools/check_quality_report.py <out dir>/timings.json --preset desktop
```

Each commit in `timings.json` now also carries the main schedule's CPU time and every
Update/PostUpdate span on the commit frame and the frame after it (`commits[].spans`),
and the exterior rebuild is timed directly (`view[]` entries of kind `exterior_delta`).
Neither existed before this record. The rewrite costs below come from those spans.

## Where the commit frame went (run 1)

The worst rewrite frame was 50.9 ms, and the main schedule's CPU time accounts for all
of it. About 17 ms was the simulation tick. On the commit tick that was:

| Phase | Median | What it is |
|---|---:|---|
| `rules_tick` | 4.6 ms | The rules' beat: the Rogue, every Observer bot, economy, Guardians |
| `loyal_architects` | 3.6 ms | The team's bot Architect deciding, on the same tick |
| `geometry_projection` | 2.6 ms | Projecting the rewritten cells |
| `route_refresh` | 2.0 ms | A spawn-to-exit A* whose only reader is the lantern glow |
| `logical_commit`, `replay_recording` | 1.1 ms each | |

The other roughly 23 ms was presentation. The single largest item was the exterior
silhouette rebuild (`exterior::rebuild_changed`): it rebuilt every touched cell and its
six neighbours in one frame, with no budget, at 0.4–16.9 ms (median 4.9 ms). It
outweighed the extra cell streaming (+2 ms) and visibility work (+2.6 ms) that new
geometry also costs. The lantern guide repeated a route search (+1.9 ms) on the same
frame.

## Changes and results

| Run | Change | Rewrite frame median | Rewrite frame max | Commit-tick simulation median |
|---|---|---:|---:|---:|
| [1](performance/1-start.json) | Start | 40.1 ms | 50.9 ms | 16.7 ms |
| [2](performance/2-exterior-budget.json) | Exterior rebuild within 2 ms a frame | 38.1 ms | 43.0 ms | 16.8 ms |
| [3](performance/3-route-lantern.json) | + lazy route cost, lantern guide a frame later | 34.2 ms | 41.7 ms | 14.6 ms |
| [4](performance/4-bot-offset.json) | + bot Architects decide half a beat off the rules beat | **29.4 ms** | **40.7 ms** | **10.8 ms** |

1. **Exterior budget.** Changed cells and their neighbours are queued, then rebuilt
   within 2 ms a frame, at least one per frame. Each old skin stays until its replacement
   spawns in the same frame, so a queued cell never shows a hole. The near skin is hidden
   behind detailed geometry anyway (`sync_visibility`), so the lag shows only at distance.
   Captures with deterministic residency still rebuild everything at once. The largest
   exterior rebuild in one frame fell from 16.9 ms to 4.2 ms, and the two hitches over
   50 ms are gone.
2. **Route and lantern.** `spawn_to_exit_cost` is now computed on first use rather than
   on every commit. It is excluded from the snapshot and digest, and the cache-staleness
   test still compares it with a fresh search every tick. The lantern guide no longer
   refreshes on the frame a rewrite lands, only on the next one. Run 3 also isolates this
   pair: it is run 4 with the bot offset set to 0, so its simulation matches runs 1 and 2
   exactly.
3. **Bot Architect offset.** `run_bot_architects` already staggered teams so "no one
   frame pays for two decisions", but team 0's phase was 0, which is the rules beat. The
   solo workload's commits come from the Rogue, which plays on the beat, so the loyal
   bot's decision (3.6 ms, usually not a play) stacked on every rewrite. It now decides 30
   ticks after the beat. This changes when bot plays happen, so `ASCENT_INPUT_VERSION`
   is now **2** and peers on different builds refuse each other's frames. A new test
   checks that no team's phase is the beat and no two teams share one.

## What this does not establish

**Desktop is still red.** Run 4 measures p95 19.0 ms and maximum 40.7 ms
([budget check](performance/4-bot-offset-budget.json)). The remaining rewrite frame is
about 11 ms of simulation (the Rogue's beat plus the commit) and 18 ms of presentation
(streaming, visibility, two per-frame systems near 2 ms each).

**p95 is not resolved by these runs.** It was 17.6, 17.4, 19.0 and 19.0 ms. The
CPU-side spans for every district are the same across all four runs, to within tens of
microseconds. Runs 1 and 2 share an identical simulation and differ by 0.2 ms. Runs 3
and 2 also share one but differ by 1.6 ms. So the movement lies outside the measured
CPU work (render, GPU or present) and needs repeated matched runs to separate from
noise. These are single runs on one machine, not a statistical claim.

Moving-camera checks, Deck, physical LAN and human feel remain open.

## Bot pacing baseline

[bot-pacing-before-offset.txt](bot-pacing-before-offset.txt) and
[bot-pacing-after-offset.txt](bot-pacing-after-offset.txt) are the
`production_ascent_pacing` instrument (in `observed_match`) either side of the bot
offset. Outcomes, decision minutes and play counts are the same on every seed, so the
offset moves the decision's cost without changing how the bots play.
It runs production solo and two-Observer rosters with bots in every seat, driven as the
game drives them. Seeds 1–3 reach the summit in 4.2–4.5 minutes. Seed 4 is lost
to the first catch at 0.5 minutes. In solo, a catch is the whole loyal team jailed, so it
decides the match at once. Bots never stand still and are rarely caught, so this is a
floor to compare a human session against, not the 20–30 minute target itself.
