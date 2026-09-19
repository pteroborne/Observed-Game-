# Technical Survey: Grounding Rogue AI Variable Objectives in Current Engine Reality

**Target Branch:** `design/rai-objectives`  
**Working Directory:** `/run/media/will/BigFastDrive/Observed 2/.claude/worktrees/rai-design`  
**Author:** Antigravity (Pair Programming Agent)  
**Date:** September 19, 2026  
**Companion Document:** Parallel design draft by Claude session  

---

## 1. Executive Summary & Architectural Grounding

In the current codebase, the Rogue Architect has exactly one win condition: **total denial**. As implemented in `labs/architect_lab/src/sim.rs:589-599`, the match ends in `MatchOutcome::RogueVictory` when every remaining loyal Observer is simultaneously `ObserverState::Jailed` or `ObserverState::Corrupted`. The Rogue bot's behavior tree (`labs/architect_lab/src/sim/behavior.rs:423-572`) is hardwired exclusively around this goal—evaluating card plays by whether they shorten Guardian paths to Observers (`guardian_route_score`), release disturbance waves of minor Guardians, or contest generators to cut power.

Because the Rogue's victory condition is purely negative (stopping the ascent through containment and destruction), play can devolve into unresolvable stalemate: a facility eaten into voids where neither faction can progress. Introducing **variable Rogue objectives** gives the Rogue positive, constructive victory conditions.

This technical survey grounds five candidate Rogue objectives against the live codebase:
1. **Complete a composition** (build a specific structure or pattern)
2. **Purge intruders** (the existing all-jailed condition)
3. **Congregate major Guardians at a location**
4. **Reach equilibrium** (drive contradictions to zero, a settled structure)
5. **Extend to depth N** (grow the facility downward or outward)

### Summary Scorecard

| Candidate Objective | Expressible in Sim Today? | Implementation Complexity | Per-Tick Win Check Cost | Determinism Risk | Engine Naturalness |
|---|---|---|---|---|---|
| **1. Complete a composition** | Partial (tile placement exists; pattern matching does not) | Medium | $O(1)$ if event-driven; $O(P \cdot K)$ if polled | Zero if canonical ordering observed | **Good** if anchored or relative motif; **Poor** if general subgraph isomorphism |
| **2. Purge intruders** | **Yes (Shipped)** | Zero (Baseline) | $O(N_{\text{obs}})$ ($< 10\text{ ns}$) | Zero | **Native** (shipped baseline) |
| **3. Congregate major Guardians** | **Yes** | Low/Medium | $O(G)$ ($< 50\text{ ns}$) | Zero | **High** (if using metric distance / rooms; avoid per-tick A*) |
| **4. Reach equilibrium** | Partial (contradictions tracked, but starts at 0) | Low | $O(1)$ ($< 5\text{ ns}$) | Zero | **Medium** (requires disturbance or temporal precondition to avoid tick-0 win) |
| **5. Extend to depth N** | **No** (for downward/infinite); **Partial** (lateral void filling) | High / Rework | $O(1)$ cached | Zero | **Poor** for vertical growth; **Fair** for lateral branch radius |

---

## 2. Analysis of the Five Candidate Objectives

---

### Candidate 1: Complete a Composition (Build a Specific Structure or Pattern)

#### 1. Can the simulation express the goal state at all?
**Partially.**
* In `HexWfcWorld` (`crates/observed_facility/src/hex_wfc/mod.rs:395-448`), the facility layout is represented as `placements: BTreeMap<HexCoord, HexPlacement>`.
* Each `HexPlacement` (`mod.rs:107-138`) records `space: HexSpace` (Void, Hall, Room), `archetype: HexArchetype` (Straight, Corner, Junction, Ramp, Shaft, Expanse, Room, Void), `doors: u8` (bitmask of 6 lateral faces), and vertical ports `up: PortClass`, `down: PortClass`.
* The Rogue AI interacts with this grid by playing cards from `Deck` (`labs/architect_lab/src/sim/cards.rs:128-177`) via `ArchitectCommand::Play { card, target, rotation }` (`labs/architect_lab/src/sim/command.rs:20-25`).
* When a tile card is played (`labs/architect_lab/src/sim.rs:489-505`), the simulation sets:
  ```rust
  placement.space = HexSpace::Hall;
  placement.archetype = shape.archetype();
  placement.doors = shape.doors(rotation);
  placement.up = PortClass::Sealed;
  placement.down = PortClass::Sealed;
  ```
* **What cannot be expressed today:** There is currently **no concept of a multi-cell "composition" or pattern matcher** in `sim.rs` or `observed_facility`. The offline authoring tools (`tools/composition_studio/`) and profile generator (`crates/observed_facility/src/hex_wfc/profile.rs:320-373`) use `PinSet` (`HexPin` with `PinIntent`), and the solver stamps multi-cell rooms (`StampedBlueprint` in `crates/observed_facility/src/hex_wfc/blueprint.rs:67-75`), but at runtime during `ArchitectLab` execution, placements are mutated strictly as individual cells. The simulation does not recognize when a group of mutated cells satisfies a composite geometric shape.

