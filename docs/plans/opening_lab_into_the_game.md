# From the Opening Lab to the game

**Status:** plan, 2026-10-12. Source of the rules:
[Architect Opening Lab](https://claude.ai/artifact/LYoodeznNcB2CdnDUEcNb4)
(`tools/opening_lab/index.html`), tuned with Will across three sessions. Background:
[the 2026-10-10 playtest](../playtests/2026-10-10-solo-playtest.md), "Pacing" and
"Experiment A".

Will, after the lab: "lots of opportunities for strategic play, and a lot of good
understandable knobs". The lab plays one floor as a board. This plan carries its rules
into the game: floor one first, without touching the solver, then every floor.

## What the lab established

Each rule, its lab default, and where the game stands today.

| Rule | Lab default | The game today |
|---|---|---|
| Hexagon floor: equal corners, 2 or 3 teams in opposite or alternate corners | radius 7 | parallelogram lattice; the opening keeps one corner per team |
| Stair at the centre, a doorway turned toward each team | on | the fairest generated stair that still reaches the summit |
| Everything mirrored round the board, so each team faces the same floor | on | generated rooms, unmirrored |
| Wonders: three-cell reward rooms, a doorway out of each cell | 3 per team | the Cistern and other wonders exist as cards only |
| A team's Observers reaching a room empower its Architect: generator cuts the cooldown 40 %, station adds a card to the hand, archive makes discards free; the first team there claims it | on | no rewards; one contested generator per floor powers it |
| Lairs: sealed rooms that release a Guardian when a tile joins their doorway | 1 per team | Guardians come from the Tumbler, waves and directives |
| Nobody walks through a Guardian; Observers freeze one on their cell or the cell they face | on | freeze by sight exists |
| The Rogue is owed a tile for each doorway a loyal play leaves open, and builds them when that team's cooldown ends | 1 per doorway | the Rogue has its own hand and cooldown |
| The Rogue builds only beside loyal tiles at least 2 cooldowns old: lair corridors first, wrong turns second | 2 cooldowns | no freshness |
| Loyal Architects may rebuild Rogue tiles | on | any unwatched tile is already mutable |
| Nobody walls off a doorway of the stair | on | no such rule |
| Doorway mismatches allowed | on | contradictions are play |
| Opening hand and draws are tiles while the route is unfinished | on | done (2026-10-10) |
| Ring road round the edge | off (preset) | none |

What the lab found along the way, so the game does not rediscover it:

- A corner pocket with two doorways can trap the first tile; one doorway, toward the centre.
- Observers waiting at the end of a route freeze the cells it needs next; they stand back.
- Strict doorway matching deadlocks the cells in front of a shared stair.
- A Rogue that may cap doorways, or wall off the stair, ends the game for everyone.
- A Rogue that builds on fresh tiles snowballs: rebuilding its tiles opens doorways, which
  owe it more. The stale rule fixed this at the full rate.
- Route distance must pass through anything built and linked (a rival's corridor, the
  Rogue's, a room), or a ring of tiles reads as a wall.
- The ring road joins every corner, so the first route to the stair is everyone's.

## Phase 1: floor one, as the lab plays it

No solver rewrite. Floor one is already cleared and rebuilt by the opening
(`observed_match::ascent::plan`); it gains the lab's layout and rules.

1. **A floor recipe.** `FloorRecipe { radius, teams, wonders, lairs, plain rooms, ring }`,
   seeded, with the lab's mirrored layout computed in axial coordinates around the
   hexagon's centre. A port of the lab's `newRun`, with its tests: every team's start the
   same distance from the stair, every room mirrored.
2. **A hexagon inside today's lattice.** A radius-8 hexagon (217 cells) fits in the 24 by
   17 lattice. Cells outside it are rock on floor one, and a new refusal keeps them that
   way.
3. **The centre stair, pinned.** Pin a climb composition at the hexagon's centre at solve
   time (`PinIntent::Archetype` on its foot, flight and landing), so the solver builds floor
   two to meet it. This replaces the fairest-stair search, which exists because a stair
   chosen after the solve can land in a region of floor two with no way on. One
   pin may not satisfy every seed: `diagnose_pins` says when, and the search stays as the
   fallback.
4. **Stamp the rooms.** Wonders from the authored three-hex compositions (the Cistern's
   triad is the lab's wonder), lairs and plain rooms as small sealed blueprints, corners as
   one-doorway pockets, the optional ring road from authored halls. All by directed
   placement at the opening, the way the clearing works today.
5. **Rewards.** Rules state for claimed rooms; an Observer entering a wonder claims it for
   its team. Team modifiers on the loyal hand: a cooldown multiplier, a hand size, a free
   discard. The deck's refill takes the hand size from the team.
6. **Lairs.** A lair's doorway joined by any tile releases its Guardian into the facility
   (`release_guardian`). Bodies may not pass a Guardian (the physical match decides how:
   collision, or the route planner refusing its cell).
7. **The Rogue's debt.** A built tick for every cell the rules rewrite; the debt counted per
   loyal play; the bot Rogue's lab heuristics (lair corridor, then wrong turn, only beside
   stale tiles). Rebuilding Rogue tiles needs nothing new.
8. **Two rules for everyone.** No tile walls off a doorway of the stair; mismatches stay
   allowed.
9. **Bots.** Port the lab's bot: distance through anything built and linked, rebuilding
   Rogue tiles in its way, a detour budget for wonders, staying out of lairs, fewer open
   doorways when there is a Rogue.
10. **Presentation.** On the desk: wonder and lair tokens, claimed rewards by team colour,
    the fresh-tile rim, the Rogue's debt, the team's rewards in the side panel. For a body:
    rewards claimed, and a warning when a lair opens.
11. **Acceptance.** The lab's bot-against-bot numbers are the bar: on production seeds,
    routes open between about 40 and 100 seconds, every seed finishes at the full Rogue
    rate, and mirrored teams finish within seconds of each other. Then a solo playtest,
    and a LAN one if a friend is free. Ascent input and LAN protocol versions move.

Order: 1-4 (the floor), 8, 9 (bots on the new floor), 5, 6, 7 (the rules that make route
choice matter), 10, 11. Each step lands with its tests and the full gate.

## Phase 2: every floor

- **Floor recipes per floor.** The lab's presets as floor identities: inner rings, a ring
  road, wonder counts, lair counts, varied by height.
- **Fairness above floor one.** Teams arrive by the stair, not from corners, and at
  different times. That needs its own model (an arrival plaza, stairs offset by team, or
  every team building toward its own stair), prototyped in the lab first as an "upper
  floor" mode.
- **Build one floor ahead** (Experiment B of the pacing work): the Architects lay floor
  N+1 while their Observers play floor N.
- **A hexagon lattice in the solver.** Done 2026-10-15, at radius 8: see "Every floor a
  hexagon" below. The fear that a floor under about 400 cells stops solving did not hold
  with the opening's pins: radius 8 (217 cells) solves every seed measured.

## Decisions (Will, 2026-10-12)

1. **Generators:** one per team's sector, as in the lab. Each is a wonder whose claim cuts
   that team's cooldown. Floor power works as today, lit by any of them.
2. **The Rogue's economy:** the debt replaces the bot Rogue's tile plays. It keeps its own
   clock for directives and sensors; corrupted players keep their own hand.
3. **Lair Guardians:** minor, so the kinetic tool answers a released lair.
4. **Teams:** built for two first, opposite corners; the recipe still supports three.
5. **The ring road:** off on floor one; a variant for later floors (Phase 2).

## Progress

### Steps 1 to 4: the floor (2026-10-12)

Floor one now opens as the lab's hexagon (`observed_match::ascent::plan::hexagon`).

- **The pinned stair holds.** On eight production seeds every solve with the opening's
  pins succeeded, and every stair still reached the summit with floor one cleared (57 to
  92 cells). Pinned solves take 1.2 to 2.5 seconds against about 0.25 to 1.7 before.
  Clients solve on a worker; the dedicated server solves on its own thread, but it reads
  the network before it checks for silent clients, so a long solve drops nobody.
- **A hub instead of a two-doorway stair.** A real stair's foot has one entrance, so it
  cannot face two teams as the lab's stair did. The pinned hub hall at the centre has a
  doorway toward each team's corner and the stair's foot behind it, and is symmetric under
  a half turn. Both teams race to the hub, then share the step into the stair.
- **The floor's power generator stands at the hub**, the one cell both teams are equally
  far from. The siting had put it in one team's corner. The three wonders a team owns
  (generator, station, archive) are rooms whose rewards come in step 5.
- **A lobby per team, at its corner** (`HexPrison::team_lobbies`). The shared lobby fell
  back to the lattice's corner, now rock outside the hexagon, and a lobby at the hub would
  have made getting caught a shortcut to the stair.
- **Rooms keep clear** of the corners (4 cells) and the hub (3), and each team keeps a way
  to the hub across open ground at most 3 cells longer than the straight line. A wonder
  beside a corner boxed its team in against the hexagon's edge.
- **Nothing is built outside the hexagon** (`CommandRefusal::OutsideFloor`), and the desk
  draws no ground there.
- **The bot learned two of the lab's lessons.** It never plays a tile that leaves an empty
  cell beside it that no tile could fill: three of its own doorways facing one cell from
  three sides in a row stalled a team for good. And it builds sideways, or a step away,
  when nothing nearer fits: a wonder beside the hub left only sideways ways in.
- **Measured** on six production seeds, two bot teams of two: both teams climb on four,
  at 128 to 134 seconds; on one the second team takes 191 seconds. On the sixth both
  routes open, then floor one's disturbance waves jail every Observer and the Rogue wins.
  Floor one is now built over far more than before, so its waves come sooner. The Rogue's
  debt and the lairs (steps 6 and 7) are the pressure meant to replace part of them.

- **One team plays it too.** A solo playtest's match is one team: it starts in the east
  corner, and the west half is the same floor turned, its rooms the team's own
  ([the desk](../evidence/opening_2026_10_12/hexagon-desk.png)).

Ascent input version 7, LAN protocol 21.

### Steps 5, 6 and 8: rewards, lairs, the stair (2026-10-13)

- **Rewards** (`ascent::sim::wonders`). An Active Observer standing in a wonder claims it
  for its team; the first team in is the only one rewarded, and a team claims each kind
  once. A generator cuts the cooldown its team's commands start to three fifths (180
  ticks), a station deals the team's hand a sixth card at once and on every refill, an
  archive makes its discards free. Applied where every loyal command is submitted, human
  and bot alike (`ArchitectLab::submit_loyal`).
- **Lairs.** A lair is sealed until an open doorway of a built cell meets one of its
  doorways; then a minor Guardian is released into the facility at the lair.
- **Nobody walls off the stair.** A tile with its back to an open doorway of a stair's
  foot, or of an opening's hub, is refused (`CommandRefusal::WallsOffStair`).

### Step 7: the Rogue's debt (2026-10-13)

- **The debt** (`ascent::sim::rogue_debt`). On an opening's floor every loyal tile owes the
  Rogue a tile for each doorway it leaves open onto open ground, and the Rogue lays what a
  team owes when that team's cooldown ends: first a corridor from a sealed lair toward the
  team's route, opened into it; then a wrong turn, joined to the route and leading away.
  Never beside a loyal tile younger than two cooldowns, never walling off the stair. The
  bot Rogue's own tile plays ("close the hunt", "undermine") are off on that floor; its
  directives, sensors and surges are not.
- **The opening owes nothing.** First built, it let the Rogue start with 20 to 40 tiles
  owed from both teams' planning, open both lairs as the Observers were released, and jail
  every one: the Rogue won four of six production seeds, the earliest at 93 seconds, and on
  the other two no route ever finished. In the lab a Guardian rarely caught anyone; in the
  game a minor's catch jails. Planning plays now owe nothing, as they raise no pressure.
- **The bot builds over Rogue tiles.** Its route distance and frontier count a Rogue tile as
  ground (the lab: a bot that cannot reads the Rogue's corridors as walls).
- **Fixed on the way:** the bot's fillability look-ahead counted the rock outside the
  hexagon as cells to fill, so it refused every play beside the hexagon's edge.
- **Measured** (`opening_balance_on_production_seeds`): with the opening owing nothing,
  both teams climb on five of six seeds at 129 to 139 seconds, and on the sixth one team
  wins the match. The bots finish their routes within about forty seconds of the opening's
  end, before much is owed and while their tiles are fresh, so the Rogue lays nothing on
  floor one against them. A slower, more open route (a human's) owes more and stays stale
  longer: that is the playtest's question.

Ascent input version 8, LAN protocol 22.

### Step 9: the bots on the opening's floor (2026-10-13)

- **Wonders.** During the opening the bot Architect builds to a wonder its team can still
  claim when the route through it costs at most three tiles more than the route straight
  on. It finishes the route before any detour, however near. A bot body walks up to ten
  cells to claim a wonder for its team.
- **Lairs.** The bot opens a sealed lair only when no other play will do.
- **The last tile.** When one tile would finish the route and none in hand does, the bot
  discards to dig for it, instead of spending the card elsewhere and owing the Rogue for
  that card's doorways.
- **Doorsteps a tile can finish.** The corpus has no wide turn. So a doorstep of the hub
  beside the stair's foot, reached from the wrong side, can be a cell no tile will ever
  fill: its one shape opens onto a cell boxed in by the stair. A doorstep now counts as
  the way in only while some tile could finish through it, two steps deep. The bot will
  not make one unfinishable, and `opening_gap` stops counting it.
- **The Rogue fits its tiles.** A debt tile must meet every built neighbour doorway for
  doorway. Before this, one mismatch was a contradiction that retracted the loyal route
  beside it a tile every three seconds (seed 1).
- **Detours only during the opening.** Once the bodies walk, a detour is tiles the
  Rogue is owed for while the bodies wait at an unfinished route. Seed 5's east team
  chained a dozen tiles of detours after the opening, its route four short.
- **Measured** (`opening_balance_on_production_seeds`). Before these fixes, seed 6's east
  team sat one tile short behind that doorstep for 33 seconds and the Rogue won. After
  them, both teams climb on five of six seeds, at 131 to 164 seconds, each claiming one
  or two rewards. No seed is a Rogue victory. On seed 6 the east team finishes
  its route at 125 seconds, claiming nothing, and a minor from the lair beside it catches
  its bodies again and again; the west team climbs at 145 seconds and wins.
- **For the playtest.** Where a route is still unfinished as the opening ends (seeds 5
  and 6), the Rogue's first debt opens both lairs at once: tiles laid in planning are
  already stale, so its lair corridors meet the routes immediately. On the four seeds
  whose routes finish in planning, nothing is owed and no lair opens. Bodies also take about twenty seconds to cross the four-cell
  stair (seen on every seed and not yet traced).

### Step 10: the desk and the HUD (2026-10-13)

- **Tokens** (`architect::tokens`). A wonder stands on a wide base across its three
  cells: gold while it is unclaimed, green once the desk's team has claimed it, grey once
  a rival has. On the base, a generator is a bolt, a station a cyan plinth, and an archive
  a stack of pale leaves. A sealed lair is a red disc barred across, grey once its
  Guardian is out. Every tile the Rogue laid by debt carries a small red diamond.
- **Side panel.** A gold rewards line names what the team's claims give it, and how many
  tiles it owes the Rogue. At the Rogue board, a line shows what each team owes it.
- **HUD.** A body hears when a wonder is claimed: what it gives its own Architect, or that
  the rival took one. It is warned when a lair on its floor lets its Guardian out.
- **The key** names the new pieces: gold base for a wonder, red bar for a sealed lair,
  red diamond for a Rogue tile ([the desk](../evidence/opening_2026_10_13/wonders-desk.png),
  twenty seconds into the opening).
- The fresh-tile rim is left for the playtest to ask for. The diamonds already show
  where the Rogue builds.
- **Fixed on the way:** the desk capture showed a contradiction ring beside a wonder from
  the first tick. The opening cleared the floor-two landing above every floor-one climb
  it cut, but not above one it built a room or corner over: seed 1 stamped an archive
  under a landing whose ramp then opened down onto its sealed ceiling. Those landings are
  cleared now (`the_opening_floor_starts_without_a_contradiction`).

Ascent input version 9, LAN protocol 24.

## After the 2026-10-13 playtest

Will's notes, after playing Phase 1:

1. The board is too washed out to tell what a tile is: it needs texture or an overlay.
2. Floor one needs the lab's ring road.
3. Tiles kept going back to the void after he placed them, and nothing said why.
4. With the ring there is no need for a setup phase: the Observers run the ring while
   the Architects build.

Decisions (Will, 2026-10-13):

- **Mismatches:** a team's tile that would leave a mismatched doorway is refused. Only
  the Rogue starts a collapse.
- **The ring:** author a T junction (two doorways opposite and one to the side) so that
  every ring cell opens inward, as in the lab, and deal it as a card.

Order: the collapse (3), the T junction, the ring in place of the opening (2, 4), then
the board (1).

### The collapse (2026-10-13)

What happened: a doorway that meets a wall, or a hole, is a contradiction, and every
three seconds the contradiction nearest where it started retracts. The hole it leaves
makes every tile with a doorway onto it a contradiction too, so a collapse runs along a
route until each open doorway is closed. The desk marked every legal cell green,
mismatched plays included, and during the opening the route line hid the collapse clock.

- **Refused** (`CommandRefusal::Mismatched`): a team's tile whose doorways would not meet
  a built neighbour's, or would open onto a retracted hole. A repair that leaves fewer
  mismatches than the cell has now is still allowed, so a collapse the Rogue starts can
  be closed a doorway at a time. Green on the desk now means safe.
- **Shown:** while a tile on the desk's floor is due to retract, the side panel leads with
  the clock (`COLLAPSE IN 2.4 S: BEACON TILE GOES`), ahead of the route, and a red beacon
  breathes over the tile that goes next.

Ascent input version 10, LAN protocol 25.

### The T junction (2026-10-13)

No authoring was needed. Every pattern of two to four doorways already has geometry in
every district: the solver can demand any of them, and the coverage gate
(`every_district_covers_every_wfc_geometry_demand_with_its_own_geometry`) holds each
district to it. The base `hall_junction_3way` module is itself a T. Only the cards were
narrower: corridor, 60-degree bend, Y junction, X hall.

- **The card:** `TileShape::Tee`, "T JUNCTION / 3 ways, a T", two to a district in every
  deck, the Rogue's included. The Y junction's line now reads "3 ways, a Y". The card's
  picture is the district's own T, drawn like every other tile card.
- **Still no wide-turn card.** The corpus renders the 120-degree turn as well. It would
  remove the last doorstep trap (`a_doorstep_no_tile_can_finish_is_not_the_way_in` now
  walls off the cell where a T would have reached), but it was not asked for.
- **A test made deterministic:** `darkness_ends_a_match_only_when_it_is_the_objective`
  relied on the bots' play happening to darken the floors before the Rogue purged. With
  the new deck it purged first, and the test went vacuous. It now starts dark, with no
  Guardians.

Ascent input version 11, LAN protocol 26.

### The ring road, in place of the planning phase (2026-10-13)

- **The ring** (`plan::hexagon::ring_road`). The 48 cells of the hexagon's edge are built
  at launch. Each side cell is a T: open to the two cells beside it on the edge, and
  inward by the face beside the one it leads on by, going round one way, the same on
  every side, so the half turn that makes the floor fair keeps it. Each of the six corners
  is open both ways round and straight in. Both teams start on it, east and west, and
  their corner is still where a caught body comes back.
- **No planning phase on the hexagon.** `OpeningFloor::planning` is 0 there, so nobody
  stands and nothing is unwarded: the Observers run the ring while their Architect
  builds inward from it. A body without an open route sees `RUN THE RING`, and its route's
  length. A floor without a hexagon (`fairest`) keeps the ninety seconds.
- **The Rogue's grace** (`ROGUE_GRACE_TICKS`, a minute). Owed from the first play, the
  Rogue opened both lairs onto the ring within twenty seconds, minors loose where the
  bodies were running before any route existed; on seed 3 it laid 32 tiles and one team
  never climbed.
- **The bots.** Every team's ground is now the whole ring, so between plays as good the
  bot Architect takes the one nearest its own bodies; without that, both teams would build
  out from the same doorway. Wonder detours, kept to the planning phase last round, run
  whenever the floor has none.
- **Measured** (`opening_balance_on_production_seeds`): both teams climb on all six seeds,
  the first at 66 to 80 seconds and the second at 92 to 152, each claiming one to three
  rewards (on seed 2 the west team claims none). The bots finish inside the Rogue's grace
  minute, so it is owed nothing and no lair opens. A human's slower, more open route will
  owe it: the playtest's question. Mirrored teams finish up to 72 seconds apart (seed 1);
  the lab's bar was within seconds.

### The board (2026-10-13)

- **Roads** (`architect::paths`). Every hall on the floor in view carries a flat ribbon
  from its centre out through each open doorway, the shape its card shows, and a dark
  edge, so tiles read as pieces laid side by side and a route reads as a road. Coloured by
  who laid it: the desk's team cyan, a rival amber, the Rogue red, the building's own (the
  ring, the hub) light grey. The key says so in one line. ([the desk with the ring](../evidence/opening_2026_10_13/ring-roads-desk.png),
  twenty seconds in.)

Ascent input version 12, LAN protocol 27.

## The cards and the tiles they build (2026-10-14)

Will: "a lot of tiles which are open on multiple sides don't quite line up with the card
that plays them", and "another AAA art pass on the cards themselves and the animations
used when selecting and playing them".

### The tiles

Measured, the tiles were wrong, not the cards. In every district above floor one, each
60-degree turn, 120-degree turn and T junction built on the forge's hall shell stood a
doorway's width open in the wall opposite each doorway it declared, so a turn was a
cross on the board and on foot ([before and
after](../evidence/cards_2026_10_14/turn-60-before-after.png)). The shell cut each solid
sector by the whole line of a doorway's channel; it now cuts only the sectors on the
doorway's side. Twelve sources leaked and fourteen regenerate. A gate test,
`every_playable_tile_looks_like_its_card`, casts rays through every shipped playable
module's faces and fails where its open faces and its doorways differ
(docs/tile_authoring.md, gotcha 8).

### The cards

- **A board-game card** (`architect::hand`, `architect::desk`): framed in the light of
  the card's district, so a mixed hand sorts itself by eye; a keycap for its number; the
  tile in an inset window; where it fits as a badge, green on this floor.
- **The road glyph** beside the number: the tile's shape as the board's roads draw it,
  projected at the board's pitch so it matches the tile beside it, turned with the card
  ([the glyph and the tile](../evidence/cards_2026_10_14/card-glyph-and-tile.png)).
- **A held hand**: the cards overlap, tilted a little and set lower toward the ends.
  Pointed at, a card straightens and rises; picked up, it rises over the fan, grows, and
  its frame breathes amber ([fanned](../evidence/cards_2026_10_14/hand-fanned.png),
  [picked up](../evidence/cards_2026_10_14/hand-picked-up.png)).
- **Motion**: a card dealt rises into place from below with a small overshoot, a whole
  hand one after another; the card that replaces one played or discarded does the same.
  A turn spins the tile in hand into its new orientation about its own centre
  (`architect::card_spin`). A play the rules refuse shakes the card picked up.
- **A sixth card.** A claimed station deals a sixth card, and the desk had five slots
  and keys 1 to 5: the station's reward was dealt and never shown. The desk holds six,
  with key 6, and the overlap keeps six beside the side panel at 1280 pixels.

The motion is tested by running the hand's systems over simulated time
(`the_hand_deals_lifts_and_shakes`, `a_turned_tile_spins_into_its_new_turn`).

### The wide turn (2026-10-14)

`TileShape::WideBend`, "WIDE TURN / 2 ways, a wide turn", two to a district in every deck,
the Rogue's included; the sharp turn's line now reads "2 ways, a sharp turn". Like the T,
no authoring: the corpus's `hall_turn_120` has always rendered it, and is walled true
since the tile fix above. Every two-doorway cell can now be filled by a card. A cell
needing three doorways in a row still cannot, so the doorstep check stays, and its test
now builds that trap.

- **Measured** (`opening_balance_on_production_seeds`): both teams climb on all six
  seeds, the first at 55 to 98 seconds and the second at 98 to 135 (up to 152 before),
  and every team claims one to three rewards. Mirrored teams still finish up to 79
  seconds apart (seed 3).
- `a_contradiction_retracts_out_of_the_physical_facility` played its contradiction
  through the team's Architect, which the rules refuse since the mismatch rule; it had
  kept passing on a partial repair the old deck happened to offer. The Rogue plays it now.

Ascent input version 13, LAN protocol 28.

## After the 2026-10-14 playtest

Will: generally better, but it crashed (the first in a long while); some paths through the
wonders were unclear; stair and cistern cards were dealt and then refused; a card with
three doorways side by side would help; middle-drag to pan and zoom keys, as the wheel was
unreliable.

- **The crash.** Nothing of it survived: a panic prints only to the console the game was
  started from. Every panic now also writes a report, with a full backtrace, to
  `crashes/` beside the settings (`~/.config/observed2/crashes/` on Linux;
  `game/src/crash_log.rs`). The cause is still unknown.
- **Paths through the wonders.** The board's roads now run through every built room
  cell along the doorways the rules join it by, a wonder's three cells joined inside it
  and out through its doorways, so whether a route goes through one reads off the board.
- **Stair and cistern cards.** The hand was kept to tiles only while the team's route
  was unfinished; the moment it opened, with the team still on floor one, which refuses
  both, they were dealt. It is kept to tiles while the whole team is on floor one
  (`ArchitectLab::all_on_opening_floor`).
- **The fan** (`TileShape::Fan`, "FAN / 3 ways, side by side"), two to a district in every
  deck. With it every pattern of two or three doorways has a card; four in a row still
  has none, so the doorstep check stays and its test builds that trap.
- **Pan and zoom.** Middle-drag pans, the floor under the cursor staying under it; the
  wheel, + and - (keyboard or keypad) zoom by steps; Z frames the whole floor or the team's
  ground and sets the view back.

- **Found on the way: a launch that could not start.** On the LAN server's default
  lattice (12 by 9), rooms reaching from floor one into floor two can stand on the
  hexagon's edge; the opening keeps such rooms whole, and the ring was laid over them, so
  the facility refused the whole opening (`Opening(Clearing)`) on seeds 23, 24 and 27 of
  40. The server seeds by the clock, so it struck at random. The ring now goes round
  what the opening keeps, opening onto it only where it opens back
  (`the_ring_goes_round_rooms_the_opening_keeps`). Whether this was the playtest's crash is
  not known: a launch that cannot start reports an error, it does not crash the game.
- **Two tests made deterministic again.** `darkness_ends_a_match_only_when_it_is_the_objective`
  now plays the eight-floor lab with power that never comes back, and asserts what it is
  about: a hold nobody selected never wins the Rogue the match.

Ascent input version 14, LAN protocol 29.

## The desk, decluttered, and the board on its table (2026-10-15)

Will: "another pass to the UI/UX for the architect - I'm seeing a bit of clutter, overlap,
etc. In particular, let's think of ways to make the board itself look fun"
([before](../evidence/desk_2026_10_15/before.png),
[after](../evidence/desk_2026_10_15/board-on-its-table.png)).

### Clutter and overlap

- **The board fills its space.** It was framed by its plan's bounding box turned to the
  isometric bearing, a third of the size it could be, and on floor one by the lattice
  round the hexagon. It is framed by the outline of its cells as the camera sees them
  (`pick::frame`), and an opening's floor by its hexagon.
- **The hand is held low.** A card at rest shows its top, name, glyph and most of its
  tile, the rest below the window's edge; pointed at, it rises whole. The board gains the
  height of most of a card.
- **Keys and legend on H.** The seventeen-line key at the foot of the side panel and the
  controls under the hand are one card over the board (`architect::chrome`,
  [the card](../evidence/desk_2026_10_15/keys-and-legend.png)), out and away on H or its
  button, away on Esc.
- **The card panel** shows no second picture of the card (the card itself rises from the
  hand), turns and plays from one row, discards or puts down from another, and offers to
  go to another floor only when the card fits there and not here
  ([picked up](../evidence/desk_2026_10_15/card-picked-up.png)).
- **Nothing wraps:** the floor's name on one line, button labels on one line and shorter,
  each reward on its own line.

### The board, fun

- **On a table** (`architect::table`): green felt under a lamp, light over the middle
  falling off to dark, with a grain.
- **A board**: an opening's floor is a hexagonal wooden board, its frame standing out past
  the cells, its empty cells dark slots in it, a gold trim round the play area. Other
  floors lie on a wooden slab under their cells. The two floors once drawn hazed beneath
  the board are gone; the climb is the side panel's to show.
- **Pieces** (`architect::idle`): an Observer is a pawn, base, body and eye, bobbing; a
  Guardian hovers and turns; a wonder's prize turns slowly on its base; a sealed lair's
  bar breathes; the goal's flag flutters. Slow and out of step, so nothing reads as an
  event.

### Closer, in more detail, and things on the table (2026-10-15)

Will: "would it be better with a default close zoom and higher detail on the tiles?
Perhaps some diegetic elements as well?"

- **Close by default** (`architect::framing`): the board frames the team's work, its
  bodies, what it and its Architect have built and the stair it is building to, with two
  cells round them; on an opening's floor no longer the whole ring the team has walked.
  Z frames the whole board ([close](../evidence/desk_2026_10_15b/close-zoom.png)).
- **Floors in detail** (`architect::cutaway`): a walked or remembered floor carries a
  flagstone pattern, laid in world space so it runs on from tile to tile, in its
  district's colour; a plan stays plain. The cards' miniatures carry it too.
- **Lamps** (`architect::lamps`): every practical the floor's tiles were authored with is
  lit on the board, a bulb under the cut walls and a pool of its district's light on the
  floor; a floor without power is dark, so the board shows power as the building does
  ([detail](../evidence/desk_2026_10_15b/tile-detail.png)).
- **The tray** (`architect::tray`): the Architect's corner of the table, in the side
  panel under the climb: the deck as tall as the cards left to draw, the discards thrown
  down beside it, an hourglass whose sand is the cooldown and which turns over as each
  starts, gold chips for claimed wonders inlaid by what they give, red chips for the
  Rogue's debt ([the tray](../evidence/desk_2026_10_15b/tray.png)). The legend names
  them.

### Every floor dressed as its place (2026-10-15)

Will: "lean heavily into the theme of the game and each floor, to really stylize
everything". Each floor's dress is one table in the style crate
(`observed_style::board_theme`), applied by the desk:

| Floor | Table | Underfoot / walls | Board and rim | Air |
|---|---|---|---|---|
| Backrooms | damp carpet | carpet / wallpaper | ceiling-tile board | dust; the tubes buzz |
| Library | leather, a tooled gold border | parquet / book spines | oxblood, gold leaf | falling paper |
| Lumen | a lightbox | terrazzo / panels | white enamel, chrome | still, and no shadows |
| Zen | sand raked round the board and three stones | tatami / timber | black lacquer, vermilion | rain |
| Monument | black stone, light running in, three steps back | faceted stone, lit joints | light in the joint | motes rising |
| Reactor | grating over a glow | tread plate / ribbed steel | gunmetal, hazard stripes | embers |
| Sky | cloud | deck boards | cedar, white | cloud under the board |

- **Tiles** (`architect::weaves`): repeating images laid in world space; a wall's face is
  striped across `3u + v`, which no side of a hex runs along. Tile and stair cards draw
  their tile in the floor in view's dress.
- **The table** (`architect::tabletops`) is one image in metres round the board, fading to
  the theme's dark, with a plain plane past it; the rim runs round every floor's edge.
- **The plan** stays blue on every floor, so the legend holds, on a blueprint grid that
  breathes (unwalked space is not yet committed), and its roads are thin blueprint ink, so a
  floor ahead reads as a drawing instead of a mesh of roads. No floor's empty slot may be
  blueprint blue (a test; the Sky's were).
- **The desk**: the floor's place name in its accent with a one-line motto, panel edges in
  the accent, the tray's felt the floor's table. The legend names the weather as "the
  floor's air, nothing more", so rain never reads as a signal.

Evidence: `OBSERVED2_CAPTURE_FLOORS=1` beside `OBSERVED2_CAPTURE_HEX_WFC_ARCHITECT`
tours every floor ([Zen](../evidence/floors_2026_10_15/zen.png),
[Monument](../evidence/floors_2026_10_15/monument.png),
[Reactor](../evidence/floors_2026_10_15/reactor.png),
[Sky](../evidence/floors_2026_10_15/sky.png),
[the cards, floor by floor](../evidence/floors_2026_10_15/cards-by-floor.png)). Stills
only; weather, the buzz and the plan's breath were not watched in motion.

## Every floor a hexagon (2026-10-15)

Will: "use a hexagon shape for all the floors, not just floor 1", a true hexagon lattice
rather than rock carved round one, the summit in the middle of the top floor, and "could be
radius 8".

- **The lattice** (`observed_hex::LatticeShape`): a `HexGridSize` is a parallelogram or a
  hexagon. A hexagon keeps its bounding parallelogram's indexing, so a cell's index never
  moves; its corners are simply not cells (`contains`), and every neighbour lookup already
  passed through `contains`. `HexGridSize::cells` walks the cells.
- **The solver**: its dense arrays still span the parallelogram; the corners are held void,
  sealed every way, and never handed out (`collapse::materialize`). Room anchors, the carve
  and validation walk only cells (`constraints::lattice_cells`). A cell missing any
  neighbour is on the open-air edge, whatever the outline.
- **The facility** (`HexWfcConfig::hexagon`, `ascent::plan::facility`): the production
  lattice's eight floors as hexagons of radius `ascent::plan::FLOOR_RADIUS` = 8. The way in
  is floor one's west corner; the summit is the middle of the top floor. Only an Ascent
  launch takes it; every other mode keeps the parallelogram, unchanged seed for seed. The
  launch carries the shape (LAN 30, Ascent input 15).
- **Solve cost**, 16 seeds with the opening's pins (`hexagon_floors_solve_at_each_radius`):

  | Radius | Cells a floor | Solved | Median | Slowest |
  |---|---|---|---|---|
  | 8 | 217 | 16/16 | 0.59 s | 1.8 s |
  | 10 | 331 | 16/16 | 0.93 s | 1.4 s |
  | 12 | 469 | 16/16 | 1.43 s | 3.4 s |

  The solve runs off the main thread; a LAN client waits ten seconds of server silence.
- **A way up, checked** (`ascent::plan::solve_opening`): the solve guarantees a way from
  its spawn to its summit, and that way can cross floor one, which the opening clears. Seed
  4 lost it: both teams finished their routes to a stair that led nowhere. An Ascent's
  facility is now refused when its opening would leave the stair no way to the summit, and a
  launch that may move its seed takes the next (15 of 16 seeds open at radius 8).
- **Floor one's hands** stay tiles when a station deals its card, and take tiles from the
  discards when none is left to draw; both showed up on the new layout.
- **The desk**: every hexagon floor is one hexagonal board with its rim; picking, framing
  and the whole-floor view take the lattice's cells, and the climb stack's plates are
  hexagons.
- **Balance** (`opening_balance_on_production_seeds`, six seeds): both teams climb on every
  seed, the first at 64 to 132 s and the second at 73 to 146 s (the parallelogram: 55 to
  98 s and 98 to 135 s); mirrored teams finish up to 82 s apart. No Rogue tiles, no lairs
  opened.

Evidence: [floor one](../evidence/hexagon_floors_2026_10_15/floor1-backrooms.png),
[Zen](../evidence/hexagon_floors_2026_10_15/floor4-zen.png), and
[the Sky, its summit in the middle](../evidence/hexagon_floors_2026_10_15/floor8-sky-summit.png).

Not done: the physics arena and the sky still size themselves from the bounding
parallelogram, which is larger than the hexagon and harmless.
