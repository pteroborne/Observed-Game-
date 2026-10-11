# Solo playtest — 2026-10-10

Will's second solo session on `main` after the 2026-10-09 fixes, one Observer match and
one Architect match.

## Observer: accepted

"Observer mode is looking good, and I think is in a good place right now! I didn't
have any issues with it, thought it all looked, sounded, felt great." The Observer match
reached floor 5 in 5.4 minutes before its one catch decided it (pacing report, seed
`1791613829828615629`). The 2026-10-09 fixes to the ceiling, distant flicker, minor
Guardian, anchor and kinetic tool met no complaint.

## Architect: runs, but "I didn't feel like I could do anything useful"

The desk now appears (the 2026-10-09 fix). The match left no pacing report: the report
was written only on leaving the match, and closing the window skips that. Findings:

1. **Most cards could not be played, or it was unclear how.** A tile card's target must
   be known to the team, not currently watched, in the card's district, and attached to
   built space. Known-but-unwatched cells are a thin band behind the Observers, and a
   random district on each card leaves most of a hand without a legal target.
2. **The board shows only what the Observers have discovered.** Will had imagined the
   whole board, so the Architect could build ahead of the team.
3. **No visible way to change floors.** The "< FLOOR" / "FLOOR >" buttons and the
   clickable "THE CLIMB" stack exist, so this is a discoverability failure.
4. **District-specific draws** would matter less if cards were easier to play or to
   get rid of.

## Decisions

Chosen with Will:

- **Blueprints, not cameras.** The Architect sees the whole building's structure on
  every floor and may build anywhere unwatched. Guardians, sensors and rivals stay
  visible only where the team sees them. This amends section 2 of
  [the design](../architect_ascent_design.md), "Team knowledge".
- **District-free tiles and a cheap discard.** Ordinary tile cards take the district of
  the floor they are played on. Wonders and special rooms stay district cards. One card
  may be discarded and replaced at the cost of the ordinary placement cooldown. The
  requisition remains the emergency whole-hand redraw.
- **Order:** placement clarity and floor controls first (presentation only), then the
  card rules, then blueprint visibility.

## Implementation

Recorded below as each step lands.

### 1. Placement clarity and floor controls

- **Where each card fits.** Every card in hand is checked against the team's known
  cells, on every floor and at every rotation, one card and one floor a frame
  (`architect::fit`). Its badge reads "FITS ON THIS FLOOR", "FITS ON FLOORS 2, 5" or
  "NO FIT YET ANYWHERE". A rescan keeps the settled answer standing, so badges do not
  flicker. The card panel repeats the line, and **GO TO A FLOOR IT FITS [G]** takes
  the board to the nearest one.
- **Rings for every rotation.** Bright rings mark where the card fits as turned, dim
  rings where it fits only turned. Aiming at a dim one turns the card to the nearest
  rotation that fits.
- **Through the recharge.** Rings and badges ask the rules as if the seat were ready
  (`AscentSession::architect_refusal_when_ready`), so they no longer vanish for five
  seconds after every play. The PLAY verdict still says when the seat is recharging.
- **Floors.** The switcher's buttons are larger and say **FLOOR DOWN** / **FLOOR UP**.
  **GO TO YOUR OBSERVERS' FLOOR [O]** joins the side panel.
- **Pacing on close.** Closing the window mid-match now writes the match's pacing report,
  once. Tests no longer write pacing reports into the player's own config folder.

A legality check costs about 40 ns on the fast path (measured: a production facility's
opening hand, 12,240 checks on floor 1 in 0.5 ms). At match start the team knows so
little that none of those 12,240 is legal, which is the playtest's experience in
numbers.

### 2. District-free tiles and the discard

- **Tiles and stairs fit any floor.** The rules no longer refuse an ordinary tile or a
  stair for its district; the built room takes the floor's own architecture, as it
  always did. Wonders keep their districts. The desk labels tile and stair cards
  "ANY FLOOR". `ordinary_tiles_and_stairs_go_on_floors_of_any_district` would fail under
  the old rule: no card was legal off its dealt district.
- **Discard.** `ArchitectCommand::Discard { card }` puts one card on the pile and draws
  its replacement. It is refused during the cooldown and starts the ordinary cooldown.
  The desk offers **DISCARD AND DRAW [X]** on the card panel and in the controls strip.
  It travels on the LAN as seat-command tag 5.
- **Compatibility.** Ascent input version **3**, LAN protocol **18**. The peer-determinism
  test's seed moved from 15 to 28: under the new rules 15's match no longer reaches the
  catch the test exists to cover, while 28's catches by tick 1,190.
- Amended in section 2 of [the design](../architect_ascent_design.md).