#### 2. Types and functions existing vs. missing
* **Existing:**
  * `HexCoord` (`crates/observed_hex/src/coords.rs:9-14`): axial coordinates `(q, r, level)`.
  * `HexPlacement` (`crates/observed_facility/src/hex_wfc/mod.rs:107`): tile archetype and door masks.
  * `TileShape` (`labs/architect_lab/src/sim/cards.rs:44-99`): DeadEnd, Corridor, Bend, Junction, Hall.
  * `HexFace` (`crates/observed_hex/src/faces.rs`): 6 lateral faces + Up/Down.
* **Missing:**
  * A runtime pattern definition struct. For example:
    ```rust
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct CompositionPattern {
        pub name: &'static str,
        /// Relative offsets from an anchor or root cell.
        pub offsets: Vec<(i32, i32, Option<TileShape>, Option<u8>)>,
        /// Whether the pattern must be anchored to a specific landmark (e.g. Generator).
        pub anchor: Option<HexCoord>,
    }
    ```
  * A pattern verification function: `fn matches_pattern(world: &HexWfcWorld, root: HexCoord, pattern: &CompositionPattern) -> bool`.

#### 3. Per-tick win check cost
* **If anchored to a designated cell (e.g., "Surround the Level 0 Generator with Junctions"):**
  * The check inspects exactly $K$ predetermined coordinates (where $K \approx 3\text{--}7$).
  * Cost: $O(K)$ lookups in `world.placements` (`BTreeMap`). With $K = 6$, this takes $\approx 150\text{ ns}$. **Extremely cheap.**
* **If unanchored / translation-invariant (e.g., "Construct a closed 6-hex ring anywhere"):**
  * Checking every placed cell on every tick: For $P \approx 200$ non-void cells across 6 rotations, testing a 6-hex pattern naively would require $200 \times 6 \times 6 = 7{,}200$ lookups per tick ($\approx 1\text{ ms}$). Doing this at 60Hz tick rate in `ArchitectLab::tick()` would repeat the mistake of Backlog #12 (`docs/bug_backlog.md:182-190`, where `guardian.step` ran `route_between_cells` every tick and starved frame time).
  * **Solution:** The check should be **event-driven**, evaluated inside `ArchitectLab::submit(ArchitectCommand::Play)` (`sim.rs:472`). Only the newly placed or rotated tile could complete a pattern; scanning only patterns that overlap `target` requires testing at most $K$ root offsets and 6 rotations ($K \times 6$ tests on card play only, once every ~5-10 seconds of game time). Per-tick cost becomes **$O(1)$ zero overhead**.

#### 4. Determinism impact (§10 of `docs/architect_ascent_design.md`)
* Fully deterministic if the pattern evaluation checks coordinates in canonical order (sorted by `HexCoord` as ordered by `BTreeMap` keys).
* Rotational symmetry must have deterministic tie-breaking.

#### 5. Engine fit verdict: **GOOD (if anchored or small relative motif), POOR (if arbitrary graph isomorphism)**
* An objective such as "Construct a Conduit Loop (3 Bends + 1 Corridor)" or "Enclose the Central Substation" fits the card-play mechanic beautifully. It gives the Rogue a tangible building puzzle.
* Trying to support arbitrary runtime graph isomorphism ("create any cycle of length $\ge 8$") would be an algorithmic disaster for a tick-based Bevy sim.

---

### Candidate 2: Purge Intruders (The Current All-Jailed Condition)

#### 1. Can the simulation express the goal state at all?
**YES, completely.**
* This is the exact condition currently running in `labs/architect_lab/src/sim.rs:589-599`:
  ```rust
  // 1. Same-tick capture precedence: Guardian capture resolves before summit completion.
  // If all loyal observers have been eliminated (jailed or corrupted), Rogue wins.
  if !self.observers.is_empty()
      && self.observers.values().all(|observer| {
          observer.state == ObserverState::Jailed
              || observer.state == ObserverState::Corrupted
      })
  {
      self.outcome = MatchOutcome::RogueVictory;
      return;
  }
  ```
* Jailing is handled in `labs/architect_lab/src/sim/behavior.rs:411-421`:
  ```rust
  pub(crate) fn jail(&mut self, observer: ObserverId) {
      let prison = self.prison.lowest_cell;
      let observer = self.observers.get_mut(&observer).expect("known Observer");
      observer.cell = prison;
      observer.state = ObserverState::Jailed;
      observer.hold_beats = 0;
  }
  ```
