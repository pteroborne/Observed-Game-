# Playtest recheck checklist — 2026-10-09

A script for the next human session on `main`, built from the gates that
[the quality bar](../quality/aaa_bar.md) leaves open. It is written for one player
and has an optional section for a second player. Each section closes, or keeps open,
a specific gate, so record a verdict even when the answer is "fine".

## Before you start

- Build and note the commit: `git rev-parse --short HEAD`.
- Presentation preset: Desktop (Settings). Note it if you change it.
- **F8 places a marker.** It saves a screenshot and a JSON record (seed, tick, your
  pose and cell, every major Guardian's position and status, the last five seconds
  of frame times). A notice in the bottom-right corner gives its number and folder.
  The notice appears after the screenshot is taken, so it is not in the image.
  Press F8 the moment anything looks wrong, then write a note against that number
  afterwards. Don't stop to describe it during play.
- Note the wall-clock time when the match starts.

## A. Trust: the 2026-10-07 defects

These were fixed in engineering ([solo report](2026-10-07-solo-quality.md)). Only you
can close them.

| # | Check | Verdict | Markers |
|---|---|---|---|
| A1 | A major Guardian on a ramp or stair: do its feet stay on the surface? | | |
| A2 | Look at a major, including from the side and with it partly behind a doorframe: does it stop at once, every time? | | |
| A3 | Catches happen only when it actually reaches you (same height, close), never through a floor or from across a room | | |
| A4 | Ceilings, standing still, turning slowly and walking: any flicker or overlapping surfaces? | | |
| A5 | Ceilings while the Architect rewrites a nearby hall | | |
| A6 | Every ceiling light is visibly fixed to a ceiling or wall, or hangs from something. Check tall courts and two-level rooms especially | | |
| A7 | Caught: does the transition hitch? **Solo, a catch ends the match at once** (Rogue victory: every loyal Observer is jailed), so check it last, or with two players, where the other can attempt a rescue | | |

## B. Places: are the floors memorable?

For each floor you reach, answer the following without opening the map. Mark the
arrival with F8 so we can line up your answers with the composition that was there.

| Floor | Arrival: where am I? (name or describe what you'd call it) | Exits seen before committing, and how they differ | Could you find your way back by landmarks? (Y / partly / N) |
|---|---|---|---|
| 1 Backrooms | | | |
| 2 Library | | | |
| 3 Lumen | | | |
| 4 Zen | | | |
| 5 Monument interiors | | | |
| 6 Monument terraces | | | |
| 7 Reactor | | | |
| 8 Sky | | | |

Specific questions from known gaps:

- **Terraces:** does the court feel open to the sky, or covered by the slab above?
- **Reactor:** is there anything to recognise apart from wall panels?
- **Sky:** do the sheltered portico and the open centre read as one place?
- **Rewrites:** when the Architect rebuilt a gallery or court you had seen, did you
  notice? Could you still find your way afterwards?
- **Exits:** did you ever choose an exit *because* of its exposure, distance, power
  or rescue access, or was every choice arbitrary?

## C. Pacing: where does the time go?

The target is a 20–30 minute successful match for players who know their roles. Note
the wall-clock time at each of these:

| Event | Time |
|---|---|
| Match start | |
| Each new floor (1→8) | |
| Each catch, each rescue | |
| Match end, and the outcome | |

Each Ascent match also writes a `pacing-seed<N>-tick<T>.json` into the marker folder
when it ends, whether or not you pressed F8. It holds minutes per floor, moving versus
standing still, time in prison, catches, and how long your Architect sat ready. The
times above are still worth writing down: the file counts simulated time, not why you
spent it. Then note roughly how long you spent on each of these, and where (use F8):

- waiting with nothing to do
- lost, or walking somewhere you'd already been
- waiting for power, recharge or a tool
- as Architect: holding a hand that couldn't help where the hunt was

## D. Frame feel

- Press F8 on any hitch you feel, as soon as you feel it. The record keeps the last
  300 frame times, so a hitch is measured even if you are a second late.
- Note whether hitches line up with Architect rewrites, floor arrivals or the prison.

## E. Two players (if a friend joins)

Host and join over LAN ([LAN integration](../lan_integration.md)):

```bash
cargo run -p observed_server -- --bind 0.0.0.0:47624 --name "Workshop"
```

Each player then runs `cargo dev-run -p observed_game` and joins the "Workshop" host.
Markers are saved on each player's own machine.

- Play one match with one of you as Observer and the other as Architect, then swap if
  there is time.
- **Architect:** were there turns where no card in your hand could act where the
  Observer was? (Backlog [#48](../bug_backlog.md).) Did you understand what each card
  would build before you played it?
- **Observer:** could you tell the facility had changed, and where?
- **Rescue:** if either of you is caught, try a rescue. Was it clear what to do?
- Leave, rematch and relaunch afterwards: anything stuck or stale?

## Afterwards

- Copy the marker session folder (its path is shown in the F8 notice) into
  `docs/evidence/playtest_<date>/`, or just say where it is.
- Free notes, in any order, with marker numbers where you have them.