### 3. Blueprint visibility

- **Rules.** A loyal Architect's play is judged against every placed cell
  (`refusal_in_context` takes `None` for the whole building), in the preview and in
  the submission alike. On a production facility's opening, 9,122 of the hand's 12,240
  floor-1 checks are legal, where before none were.
  `an_architect_builds_where_the_team_has_not_been` plays on an undiscovered cell at the
  match's start.
- **Desk.** The board, the climb stack, the fit scan and the rings draw from blueprints:
  the team's knowledge with every placed cell as structure, refreshed every six ticks
  and at once on a rewrite, while known Observers, visible Guardians and visible cells
  stay the team's own ([the desk](../evidence/architect_2026_10_10/desk-blueprints.png),
  [before blueprints](../evidence/architect_2026_10_10/desk-guidance-before-blueprints.png)).
- **Cost.** A legality check now runs deeper, about 1 µs. The fit scan works within
  1 ms a frame and keeps its place. Rings are asked for once per card, turn, floor,
  building and beat, not on every cell the cursor crosses. A stair's dim rings cover its
  six headings at the shape in hand, and aiming still turns it to any shape that fits.
- **Bots.** Searching the whole building cost each bot Architect decision 9-15 ms, a
  spike twice a second. Bots still search the team's discovered cells (`Scope`), and
  the production tick probe's worst tick is back to 4.3 ms (p95 0.43 ms). In the bot
  pacing instrument, seed 1 now loses at 1.4 minutes where it won at 4.5, a balance
  effect to watch in human play rather than a measurement of it.
- **Compatibility.** Ascent input version **4**.
- **Two tests named the old rule.** `no_card_rewrites_a_generator` had passed for the
  Door card only because nothing was discovered at tick 0. A door could be hung on a
  discovered generator's doorway before too, and it adds a threshold rather than
  rewriting the room, so the test now covers building cards. Whether a door belongs
  there is a design question left open. A session test that used an unknown cell to
  force a refusal now uses a cell outside the building.
- Amended in section 2 of [the design](../architect_ascent_design.md).

### 4. A board, not a sea of tiles

Will, after step 3: the board "looks like an overwhelming sea of dull tiles"; take
inspiration from board games. Every cell was the same beige and, with the blueprints, a
legal ring stood on nearly every one. Board games give the eye a hierarchy, so the desk
borrows four of their habits ([before](../evidence/architect_2026_10_10/desk-blueprints.png),
[after](../evidence/architect_2026_10_10/desk-board-game.png),
[aiming](../evidence/architect_2026_10_10/desk-board-game-play.png)):

- **Revealed and unrevealed, like a dungeon crawler's tiles.** What the team has walked
  is painted in the district's concrete. The rest of the building is drawn as its plan:
  drafting-paper blue, walls cut down to linework (`Tone::Plan`,
  `observed_style::architect::plan`). Room floors are lifted and warmed out of the halls
  that join them, in the plan as in the territory (`room_floor`).
- **Pieces and tokens.** Observers and visible Guardians stand on bases in their colours.
  A floor's generator is a stacked gold token, with a bolt while the floor has power.
  A station is a cyan plinth, grey while its floor is dark. The summit flies a green flag
  (`architect::tokens`). The key says so.
- **Light the spaces near the piece in hand.** A card that fits at most 24 cells has
  every one ringed. One that fits most of a floor rings only those within three cells of
  the cursor.
- **The action at the centre of the table.** The board frames the team's ground (walked
  cells, Observers and this Architect's builds) with four cells about it to build into.
  **Z**, or the mouse wheel, frames the whole floor and back. A floor with no team
  ground is framed whole.

Guardian pieces now move with their Guardians. The marks were redrawn only when the set
of visible Guardians or the Observers' cells changed, so one that walked on while still
in sight of Observers standing still left its pyramid behind.

## Pacing: "there wasn't enough time to place a meaningful tile"

Will's third session, after step 4: the board was "much easier to read and navigate", and
"it is definitely clear when placements can and can't happen". The problem left is
pacing: Observers clear a floor faster than an Architect can make a meaningful decision.

The match's pacing report agrees, and says why. The bot Observers climbed six floors in
3.8 minutes (one in 26 seconds) while the Architect made two plays and sat ready for 4.2
of 4.3 minutes. Will's human Observer match on 2026-10-09 took about 65 seconds a floor,
so humans are slower but not enough. The generated building already has its way up:
**the Architect is never on the team's critical path.** Turns would give more time to a
decision that still does not matter, so they were set aside.