* Fall corruption is handled in `labs/architect_lab/src/sim/falls.rs:77-85`:
  Falling into true void converts `ObserverState::Active -> ObserverState::Corrupted`.

#### 2. Types and functions existing vs. missing
* **Existing:**
  * `ObserverState` (`sim.rs:48-52`): `Active`, `Jailed`, `Corrupted`.
  * `Observer` (`sim.rs:54-62`).
  * `MatchOutcome` (`sim.rs:88-94`): `Running`, `RogueVictory`, `LoyalVictory`.
  * `ArchitectLab::jail` (`behavior.rs:411`).
  * Full suite of unit and pressure tests in `sim/tests.rs:460-485`.
* **Missing:**
  * Nothing.

#### 3. Per-tick win check cost
* Iterates through `self.observers.values()`.
* Typically $N_{\text{obs}} \in [1, 6]$.
* Cost: $\approx 5\text{--}10\text{ nanoseconds}$. Essentially free.

#### 4. Determinism impact (§10 of `docs/architect_ascent_design.md`)
* Zero risk. `self.observers` is a `BTreeMap<ObserverId, Observer>`. Iteration order is deterministic.

#### 5. Engine fit verdict: **NATIVE (Baseline)**
* The problem with this objective is not technical—it works flawlessly in code. The problem is purely ludological: when it is the *only* objective, the Rogue AI has no reason to create interesting facility geometry, only to choke corridors and corral survivors into killboxes.

---

### Candidate 3: Congregate Major Guardians at a Location

#### 1. Can the simulation express the goal state at all?
**YES.**
* Guardians exist in `ArchitectLab` as `guardians: BTreeMap<GuardianId, Guardian>` (`labs/architect_lab/src/sim.rs:139`).
* `Guardian` (`sim.rs:64-70`) has fields:
  ```rust
  pub struct Guardian {
      pub id: GuardianId,
      pub cell: HexCoord,
      pub last_detection: Option<HexCoord>,
      pub kind: GuardianKind,
  }
  ```
* `GuardianKind` (`labs/architect_lab/src/economy.rs:280-283`) explicitly differentiates `Major` (frozen by observation) from `Minor` (swarm entity, immune to observation).
* Position is discrete (`guardian.cell: HexCoord`).
* The simulation permits multiple Guardians to occupy the same cell (`labs/architect_lab/src/sim/behavior.rs:374-396` does not check for guardian-guardian collision).

#### 2. Types and functions existing vs. missing
* **Existing:**
  * `GuardianId`, `Guardian`, `GuardianKind::Major` (`sim.rs:64`, `economy.rs:280`).
  * `rogue_directive: Option<HexCoord>` in `sim.rs:141`: when the Rogue plays a card at `target`, `self.rogue_directive = Some(target)` is set (`sim.rs:515`).
  * Behavior tree steering in `behavior.rs:324-332`: Major Guardians route toward `rogue_directive` if not observed and no observer detected.
* **Missing & Structural Bottlenecks:**
  * **Number of Major Guardians:** In `ArchitectLab::for_world` (`sim.rs:250-255`), exactly **one** Major Guardian (`GuardianId(0)`) is spawned. Additional Major Guardians only appear if an Emergency Requisition is triggered (`labs/architect_lab/src/requisition.rs:159`). If only one Major Guardian exists, "congregating" is degenerate. Match configuration would need to spawn $M \ge 2$ Major Guardians (e.g. one per district/floor).
  * **Directive Clearing Defect (`behavior.rs:384-386`):**
    ```rust
    if self.rogue_directive == Some(next) {
        self.rogue_directive = None;
    }
    ```
    When the *first* Guardian reaches the target, `rogue_directive` is immediately wiped to `None`! Any second Guardian still en route will abandon the directive and fall back to patrol.
  * A target destination definition (e.g., `RallyPoint` coordinate or `RoomRole` target).

#### 3. Per-tick win check cost
* If defined by **metric distance** or **cell/room equality**:
  ```rust
  let major_guardians: Vec<&Guardian> = self.guardians.values()
      .filter(|g| g.kind == GuardianKind::Major)
      .collect();
  let congregated = major_guardians.len() >= REQUIRED_MAJORS
      && major_guardians.iter().all(|g| travel_distance(g.cell, target_cell) <= TOLERANCE_HOPS);
  ```
  * Filter over $G \le 10$ guardians, checking `travel_distance` (`crates/observed_hex/src/coords.rs:85-88`): $O(G)$ coordinate math.
  * Cost: $< 50\text{ nanoseconds}$.
* **Warning against Graph Path Distance:** Do NOT use `world.route_between(g.cell, target)` in the per-tick win check. As learned in Backlog #12, invoking A* search per guardian per tick destroys performance. Stick to hex coordinate metric distance or room membership.

#### 4. Determinism impact (§10 of `docs/architect_ascent_design.md`)
* `self.guardians` is a `BTreeMap<GuardianId, Guardian>`.
* Fully deterministic.

#### 5. Engine fit verdict: **VERY GOOD**
* The simulation already tracks Guardian cells, distinguishes Major from Minor, and provides a directive steering channel.
* Fixing the single-guardian directive wipe and configuring $\ge 2$ Major Guardians makes this an intuitive, high-tension objective: Observers can hear and see the heavy Guardians converging on a sector and must use their gaze to freeze them and break the convergence.

---

### Candidate 4: Reach Equilibrium (Drive Contradictions to Zero, Settled Structure)

#### 1. Can the simulation express the goal state at all?
**Partially (with a crucial caveat).**
* In `ArchitectLab` (`sim.rs:130`), contradictions are tracked in:
  ```rust
  pub contradictions: BTreeSet<HexCoord>,
  ```
* Contradictions are populated by `refresh_contradictions()` (`sim.rs:972-1000`), which scans `world.placements` and detects incompatible ports across boundaries using `observed_hex::ports_compatible`.
* `refresh_contradictions()` is called event-driven: after card plays (`sim.rs:518`) and after retraction collapses (`labs/architect_lab/src/sim/stability.rs:141`).
* **The Paradox:** At `tick == 0`, immediately following world generation, **`self.contradictions.is_empty()` is already TRUE!** WFC generation guarantees local port consistency across the entire facility.
* Therefore, a naive condition `if self.contradictions.is_empty() { RogueVictory }` would trigger victory at tick 0 without any actions taken.
* To express "Equilibrium" meaningfully, the simulation must track **disturbance, mutation, or elapsed stability under pressure**:
  - E.g., maintaining 0 contradictions for $T_{\text{stable}} = 600$ ticks *after* a minimum disturbance wave has been released, or after at least $K$ cards have been played, or while at least $M$ tiles differ from the initial seed layout.

#### 2. Types and functions existing vs. missing
* **Existing:**
  * `self.contradictions: BTreeSet<HexCoord>` (`sim.rs:130`).
  * `self.refresh_contradictions()` (`sim.rs:972-1000`).
  * Stability and retraction clock (`sim/stability.rs`): `RETRACTION_TICKS = 600`.
  * `EconomyState::disturbance` meter (`economy.rs:61, 200-240`).
* **Missing:**
  * No persistence or history of contradiction counts over time.
  * No "ticks spent in equilibrium" counter on `ArchitectLab`.
  * No threshold tracker verifying that the facility was destabilized and then restabilized.

#### 3. Per-tick win check cost
* Testing `self.contradictions.is_empty()` is an $O(1)$ call on `BTreeSet`.
* Incrementing a counter `self.ticks_in_equilibrium += 1` is a single integer operation.
* Cost: $\approx 1\text{--}3\text{ nanoseconds}$. **The fastest check possible.**

#### 4. Determinism impact (§10 of `docs/architect_ascent_design.md`)
* `BTreeSet::is_empty()` and integer timers are strictly deterministic.

#### 5. Engine fit verdict: **MEDIUM (Mechanically trivial, but design-sensitive)**
* In code, this takes 5 lines to implement.
* Ludologically, however, "drive contradictions to zero" runs counter to the Rogue AI's current tactical play. Currently, the Rogue intentionally plays contradictions to spike disturbance and release Minor Guardian waves (`sim/behavior.rs:465-483`, `economy.rs:36`).
* If the Rogue wins by having zero contradictions, the optimal strategy might be to **never play a card at all** or only play strictly matching corridors far away from players. For this objective to work, it must be paired with an active requirement (e.g. "Trigger a Level 2 Disturbance, then seal all fractures before the countdown expires").

---

### Candidate 5: Extend to Depth N (Grow the Facility Downward or Outward)

#### 1. Can the simulation express the goal state at all?
**NO for "downward"; PARTIALLY for "outward lateral expansion".**
* **The Vertical Lattice is Rigid:**
  * Lattice dimensions are strictly fixed at generation time in `HexGridSize` (`crates/observed_hex/src/coords.rs:19-24`):
    ```rust
    pub struct HexGridSize {
        pub cols: u16,
        pub rows: u16,
        pub levels: u8,
    }
    ```
  * `HexCoord.level` is an unsigned `u8` (`coords.rs:13`). Level 0 is the facility floor/foundation (where the Prison Core lives, `sim.rs:205-207`). Level `levels - 1` is the Summit/Exit.
  * There is no concept of negative levels (`level < 0`).
  * Furthermore, `HexGridSize::neighbor` (`coords.rs:58-69`) strictly clamps to `0..cols`, `0..rows`, `0..levels`.
  * The memory for `world.placements` is pre-allocated for the fixed bounding box `cols x rows x levels`. The engine does not support dynamic grid reallocation or chunk streaming.