Chosen with Will: test **Experiment A** before rebuilding floor generation. The stair is
there from the start, so the Architects have something to build toward. It stands near
the centre of the Backrooms, with each team starting in a corner. Higher floors may later
take random stair locations (Experiment B). Also decided: a door may not be hung on a
generator room's doorway, from inside or outside (`CommandRefusal::GeneratorDoorway`).
Sabotage by the other team is a later idea.

### 5. Experiment A: the opening

- **Floor one, laid out** (`observed_match::ascent::plan`). The facility generates as
  ever. Then floor one keeps one stair up, its rooms (the generator's among them) as
  islands, and a pocket at each team's corner, opposite corners first. Everything else
  is cleared to open ground, and the other stairs up go with their landings. The stair
  kept is the fairest one (the furthest team is nearest it, then the most central) that
  still leads to the summit once floor one is cleared. Floor one can be the hub joining
  floor two's regions, so a central stair can land in a region with no way on. On seed 3
  that rules out every central stair.
- **Ninety seconds** (`OPENING_TICKS`). The bodies stand, looking about but nothing more.
  Nobody's sight wards a cell, so the Architect can build up to the team's feet.
  Building raises no floor pressure. Cooldowns run as ever. Each team's first hand is
  all tiles.
- **Bots lay the route** (`ascent::sim::opening`). A bot Architect finds how many tiles
  each patch of open ground is from joining the stair's network (a rival's finished
  route counts). It grows its team's walkable ground along that, and discards when
  nothing in hand helps. Straight-line distance dead-ended at rooms and at its own dead
  ends.
- **What the players see** ([the desk](../evidence/architect_2026_10_10/opening-board.png)).
  The desk's status reads `PLANNING 1:10 / READY`, and the side panel
  `ROUTE: 20 TILES TO THE STAIR`. A green flag stands on the stair, and the
  board frames the team's corner with the stair. A body sees a banner with the clock and
  its route's progress. The banner stays while the route is still short after the
  opening (`hex_wfc::opening`).
- **Compatibility.** Ascent input version **5**, LAN protocol **19**. Local matches,
  LAN clients and the dedicated server all open this way. Tests and fixtures build
  without an opening, as do evidence captures other than the Architect's
  (`opening::WithoutOpening`), so what they stage still happens from the first tick.

Measured on four production seeds with two teams of two bots: at the opening's end the
routes are 2 to 17 tiles short, and they open 1.7 to 4.6 minutes in. A route of 15 to 20
tiles needs 75 to 100 seconds of plays at the five-second cooldown, so ninety seconds
cannot finish one. Observers walk the start of a route while their Architect finishes
it. Whether that wait feels like tension or like waiting is the playtest's question.

The bot Architect's decision costs 10 to 16 ms on a two-team production match whenever
it holds a stair card, with or without an opening: hundreds of legal stair placements to
judge. Three cuts that change no choice took the worst from 30 ms: a stair's turns are
skipped where nothing could enter its foot, ground no doorway opens onto is skipped
before trying any card, and identical builds are judged once. It is still above the
single-team 4.3 ms, and a separate problem.

### 6. Experiment A, second session: dead cards, and a prototype

Will: "better, but still too difficult". A stair in hand was unplayable, and so was the
Cistern. Both are refused on open air, and every unbuilt cell of floor one is open air:
the solver treats the bottom floor as an edge of the building. Only the opening's first
hand was dealt as tiles; the cards drawn after each play came from the ordinary deck.
Now, while a team's route is unfinished, every card it draws is a tile
(`AscentSession::keep_opening_hands_tiled`). Ascent input version **6**, LAN protocol
**20**.

"I definitely see solid gameplay emerging, but there isn't a clear solution yet." The
tuning (hand, cooldown, opening length, route length, floor size, detours) and the
candidate rules (turns, a draft, a rival) move to a playable web prototype of the
Architect's floor, where each variant costs a slider rather than a build. Whatever works
there comes back into the rules.

The prototype is `tools/opening_lab/index.html`, published as
[Architect Opening Lab](https://claude.ai/artifact/LYoodeznNcB2CdnDUEcNb4). Bot against bot
on its default floor (16 by 11, four rooms), routes open 65 to 142 seconds in. Building it
turned up three things the real floor shares:

- **Observers waiting at the end of a route freeze the cells it needs next.** Bots that
  stood at the route's end stalled it for good; standing a cell back fixes it.
- **A corner pocket with two doorways can trap the first tile.** A bend between them
  leaves a cell only a loop fits. Pockets now open by one doorway.
- **Strict doorways near a shared stair can deadlock.** When both teams build around the
  stair, the cell in front of its doorway can need a shape that does not exist. The real
  game allows the mismatch as a contradiction that later retracts.