* **Vertical Ports are Sealed by Cards:**
  * In `labs/architect_lab/src/sim/cards.rs:74-80`, cards only instantiate lateral shapes: `DeadEnd`, `Corridor`, `Bend`, `Junction`, `Hall`.
  * In `sim.rs:499-500`, every card play explicitly forces vertical ports closed:
    ```rust
    placement.up = PortClass::Sealed;
    placement.down = PortClass::Sealed;
    ```
  * The Rogue cannot place ramps or elevator shafts. Vertical transit is exclusively structural geometry solved during initial WFC.
* **What CAN be expressed: Outward Lateral Expansion into Void:**
  * While the bounding box is fixed, many grid cells inside the box are initialized as `HexSpace::Void`.
  * An Architect *can* play a tile into a `HexSpace::Void` cell if it attaches to an adjacent non-void doorway (`sim.rs:418-430`).
  * "Extend outward" can be expressed as: building a chain of tiles reaching an extreme coordinate radius (e.g., `lateral_distance(origin, cell) >= R`) or filling $K$ void cells on a floor.

#### 2. Types and functions existing vs. missing
* **Existing:**
  * `lateral_distance(a, b)` and `travel_distance(a, b)` in `observed_hex::coords`.
  * Void-to-Hall placement transition in `sim.rs:496`.
* **Missing:**
  * Dynamic grid resizing (does not exist in `observed_facility` and would break memory invariants).
  * Vertical card types (`CardKind::Ramp`, `CardKind::Shaft`).
  * Depth tracking.

#### 3. Per-tick win check cost
* If tracked on `ArchitectCommand::Play`:
  ```rust
  self.max_radial_extent = self.max_radial_extent.max(lateral_distance(FACILITY_CENTER, target));
  ```
  Cost: $O(1)$ integer math on card play. **Zero per-tick cost.**
* If scanned across all placements: $O(P)$ where $P \le 5600$. Takes $\approx 20\text{ }\mu\text{s}$.

#### 4. Determinism impact (§10 of `docs/architect_ascent_design.md`)
* Deterministic coordinate math.

#### 5. Engine fit verdict: **POOR for "depth downward"; FAIR for "radial reach outward"**
* If the design requires BLAME!-style "excavate downward into the infinite megastructure", this engine fundamentally cannot support it without a ground-up rewrite of `HexGridSize`, coordinates, and world projection.
* If re-scoped to "Expand the facility footprint outward to the perimeter" (filling peripheral void cells), it is technically trivial but visually claustrophobic on smaller lab grids (e.g. 7x5x3).

---

## 3. Cross-Cutting Section A: What an Observer Currently Learns from Architecture

A core premise of the design is that **Observers must infer the Rogue AI's objective by looking**. To ground this, we must audit what an Observer can actually see and learn in the current codebase versus the ground truth known to the simulation.

```
+-------------------------------------------------------------------------+
|                         SIMULATION GROUND TRUTH                         |
|  - Full placements grid (BTreeMap<HexCoord, HexPlacement>)              |
|  - Private Rogue Deck & Hand (sim.rs:129, cards.rs:128)                 |
|  - Rogue Directive (sim.rs:141, rogue_directive: Option<HexCoord>)      |
|  - Global Contradictions (sim.rs:130, BTreeSet<HexCoord>)               |
|  - Guardian locations & visits (sim.rs:139, 140)                        |
|  - World revisions (world.cell_revisions)                               |
+-------------------------------------------------------------------------+
                                    |
          Filtered through Observer Traversal & Line-of-Sight
                                    v
+-------------------------------------------------------------------------+
|                  OBSERVER MAP KNOWLEDGE & TACTICAL VIEW                 |
|  - HexPlayerMapKnowledge (model/knowledge.rs:37)                        |
|    * cells: BTreeMap<HexCoord, HexMapCellKnowledge>                     |
|    * discovery: Glimpsed (1-hop / monitor) vs Traversed (stepped on)    |
|    * known_ports: PortSignature                                         |
|    * room_role: Option<RoomRole> (only if entered/surveyed)             |
|    * is_stale: true if cell_revisions > last_confirmed_revision         |
|  - Tactical Map (game/src/hex_wfc/view/map/):                           |
|    * Height: Archetype (Straight, Corner, Junction)                     |
|    * Color: District Register                                           |
|    * Stability Cap: Permanent vs Held (lantern/player)                  |
|    * Stale tint: grayed out if rewired behind back                      |
+-------------------------------------------------------------------------+
```

### 1. The Observer Knowledge Model (`crates/observed_match/src/hex_wfc/model/knowledge.rs`)
The match layer strictly isolates player knowledge into `HexPlayerMapKnowledge` (lines 37-133):
* **Discovery Levels (`HexMapDiscovery`):**
  * `Traversed`: Cells that a player or deployed lantern has physically stood on (`knowledge.rs:58, 74`).
  * `Glimpsed`: Adjacent open neighbors of traversed cells (`knowledge.rs:65`), or cells within 2 hops of a Survey Monitor (`survey_local`, lines 78-90).
  * **Undiscovered cells do not exist in the map.** The map has zero entries for them.
* **Per-Cell Knowledge (`HexMapCellKnowledge`, lines 19-26):**
  * Records `known_ports: PortSignature` (which doorway faces are open/sealed).
  * Records `room_role: Option<RoomRole>` (only populated if the room was directly entered or revealed by a monitor; line 103-111).
  * Records `last_confirmed_revision: u32`.
  * Evaluates `is_stale(world, cell)` (lines 30-33):
    ```rust
    pub fn is_stale(self, world: &HexWfcWorld, cell: HexCoord) -> bool {
        !self.anchored
            && world.cell_revisions.get(&cell).copied().unwrap_or(0) > self.last_confirmed_revision
    }
    ```

### 2. The Survivor Map Presentation (`game/src/hex_wfc/view/map/`)
When the player presses `Tab` to view the isometric survivor map:
* Built in `build.rs:1-323` strictly from `HexPlayerMapKnowledge.cells`. Undiscovered hexes are never rendered.
* Uses four non-competing visual channels (`mod.rs:8-19`):
  1. **Colour:** Architecture register / district palette (`Institutional` vs `LiminalGrid`).
  2. **Height:** Tile archetype via `archetype_height` (`cell.rs:29-46`).
  3. **Footprint fill:** Room vs corridor ribbon vs vertical riser (`cell.rs:49-67`).
  4. **Link bars:** Drawn between cells if and only if **both** sides have been seen by survivors (`build.rs:328-389`).
  5. **Stability Caps:** Drawn on cells that are `Held` by a player or deployed lantern (`cell.rs:77-125`).
  6. **Staleness:** A cell whose revision was bumped while out of sight renders with desaturated stale shading (`cell.rs:148-156`).

### 3. The Critical Gap: Ground Truth vs. Exposed Knowledge
The following table contrasts what the simulation knows with what an Observer can learn under the current architecture:

| Game State Dimension | Simulation Ground Truth | Exposed to Observer Knowledge? | How Observer Sees / Senses It |
|---|---|---|---|
| **Rogue Hand & Deck** | Exact cards in hand, draw pile, discards | **NO** (Leak-free) | Completely invisible |
| **Rogue Card Plays** | Placed tile, updated doors, bumped revision | **Partial** | Only turns `Stale` if cell was previously known; invisible if played in unvisited void |
| **Active Contradictions** | `sim.contradictions: BTreeSet<HexCoord>` | **NO** | Not in `HexMapCellKnowledge`. Visible only in first-person as a mismatched doorway if visited |
| **Guardian Locations** | Exact coordinates of all Guardians | **NO** | Only visible via direct line-of-sight in 3D. Freezes Major Guardians (`self.observed`) |
| **Disturbance Meter** | `EconomyState.disturbance` (0-100) | **NO** | Not on HUD. Only signaled when wave releases or floor collapses |
| **Floor Power State** | `EconomyState.power: BTreeMap<u8, bool>` | **Implicit** | Lights dim, stations stop charging, doors cannot be toggled |

### 4. How Observers Can "Infer the Objective by Looking"
If variable objectives are introduced, how does an Observer read the Rogue's intent under these constraints?

1. **Inferring Candidate 1 (Complete a Composition):**
   * *Problem today:* If the Rogue builds in the dark (unexplored tiles), Observers see nothing. If the Rogue builds on explored tiles, they just turn `Stale` (gray). The player has no clue whether the Rogue is building a pattern or just obstructing a route.
   * *Required telegraph:* Modifying the tile presentation. When a tile is placed as part of an active composition, it should emit an acoustic rumble or conduit pulse. On the survivor map, stale cells that form part of a detected composition pattern could receive a distinct amber border or structural resonance marker.
2. **Inferring Candidate 3 (Congregate Guardians):**
   * *Problem today:* Observers cannot see Guardians through walls. They only freeze them when staring directly at them.
   * *Current telegraph:* Acoustic footstep audio and directional tremors. The `sim.guardian_visits` map (`sim.rs:140`) tracks route convergence. If multiple Guardians move toward the same sector, Observers in adjacent rooms hear heavy machinery synchronization.
3. **Inferring Candidate 4 (Reach Equilibrium):**
   * *Problem today:* Contradiction counts are completely hidden from the player client (only shown in lab debug UI: `view/ui/sync.rs:186`).
   * *Required telegraph:* Facility architectural stability meter on the survivor map (e.g. "Structural Stress: CRITICAL / REPAIRING"). When contradictions are repaired, the facility hum shifts from dissonant klaxons to steady hum.

---

## 4. Cross-Cutting Section B: Where a Variable Objective is Stored and Threaded

To introduce variable objectives without breaking determinism or the architecture boundaries defined in `agents.md`, the objective must be threaded through three distinct subsystems.

```
                           +------------------------+
                           |     RogueObjective     |
                           | (Enum on ArchitectLab) |
                           +------------------------+
                                       |
          +----------------------------+----------------------------+
          |                            |                            |
          v                            v                            v
+-------------------+        +--------------------+       +--------------------+
|     WIN CHECK     |        |    ROGUE BOT AI    |       |  OBSERVER SIGNALS  |
| sim.rs:589-630    |        | sim/behavior.rs    |       | knowledge.rs       |
| Evaluated on tick |        | Scored in intent   |       | Partial telegraphs |
+-------------------+        +--------------------+       +--------------------+
```

### 1. Data Representation (`labs/architect_lab/src/sim.rs`)
An objective enum should be defined in `sim.rs` and stored directly on `ArchitectLab`:

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RogueObjective {
    /// Eliminate all loyal observers (the baseline).
    PurgeIntruders,
    /// Assemble a specific multi-tile pattern at or near an anchor.
    CompleteComposition {
        anchor: HexCoord,
        target_shape: TileShape,
        count: u8,
    },
    /// Guide at least M major Guardians into the designated chamber.
    CongregateGuardians {
        rally_room: HexCoord,
        required_guardians: u8,
    },
    /// Trigger facility disturbance above threshold and then restore 0 contradictions.
    ReachEquilibrium {
        required_settled_ticks: u32,
    },
    /// Expand facility lateral footprint by N void claims.
    ExpandPerimeter {
        required_claims: u8,
    },
}
```

* Stored on `ArchitectLab`:
  ```rust
  pub struct ArchitectLab {
      // ...
      pub rogue_objective: RogueObjective,
      pub objective_progress: u32,
      // ...
  }
  ```

### 2. Threading into the Win Check (`labs/architect_lab/src/sim.rs:589-630`)
Currently, `ArchitectLab::tick()` evaluates outcomes in strict precedence:
1. Capture / Elimination (`sim.rs:589-599`): `self.observers.values().all(jailed | corrupted) -> RogueVictory`.
2. Summit Quorum (`sim.rs:601-630`): Loyal observers at exit cell $\ge$ required quorum $\to$ `LoyalVictory`.

With variable objectives, the win check becomes a modular dispatcher:
```rust
// Inside ArchitectLab::tick()
if self.outcome == MatchOutcome::Running {
    // 1. Same-tick capture precedence: purge always remains an active fail-safe
    if self.check_purge_victory() {
        self.outcome = MatchOutcome::RogueVictory;
        return;
    }

    // 2. Specific Rogue objective victory
    let rogue_won = match self.rogue_objective {
        RogueObjective::PurgeIntruders => false, // Handled above
        RogueObjective::CompleteComposition { .. } => self.check_composition_victory(),
        RogueObjective::CongregateGuardians { .. } => self.check_congregate_victory(),
        RogueObjective::ReachEquilibrium { required_settled_ticks } => {
            self.ticks_in_equilibrium >= required_settled_ticks && self.disturbance_peak_reached
        }
        RogueObjective::ExpandPerimeter { required_claims } => {
            self.void_tiles_claimed >= required_claims
        }
    };

    if rogue_won {
        self.outcome = MatchOutcome::RogueVictory;
        return;
    }

    // 3. Loyal Summit Quorum (existing lines 601-630)
    if self.check_summit_quorum() {
        self.outcome = MatchOutcome::LoyalVictory;
    }
}
```

### 3. Threading into the Rogue Bot Behavior Tree (`labs/architect_lab/src/sim/behavior.rs:423-572`)
This is where the deepest architectural change occurs.
Currently, `architect_intent()` is hardcoded to optimize only intruder elimination:
* `baseline = self.guardian_route_score()` (lines 438-462).
* Tests all legal plays in clone previews and picks the one that minimizes Guardian distance to Observers.

If the Rogue has an objective other than `PurgeIntruders`, **this behavior tree is counter-productive**. A Rogue trying to complete a conduit loop will waste cards shortening Guardian paths to players instead of laying conduit!

To support variable objectives, `architect_intent()` needs an objective-priority branch at the top of the decision tree:
```rust
pub(crate) fn architect_intent(&self) -> (Option<ArchitectCommand>, BehaviorTrace) {
    let mut trace = BehaviorTrace::default();
    if trace.test("wait for cooldown", self.cooldown > 0) {
        return (None, trace);
    }
    let commands = self.legal_commands();
    if commands.is_empty() {
        return (None, trace);
    }

    // Objective-driven command selection
    match self.rogue_objective {
        RogueObjective::CompleteComposition { .. } => {
            if let Some(cmd) = self.best_composition_play(&commands, &mut trace) {
                return (Some(cmd), trace);
            }
        }
        RogueObjective::CongregateGuardians { rally_room, .. } => {
            if let Some(cmd) = self.best_congregation_directive_play(&commands, rally_room, &mut trace) {
                return (Some(cmd), trace);
            }
        }
        RogueObjective::ReachEquilibrium { .. } => {
            if let Some(cmd) = self.best_stabilization_play(&commands, &mut trace) {
                return (Some(cmd), trace);
            }
        }
        RogueObjective::PurgeIntruders | RogueObjective::ExpandPerimeter { .. } => {
            // Fall through to existing intruder hunting logic (lines 433-572)
        }
    }

    // ... existing guardian route / disturbance logic as fallback ...
}
```

### 4. Threading into Knowledge Filtering (Preventing State Leaks)
Section 10 of `docs/architect_ascent_design.md` imposes strict test obligations:
> *"Loyal knowledge never leaks undiscovered structure or actors. Rogue knowledge exposes facility truth but not undetected loyal positions."*

When an objective is selected:
1. **The Rogue's objective must not be communicated directly in plaintext to the loyal team's network packets.** In LAN multiplayer (`docs/lan_integration.md`), sending `objective: CompleteComposition` in the match start packet would allow hacked clients to instantly know what to block.
2. **Instead, communication must be environmental and progressive:**
   * At match start, the loyal team receives only atmospheric signals (e.g. "Rogue Directive: SECTOR CONVERGENCE DETECTED" or "STRUCTURAL RECONSTRUCTION ACTIVE").
   * As Observers explore and discover modified cells or witness Guardian patterns, their tactical map census (`build.rs:41-57`) accumulates observations that clarify the objective.
   * This strictly preserves the information horizon tested in `observed_match/src/hex_wfc/model/knowledge.rs`.

---

## 5. Comparative Trade-Off Matrix

| Dimension | 1. Complete Composition | 2. Purge Intruders | 3. Congregate Guardians | 4. Reach Equilibrium | 5. Extend to Depth N |
|---|---|---|---|---|---|
| **Expressibility in Sim** | Partial | **Full (Shipped)** | **Full** | Partial (Needs timer) | **Poor** (Down) / **Fair** (Out) |
| **Missing Types** | `CompositionPattern` | None | Directive multi-fix, target room | Timer / Disturbance precondition | Vertical cards / grid dynamic sizing |
| **Per-Tick Win Cost** | $O(1)$ (event-driven on play) | $O(N_{\text{obs}})$ ($< 10\text{ ns}$) | $O(G)$ ($< 50\text{ ns}$) | $O(1)$ ($< 5\text{ ns}$) | $O(1)$ (cached) |
| **Bot AI Complexity** | Medium (pattern score) | **Low (Shipped)** | Low (route to rally) | Low (repair contradictions) | Low (step outward) |
| **Observer Telegraphing** | High (stale map tiles, pulses) | Natural (radio, sight) | High (auditory footsteps) | Medium (klaxons, hum) | Low (remote in void) |
| **Determinism Compliance** | Clean | Clean | Clean | Clean | Clean |
| **Design Balance Fit** | **Superior (Creative)** | **Baseline (Choke/Stall)** | **Superior (Stealth/Gaze)** | **Tricky (Passive play risk)** | **Poor (Clashes with lattice)** |

---

## 6. Recommendations for the Design Session

1. **Keep Candidate 2 (Purge Intruders) as a Universal Fallback:**
   Even when the Rogue has a primary objective (like Composition or Congregation), killing or jailing all Observers should always remain an immediate victory. It prevents Observers from completely ignoring Guardian threat.
2. **Candidate 3 (Congregate Major Guardians) is the Highest ROI New Objective:**
   * It requires minimal code changes (fixing the directive-clear line in `behavior.rs:384` and spawning 2+ Major Guardians in the match config).
   * It creates incredible asymmetric gameplay: Guardians become the Rogue's "convoy" that Observers must stalk, flank, and freeze with their gaze.
3. **Candidate 1 (Complete a Composition) is the Best Asymmetric Building Game:**
   * Must be anchored (e.g. around a power generator or key room) or specified as a compact local motif (4-6 tiles) to avoid tick-rate graph isomorphism costs.
   * Gives the Rogue a reason to carefully manage hand rotation and district alignment.
4. **Reject Candidate 5 (Extend to Depth N) for Vertical Growth:**
   * The engine's coordinate system (`HexCoord.level: u8`), static lattice bounds (`HexGridSize`), and card mechanics (`placement.up/down = Sealed`) cannot support downward expansion without substantial architectural rewrites.
5. **Add Preconditions to Candidate 4 (Reach Equilibrium):**
   * If equilibrium is used, require reaching $\ge 80$ disturbance and holding 0 contradictions for $\ge 300$ ticks, so the Rogue cannot win at tick 0 by passing.
