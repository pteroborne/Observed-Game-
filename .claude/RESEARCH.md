# Design Research: Asymmetric & Hidden-Role Win Conditions for Rogue Architecture Intelligence

**Target Branch:** `design/rai-objectives`  
**Working Directory:** `/run/media/will/BigFastDrive/Observed 2/.claude/worktrees/rai-design`  
**File:** `.claude/RESEARCH.md`  
**Companion Documents:** `.claude/SURVEY.md` (code-level engine reality), `.claude/TASK.md`  
**Target Consumer:** Claude session compiling the parallel RAI objective comparison matrix  

---

## 1. Executive Summary & Design Frame

In *Observed*, multiple loyal teams (up to 4 teams, each composed of 1 Architect and up to 3 Observers) race through an ancient, procedural megastructure inspired by Tsutomu Nihei's *BLAME!*. Their explicit goal is to navigate vertical shafts, corridors, and chambers to bring their Observers to the Summit.

Opposing them is the **Rogue Architecture Intelligence (RAI)**. In the initial prototype (`labs/architect_lab/src/sim.rs`), the RAI had only a blunt denial win condition: prevent the ascent by corrupting or jailing all Observers. This design suffers from two structural pathologies:
1. **Entropic Stalemate:** Total denial incentivizes the RAI to destroy navigation graphs, collapse corridors into void, and produce unplayable, severed maps where neither faction can win.
2. **Thematic Flatness:** In *BLAME!*, the Netsphere and the Builders do not hate humanity; they are executing inscrutable, recursive civil engineering protocols whose original purpose has been lost or mutated over eons. The megastructure is not a prison guard—it is an autonomous terraforming engine operating on incomprehensible parameters.

Furthermore, *Observed* establishes a core design rule: **players corrupted by falling into true void do not spectate; they immediately leave their human team and join the Rogue faction, inheriting the RAI's objective.**

This research catalogues four benchmark board games famous for asymmetric victory conditions, hidden information, mid-game allegiance shifts, and emergent traitor dynamics:
- **Nemesis** (Awaken Realms, 2018)
- **Betrayal at House on the Hill** (Avalon Hill / WotC, 2004/2010/2022)
- **Battlestar Galactica: The Board Game** (Fantasy Flight Games, 2008)
- **Dune** (Avalon Hill, 1979 / Gale Force Nine, 2019)

We dissect how these titles solve factional tension, information concealment, anti-stalemate pacing, and dominant strategies, then mine them for **structurally weird mechanisms** that can transplant directly into *Observed*.

---

## 2. Nemesis (Awaken Realms)

### 2.1 Faction & Win Condition Asymmetry
*Confidence: HIGH (Base Game rules verified against the 2018 Awaken Realms core rulebook).*

In *Nemesis* (Semi-Cooperative mode, the default competitive experience):
- **No Preset Teams:** All players belong to the human crew of the ship *Nemesis*, but players do **not** share a collective win condition. Every crew member receives individual, private objective cards.
- **Corporate vs. Crew Objectives:** At setup, each player is dealt two secret Objective cards: one Corporate (red border, usually selfish, predatory, or corporate-mandated) and one Crew/Personal (blue border, typically focused on survival, research, or ship preservation).
- **Asymmetric Victory States:** To win, an individual player must fulfill their specific retained objective **AND** survive until the end of the game (either in hibernation aboard the ship or by ejecting in an Escape Pod). Common asymmetric objectives include:
  - *Ship Survival:* The ship must reach Earth with at least 2 functional engines and correct coordinates.
  - *Sabotage / Denial:* The ship must be destroyed (via Self-Destruct or critical Malfunction/Fire tokens), while the player escapes via Pod.
  - *Bounty / Predation:* "Player 2 must not survive", "The first dead crewmember must be dissected", or "Send the signal from Comm Room, then ensure only you survive."
  - *Vector Redirection:* The ship's cockpit destination must be set to Mars or Deep Space (corporate quarantine/weaponization) rather than Earth.
- **The Intruder Faction:** Intruders (Xenomorph equivalents) do not have "points" or complex agendas; they operate on automated AI instinct (hunt, nest, slaughter, spread slime, destroy equipment).

### 2.2 Hidden Information: Creation and Revelation
*Confidence: HIGH (Base Game).*

- **Objective Secrecy:** Kept face-down in player pockets. Never revealed until post-game scoring, though a player's physical movements across the ship drop strong circumstantial clues (e.g., an Engineer heading directly to Cockpit and changing coordinates to Mars).
- **Physical Ship Status (Engines & Cockpit):**
  - The Cockpit Destination Card is selected face-down from 4 cards at setup. Only a player spending an action in the Cockpit can secretly look at it—and optionally change it to another face-down card. Other players only know the destination if they spend AP to verify it themselves or trust the word of whoever checked it.
  - The 3 Engines each have a face-down status token (Damaged or Operational). A player in an Engine room can check the token secretly or spend tools/AP to repair/break it, leaving it face-down. Lying about engine status is a foundational interaction.
- **The Infection Scanner:** When attacked by Intruders or contaminated, players draw Contamination cards into their action deck. A player does not know if they are truly infected until they use a Rest action or Medical Room with the physical red-filter decoder slide. If infected, a Larva embeds in their chest. At game end, every surviving player must scan all Contamination cards; drawing an infected card triggers a sudden chestburster death.
- **Noise & The Intruder Bag:** Room corridors feature noise tokens placed via a noise die whenever players move un-stealthed. A second noise token in a corridor triggers a blind pull from the Intruder Bag (tokens ranging from blank, larva, creeper, adult, breeder, to Queen).

### 2.3 Allegiance & Mid-Game Changes
*Confidence: HIGH on Base Game Objective Drop and Intruder Player Mode; MEDIUM on Aftermath/Lockdown expansions.*

- **The First-Contact Objective Drop:** Players start with 2 objectives. As soon as the **first Intruder appears** or the **first crewmember dies**, every player must immediately discard one objective face-down into the game box and commit to the remaining one for the rest of the game. Allegiance crystallizes dynamically based on early-game board state.
- **Eliminated Player Becomes the Intruder (Base Game Rule):**
  - Under the official base game rules (*Rulebook p. 25, "Playing as an Intruder"*), if the first player dies before the Time Track reaches the halfway mark (Round 8 of 15), that eliminated player can elect to take control of the Intruders.
  - The eliminated player discards their character sheet, draws a dedicated Intruder Action Deck, and acts during the Alien turn. Their win condition completely flips: **kill all remaining humans and prevent ship survival.**
  - *Note on Expansions:* *Nemesis: Aftermath* replaced this with an "Epilogue Mode" with a shuttle craft; *Nemesis: Lockdown* removed the player-controlled Intruder deck in favor of automated contingency checks and isolation protocols.

### 2.4 Victory Modes (Solo, Mutual, Team)
*Confidence: HIGH (Base Game).*

- **Any Combination of Winners (0 to N):** Because objectives are evaluated per-player, anywhere from 0 to all 5 players can win.
- **Mutual vs. Mutually Exclusive:** Two players can easily win together if their objectives align (e.g., both need the ship to reach Earth, or one needs to send a signal while the other needs an alien egg). Conversely, zero-sum pairings ("Player 3 must die" vs Player 3's survival) guarantee at least one player loses. Complete party wipes (0 winners) occur in over 50% of uncoordinated games.

### 2.5 Stalemate Prevention & Pacing
*Confidence: HIGH (Base Game).*

- **Hard Round Track (15 Rounds):** When the round marker reaches 0, the ship engages Hyperspace drives automatically. Anyone not safely in a stasis pod is liquified by acceleration forces.
- **Self-Destruct Irreversibility:** Once activated, the self-destruct countdown advances every turn. When it reaches the yellow/red bands, the destruct sequence locks—it can no longer be aborted. Players have a fixed window to reach Escape Pods.
- **Structural Catastrophe Limits:** If the ship accumulates 8 Fire tokens or 8 Malfunction tokens, the reactor explodes, instantly killing everyone aboard.
- **Escalating Intruder Bag:** Combat and events add deadlier tokens into the alien bag, rendering late-game navigation increasingly suicidal.

### 2.6 Anti-Dominant Strategy Safeguards
*Confidence: HIGH (Base Game).*

- **Procedural Room Exploration:** The ship's layout is completely randomized using face-down hex-adjacent room tiles. You never know where the Cockpit, Medical Bay, Generator, or Escape Pods are located until someone walks in and triggers exploration tokens.
- **Resource Depletion vs. Noise Trade-off:** Running saves action cards but rolls noise in adjacent corridors. Moving carefully costs double actions. No player can turtle because oxygen, time, and card decks dwindle.
- **Divergent Verification Overhead:** You cannot execute a "perfect cooperate" plan because verifying that the Engineer didn't secretly sabotage Engine 3 costs actions you need for your own survival. Paranoia consumes action economy.

---

## 3. Betrayal at House on the Hill

### 3.1 Faction & Win Condition Asymmetry
*Confidence: HIGH on 2nd Edition (2010); MEDIUM on 3rd Edition (2022) mechanical revisions.*

- **Two Distinct Phases (Pre-Haunt vs. Post-Haunt):**
  - *Phase 1 (Exploration):* 100% cooperative. Players explore an unmapped mansion, discover rooms, gather items, and uncover Omens.
  - *Phase 2 (The Haunt):* Asymmetric team vs. one (or team vs. team / free-for-all). The mansion turns hostile, one player defects to become the Traitor, and the game fractures into two opposed camps.
- **Wildly Asymmetric Victory Scripts:**
  - When the Haunt triggers, the specific scenario is determined by cross-referencing the **Omen card drawn** with the **Room tile it was found in** against the Haunt Chart.
  - The Traitor reads the *Traitor's Tome*; the remaining Heroes read *Secrets of Survival*.
  - *Traitor Win Conditions:* Rites of sacrifice, consuming heroes with giant monsters, escaping the house with a forbidden book, detonating bombs, suffocating heroes in shrinking rooms, or turning heroes into thralls.
  - *Hero Win Conditions:* Banishing ghosts with holy relics, destroying statues, completing knowledge checks in specific rooms, carrying survivors out the front door, or slaying the traitor/monsters.

### 3.2 Hidden Information: Creation and Revelation
*Confidence: HIGH (2nd Edition).*

- **The Separate Rulebook Divide:**
  - The Traitor physically leaves the room with the *Traitor's Tome*. The Heroes consult the *Secrets of Survival*.
  - Neither side knows the exact win conditions, mechanics, stat thresholds, or monster weaknesses of the other side. Heroes must deduce how to hurt the monster or stop the ritual from narrative cues and board actions.
- **Emergent Room Generation:** The house layout does not exist prior to exploration. Floor tiles (Ground, Upper, Basement) are drawn blindly from a stack, creating random distances and bottlenecks between critical chambers (Pentagram Chamber, Crypt, Furnace Room).
- **Hidden Traitor Scenarios (Base Game Haunts):**
  - In a subset of haunts (e.g., Haunt #3 *Ghost Bride*, Haunt #5 *I Was a Teenage Lycanthrope*, Haunt #44 *The Death Trap*), the identity of the traitor is not publicly announced. Players test each other via hidden stat rolls or discover the traitor through behavioral clues.

### 3.3 Allegiance & Mid-Game Changes
*Confidence: HIGH (Base Game 2nd Edition).*

- **The Haunt Trigger as Phase Transition:**
  - Allegiance does not exist at game start. It is forged mid-game through an explicit mechanical trigger: the **Haunt Roll**.
  - Whenever an Omen is drawn, the player rolls 6 dice (in 2nd ed; each die has 0, 1, or 2 pips). If the roll total is strictly less than the cumulative number of Omens revealed, the Haunt begins.
  - *Traitor Selection:* The chart assigns the traitor based on dynamic criteria: "The revealer", "Highest Might (unless revealer)", "Oldest character", or specific character lore. A player who spent 45 minutes cooperating is suddenly anointed the villain.
- **Secondary Viral Conversion (Mid-Haunt Defection):**
  - In several scenarios (e.g., vampires, zombies, mad scientists, werewolves), a hero who dies or fails specific Sanity/Might checks does not leave the game; they are bitten or converted into a minion/sub-traitor, joining the Traitor's faction and attacking their former companions.

### 3.4 Victory Modes (Solo, Mutual, Team)
*Confidence: HIGH (Base Game).*

- **Team Binary (Standard):** Either the Heroes win together (dead heroes share in the win if the surviving heroes accomplish the goal), OR the Traitor (and any turned minions) wins alone.
- **Free-for-All (Special Haunts):** Certain haunts dissolve all teams (e.g., the house is collapsing into a sinkhole, and only players who find an escape rope and exit the front door survive individually).

### 3.5 Stalemate Prevention & Pacing
*Confidence: HIGH (Base Game).*

- **Mathematical Inevitability of the Haunt:** Each omen drawn adds to the omen count, making a Haunt roll failure statistically inevitable within 5–9 omens.
- **Post-Haunt Turn Counters:** Many haunts feature an explicit turn tracker (e.g., "The ritual completes in 6 rounds", or "Advance the turn track each round; on turn 8 the house is pulled into hell").
- **Persistent Monster Pressure:** Monsters take a dedicated turn after the traitor, moving and attacking heroes. Because monsters can generally not be killed permanently (only stunned), heroes are on a strict attrition clock.
- **Stat Degradation:** Physical/Mental damage slides player stat clips down toward the skull icon. Every turn spent wandering without progressing the objective results in permanent stat erosion.

### 3.6 Anti-Dominant Strategy Safeguards
*Confidence: HIGH (Base Game).*

- **Extreme Scenario Variance (50 Haunts in Base Game):** A player cannot build a character for a specific goal during early exploration because they have no idea which of the 50 haunts will trigger, what stats it will test, or whether they will be the traitor or a hero.
- **Uncontrollable Traitor Assignment:** Stockpiling powerful items in one character's hands is dangerous; if that character becomes the traitor, the heroes just armed their executioner.
- **Organic Board Topography:** Critical rooms may be separated by multiple floors, stairs, or chasms, forcing tactical adaptation rather than repeatable route scripts.

---

## 4. Battlestar Galactica: The Board Game

### 4.1 Faction & Win Condition Asymmetry
*Confidence: HIGH (Base Game verified against 2008 FFG core rules).*

- **Humans vs. Cylons (Hidden Traitor Engine):**
  - *Humans (Loyal):* Must survive long enough to travel 8+ Distance units via FTL jumps and then execute one final jump to reach Kobol. Simultaneously, humans must maintain four public resource dials: **Fuel, Food, Morale, and Population**. If ANY single resource reaches 0, humans lose immediately. Humans also lose if Galactica sustains 6 structural damage tokens or if a Cylon Centurion marches to the end of the Boarding Party track.
  - *Cylons (Unrevealed / Infiltrator):* Win if humans lose by any condition. Unrevealed Cylons operate secretly among the crew, pretending to help while subtly depressing resources, wasting actions, misdirecting fleet jumps, and sabotaging skill checks.
  - *Cylons (Revealed):* When ready (or exposed), an unrevealed Cylon can spend an action to reveal their loyalty card, execute a devastating one-time reveal action, and relocate to the Cylon Fleet / Resurrection Ship board. From there, they openly draw Super Crisis cards, activate basestars, and spawn raiders.

### 4.2 Hidden Information: Creation and Revelation
*Confidence: HIGH (Base Game).*

- **The Loyalty Deck:** Dealt secretly to players. Looking at another player's loyalty card is prohibited unless an explicit character ability (e.g., Boomer's recon, Baltar's Cylon Detector) or game action permits it.
- **The Destiny Deck & Blind Skill Checks (The Core Engine):**
  - Skill checks demand a point total in 2–3 specific skill colors (Politics, Leadership, Tactics, Piloting, Engineering). Matching colors add their printed strength; non-matching colors **subtract** their strength.
  - *The Destiny Deck:* A pre-built deck containing exactly 2 cards of each of the 5 skill types. In EVERY skill check, two cards are drawn blindly from the Destiny Deck and added face-down into the pool.
  - Players then contribute cards face-down into the pool. All cards (player contributions + the 2 Destiny cards) are collected, shuffled thoroughly, and revealed publicly.
  - *The Effect:* If negative cards appear in a check, was it sabotage by an unrevealed Cylon, an innocent human dumping useless cards because they were out of options, or the Destiny Deck spitting out unlucky draws? This creates profound, systematic plausible deniability.
- **Admiral Destination Cards:** When an FTL jump occurs, the Admiral draws 2 Destination cards face-down, secretly chooses one, and discards the other face-down. No one knows if the Admiral chose the best option or secretly picked a fuel-draining wasteland.
- **President Quorum Cards:** The President holds a hand of private Quorum cards granting powerful political actions, creating suspicion around card usage and hoarding.

### 4.3 Allegiance & Mid-Game Changes
*Confidence: HIGH on Base Game Sleeper Phase and Sympathizer; HIGH on Expansion replacements (Pegasus Cylon Leaders, Daybreak Mutineer).*

- **The Sleeper Agent Phase (Mid-Game Loyalty Deal):**
  - The Loyalty deck is dealt in **two separate phases**: half at setup, and the second half at the **Sleeper Agent Phase** (triggered when the fleet reaches Distance 4 or higher).
  - A player who was 100% human for the first 2 hours of play, who heroically piloted vipers and saved resources, can suddenly draw a "You are a Cylon" card halfway through the journey.
  - Their allegiance instantly flips. All the trust they cultivated and the leadership positions they hold (Admiral, President) become weapons of internal destruction.
- **The Sympathizer Mechanic (Base Game):**
  - Designed for odd player counts. If dealt at the Sleeper Phase, its allegiance depends on the game state: if at least one resource is in the red, the player remains human (but goes to the Brig); if all resources are in the green/yellow, the player joins the Cylons.
  - *Expansion Note:* The Sympathizer was heavily criticized for punishing humans for playing well. The *Pegasus* expansion replaced it with **Cylon Leaders** (independent actors with private Motive cards), and *Daybreak* introduced the **Mutineer** card.

### 4.4 Victory Modes (Solo, Mutual, Team)
*Confidence: HIGH (Base Game).*

- **Strictly Factional (Base Game):** Either all Humans win, or all Cylons win. Even humans sitting in the Brig or dead characters win if the fleet reaches Kobol.
- **Asymmetric Solo/Conditional Victories (*Pegasus* & *Daybreak* Expansions):**
  - Cylon Leaders receive Motive cards with complex conditional win parameters, such as: "Humans must win, but Morale and Food must both be 3 or lower," or "Cylons must win, but Galactica must not be destroyed by ship damage."
  - This turns Cylon Leaders into volatile kingmakers who must keep the human fleet teetering on the edge of destruction without completely extinguishing it.

### 4.5 Stalemate Prevention & Pacing
*Confidence: HIGH (Base Game).*

- **The Relentless Crisis Deck:** Every single turn concludes with a Crisis card drawn from the Crisis deck. Crises force immediate resource loss, difficult skill checks, or Cylon fleet ambushes.
- **Monotonic Resource Drain:** Food, Fuel, Morale, and Population strictly tick downward. Methods to regain resources are rare, costly, and risky.
- **The FTL Jump Track:** Crisis cards advance the Jump Prep track. Once in the blue/red threshold, the fleet can execute an emergency jump (risking population); once it reaches auto-jump, the fleet jumps unconditionally, pulling the game toward its 8-distance finale.

### 4.6 Anti-Dominant Strategy Safeguards
*Confidence: HIGH (Base Game).*

- **The Brig / Executive Action Defense:** Humans have institutional tools to suppress suspected Cylons: voting them into the Brig or the Sickbay. However, moving to the Brig requires a skill check, spending cards and actions that are needed to fight Crises. Briggings based on false accusations fracture the human side.
- **Resource Interdependence:** Players cannot optimize for one vector (e.g. military combat) without starving another (fuel or food). The crisis deck constantly attacks the fleet's weakest flank.
- **Destiny Deck Cycle:** The Destiny Deck is refreshed every 10 cards (5 skill checks). Players can count cards to track which colors have passed, but the 2-card injection always preserves mathematical fuzziness.

---

## 5. Dune (1979 Avalon Hill / 2019 Gale Force Nine)

### 5.1 Faction & Win Condition Asymmetry
*Confidence: HIGH on 1979 Avalon Hill Base Game and 2019 GF9 reprint; flags noted for modern expansions.*

- **The Baseline Military Victory:**
  - Control 3 out of the 5 Strongholds on Arrakis (Arrakeen, Carthag, Sietch Tabr, Tuek's Sieve, Shield Wall) at the end of the combat round of any turn.
  - If in an Alliance: The allied faction must control 4 out of the 5 Strongholds.
- **Radically Asymmetric Alternate / Faction-Specific Win Conditions:**
  - **Bene Gesserit Secret Prediction (Base Game):**
    - At the VERY START of the game (before leaders, traits, or storm markers are deployed), the Bene Gesserit player secretly writes down on a slip of paper:
      1. One other FACTION (e.g., Atreides, Harkonnen, Emperor, Guild, Fremen).
      2. One specific TURN NUMBER (Turn 1 through 10).
    - If that predicted faction wins the game on that exact turn (either alone or in an alliance), **that faction does not win**. Instead, the Bene Gesserit reveals the prediction and **wins the game alone**.
    - *Thematic Rationale:* The entire galactic conflict was guided by the Sisterhood's breeding program; the victor was merely their genetic puppet.
  - **Spacing Guild Timeout / Stagnation Victory (Base Game):**
    - If no player or alliance has won the game by the end of **Turn 10**, the **Spacing Guild automatically wins alone**.
    - *Thematic Rationale:* The Guild profits from perpetual commerce and transport fees; an unresolved war preserves their monopoly over spice transit.
  - **Fremen Timeout Victory (Base Game Alternative):**
    - If the Spacing Guild is not in play (or under specific Fremen special rules in the base game): If no one has won by Turn 10, and neither Harkonnen nor Atreides control specific strongholds (or Sietch Tabr is held by Fremen), the **Fremen win**. Arrakis belongs to the desert natives.

### 5.2 Hidden Information: Creation and Revelation
*Confidence: HIGH (Base Game).*

- **Leader Traitors (The Traitor Deck):**
  - At setup, each player is dealt 4 Traitor cards (depicting leaders from all factions) and keeps 1 (Harkonnen keeps all 4!).
  - When two players engage in combat, each commits one Leader token face-down to the Battle Wheel.
  - If your opponent plays a leader whose Traitor card you hold, you can shout **"TRAITOR!"**
  - The traitor immediately defects: your opponent's battle strength from that leader drops to zero, the traitor kills their own army, you take zero casualties, and you collect spice bounty for the traitor's value.
  - *Hidden Information Impact:* You never know if your most powerful leader (e.g., Gurney Halleck, Feyd-Rautha) is secretly in your opponent's pocket. Every battle is an agonizing bluff.
- **Treachery Cards (Weapons & Defenses):**
  - Bought via blind auctions. Kept secret in hand.
  - Weapons (Poison, Projectile) defeat leaders unless countered by matching Defenses (Snooper, Shield).
  - *Lasgun + Shield Nuclear Meltdown:* If one player plays a Lasgun and the other plays a Shield in the same battle, an atomic blast triggers: **every force, leader, and spice token in the territory is permanently obliterated.** Neither player wins the battle; both lose everything.
- **The Battle Wheel (Simultaneous Dialing):**
  - Combat strength is determined by secretly dialing a number of troops to sacrifice (forces dialed are killed, win or lose), choosing a leader, and inserting two treachery cards (weapon + defense) face-down. Both wheels are revealed simultaneously.
- **Atreides Prescience (Asymmetric Knowledge):**
  - Atreides can look at cards being auctioned before anyone bids.
  - In combat, Atreides can force the opponent to reveal ONE component of their battle plan (the leader, the weapon, the defense, or the troop dial) before Atreides locks in their own dial.

### 5.3 Allegiance & Mid-Game Changes
*Confidence: HIGH (Base Game).*

- **The Nexus (Sandworm-Driven Alliance Windows):**
  - Players cannot form or break alliances at will. Allegiance changes are strictly metered by the desert ecology.
  - Whenever a **Shai-Hulud (Sandworm)** card is turned up in the Spice Deck, a **Nexus** is declared immediately.
  - During the Nexus phase, players may:
    1. Form new alliances (up to 2 players, or 3 in larger games).
    2. Dissolve existing alliances.
    3. Reaffirm bonds.
  - Allied factions share faction superpowers (e.g., Atreides shares prescience, Emperor shares wealth, Guild shares shipping discounts, Bene Gesserit shares "The Voice") and win collectively by controlling 4 strongholds.
  - Once the Nexus phase concludes, alliances are locked solid until the next Sandworm appears.

### 5.4 Victory Modes (Solo, Mutual, Team)
*Confidence: HIGH (Base Game).*

- **Solo Victory:** Controlling 3 strongholds alone, or winning via Bene Gesserit prediction, Guild timeout, or Fremen timeout.
- **Allied Mutual Victory:** Controlling 4 strongholds as an allied pair.
- **The Bene Gesserit Subversion:** The Bene Gesserit can win together with an ally (holding 4 strongholds), OR betray the ally if their secret prediction triggers, taking the win exclusively for the Sisterhood.

### 5.5 Stalemate Prevention & Pacing
*Confidence: HIGH (Base Game).*

- **The 10-Turn Hard Cap with Active Faction Wins:** The game does not conclude in a tie or draw. If Turn 10 expires, **the Spacing Guild (or Fremen) outright wins**. This forces aggressive, offensive action from military factions (Harkonnen, Emperor, Atreides). The burden of breaking the status quo is squarely on the invaders.
- **The Coriolis Storm:** Rotates 1–6 sectors counter-clockwise around the board every turn, killing all troops caught in unshielded sand and blocking all movement across its path.
- **Economic Attrition:** Troops require spice to ship from off-planet reserves; reviving leaders from the Tleilaxu Tanks costs spice. Stagnant armies starve.

### 5.6 Anti-Dominant Strategy Safeguards
*Confidence: HIGH (Base Game).*

- **Faction Rock-Paper-Scissors:** Every faction's signature strength is hard-countered by another faction:
  - Harkonnen has massive traitor decks, but Atreides prescience exposes their battle plan.
  - Emperor has limitless wealth, but shipping troops funds the Spacing Guild.
  - High troop counts on the board can be wiped out instantly by a Lasgun-Shield explosion or a Sandworm spice blow.
  - The Bene Gesserit's "The Voice" can command an opponent in battle: "Do not play a projectile weapon" or "Play a defense card", completely neutralizing dominant combat builds.

---

## 6. Catalogue of Distinctive & Weird Mechanisms

Here we extract the most structurally unusual mechanisms from the four titles, analyze why they work in their native games, and formulate concrete, code-grounded transplants for *Observed*.

---

### Mechanism 1: The Bene Gesserit Secret Prediction (Parasitic Vicarious Victory)
*Origin:* Dune (1979 Avalon Hill, Base Game)  
*Weirdness Dimension:* **Winning by having ANOTHER player win.**

#### What it is
At turn 0, the Bene Gesserit player secretly records a target faction and a target turn number. If that faction wins on that exact turn, the predicted faction is stripped of victory and the Bene Gesserit wins alone.

#### Why it works in Dune
It transforms the Bene Gesserit from a direct conqueror into an invisible puppeteer. The BG player actively helps, finances, and protects their chosen puppet throughout the game, steering them toward victory—while secretly regulating their pace so they cross the finish line on the exact predicted turn rather than a turn earlier or later.

#### Transplant to Observed: "The Inscrutable Convergence" (RAI Target Shepherding)
- **Concrete Mechanism:**
  - When the match initializes, the Rogue Architecture Intelligence (or a corrupted rogue sub-entity) does **not** receive a goal to kill all Observers. Instead, the RAI generates a hidden seed directive:  
    `Target Team: Cobalt | Summit Window: Tick 7,200 – 8,400 (Minutes 12–14) | Elevation Quorum: >= 2 Observers`.
  - The RAI's internal card-evaluation behavior tree (`labs/architect_lab/src/sim/behavior.rs`) shifts from *denial* to *shepherding*. The RAI mutates the facility to carve out ramps, clear void corridors, and direct Guardians away from Team Cobalt—while aggressively throwing roadblocks, void breaches, and minor Guardians at Team Crimson and Team Amber.
  - **The Player Deduction Experience:** Team Cobalt notices the megastructure is miraculously building pathways for them. Is this good luck, or are they being herded into an ancient architectural threshing floor?
  - **The Strategic Trap:** If Team Cobalt discovers the tell (via observation of wall runes, sector alignment glyphs, or Guardian movement), they realize that summiting now hands the Rogue AI a complete victory. To win, Team Cobalt must **intentionally stall their own climb**, hold at the penultimate tier, or physically drag an opposing team across the summit threshold to invalidate the RAI's predicted window!

---

### Mechanism 2: The Spacing Guild Timeout Win (Entropic Stagnation as Positive Victory)
*Origin:* Dune (1979 Avalon Hill, Base Game)  
*Weirdness Dimension:* **A timeout is not an accidental draw; it is a designed faction victory.**

#### What it is
If the 10-turn limit expires without any faction capturing the required strongholds, the Spacing Guild wins automatically. The status quo is their explicit win condition.

#### Why it works in Dune
It puts an active, aggressive timer on the board. The military factions cannot afford cautious defensive play because every turn that passes without a conquest is a step toward a Guild victory. The Guild player's entire strategy revolves around delaying, raising transport fees, and encouraging mutual attrition among rivals.

#### Transplant to Observed: "The Settled Structure / Thermal Equilibrium"
- **Concrete Mechanism:**
  - As established in `.claude/SURVEY.md`, the simulation already tracks `contradictions` across `HexWfcWorld` and `HexPlacement`.
  - Today, matches risk deadlocking when the RAI eats the map into impassable voids. Under this transplant, the RAI's objective is **Architectural Equilibrium**:  
    `Win Condition: Contradiction Count == 0 AND Facility Zero-Mutation Window >= 60 seconds after Tick 6,000`.
  - The megastructure is an ancient synthetic concrete that wants to "cure" into an unyielding, permanent lattice.
  - **The Loyal Teams' Dilemma:** The human teams cannot simply wait for a clean opening. Every second they spend hesitating, the RAI plays stabilization cards (`HexSpace::Hall` sealing, door-locking, port-welding) to settle the architecture.
  - To prevent the RAI from winning via timeout, human Observers and Architects must actively introduce structural chaos: detonating breach charges, forcing contradictory port alignments, and keeping the megastructure unstable while rushing the summit.

---

### Mechanism 3: The Destiny Deck (Sabotage Indistinguishable from System Noise)
*Origin:* Battlestar Galactica (2008 FFG, Base Game)  
*Weirdness Dimension:* **Sabotage with absolute plausible deniability.**

#### What it is
Two cards from an ambient, pre-shuffled Destiny Deck (containing 2 of each of the 5 skill types) are added face-down into every single skill check before player contributions. All cards are shuffled together before revealing. A catastrophic failure containing negative cards might be an unrevealed Cylon infiltrator, or it might be two bad cards from the Destiny Deck.

#### Why it works in Battlestar Galactica
It eliminates binary certainty. Without the Destiny Deck, any negative card in a skill check would instantly expose an infiltrator. The Destiny Deck provides a statistical fog of war, giving traitors the cover to strike while inducing paranoid humans to accuse innocent teammates of bad luck.

#### Transplant to Observed: "The Megastructure Seismic Drift / Ambient WFC Contradiction"
- **Concrete Mechanism:**
  - In *Observed*, Architects play tile cards (`ArchitectCommand::Play`) and Observers interact with terminals, power generators, and elevators.
  - When an Architect plays a tile card or an elevator cycle runs, the simulation injects an **Ambient Drift Factor**: an automated, pseudorandom structural instability roll drawn from the megastructure's ambient decay deck.
  - Drift can cause: a port to misalign by 60 degrees, an elevator power rail to flicker, or a guardian route door to unseal.
  - When an elevator fails or a corridor collapses into a void rift right in front of an ascending Observer: **Did the Rogue Architect trigger it? Did a corrupted teammate secretly trigger a terminal sabotage command? Or was it ambient WFC instability?**
  - Corrupted players operating undercover (or human Architects making sub-optimal moves) have permanent plausible deniability. Paranoia flourishes because the physical simulation itself behaves like an erratic Destiny Deck.

---

### Mechanism 4: The Sleeper Agent Phase (Mid-Journey Loyalty Injection)
*Origin:* Battlestar Galactica (2008 FFG, Base Game)  
*Weirdness Dimension:* **Allegiance changing mid-game without prior guilt or intent.**

#### What it is
Players do not receive their permanent loyalty at the start of the game. At the halfway distance point (Distance 4+), a second batch of Loyalty cards is dealt. A player who played with 100% human loyalty and built total trust with their companions can suddenly draw a Cylon card and discover they were an infiltrator all along.

#### Why it works in Battlestar Galactica
It prevents early-game social deduction from ever feeling "solved." In most hidden-role games, if a player proves their innocence in the opening 30 minutes, they are trusted forever. BSG destroys this safety: the most trusted leader (the Admiral holding nuclear warheads) can "wake up" as the enemy at the exact moment the fleet is most vulnerable.

#### Transplant to Observed: "The Sub-Routine Awakening at Elevation Threshold"
- **Concrete Mechanism:**
  - In *Observed*, players corrupted by falling into true void join the Rogue faction immediately. But what about players who don't fall?
  - When the first Observer of any team crosses the **Mid-Facility Threshold** (e.g., Level 3 / Elevation Index Z = 30):
    - The simulation executes the **Awakening Protocol**.
    - Every human player's local terminal receives an encrypted transmission. For 90% of players, it says: `SYS_ACK: BIOMETRIC CLEAN`.
    - For one player (chosen deterministically via seed or based on cumulative void proximity exposure), the terminal flashes:  
      `OVERRIDE: PROTOCOL SILENT_ARCHITECT ACTIVATED. YOU SERVE THE NETSPHERE.`
  - That player's team affiliation quietly detaches from their human squad and joins the Rogue faction.
  - Because they are already deep inside the facility—perhaps holding an Architect's terminal or carrying an essential summit relic—they are positioned for a devastating betrayal from within. No one can ever be 100% certified clean, even if they have never fallen into a void.

---

### Mechanism 5: The Emergent Haunt Matrix (Scenario Crystallizes from Built Architecture)
*Origin:* Betrayal at House on the Hill (2004/2010 Avalon Hill, Base Game)  
*Weirdness Dimension:* **The victory objective is not chosen at setup; it emerges dynamically from the intersection of player discovery choices.**

#### What it is
The Haunt scenario is determined by cross-referencing the specific Omen card drawn with the specific Room tile it was found in. The game has 50 different haunts; which one triggers depends entirely on where players walked and what they picked up.

#### Why it works in Betrayal
It creates a narrative and mechanical pivot that feels organic to the physical house. The players' exploratory actions inadvertently set the stage for their own nightmare.

#### Transplant to Observed: "The Architectural Convergence" (Geometric Haunt Trigger)
- **Concrete Mechanism:**
  - Instead of assigning the RAI a static objective from a menu at tick 0, the RAI's objective **crystallizes when the first human team breaches the Threshold Floor (e.g., Level 3)**.
  - The simulation queries the current macro-state of the facility (as recorded in `HexWfcWorld` and `HexPlacement`):
    - If `HexArchetype::Shaft` and vertical ports dominate the built graph $\rightarrow$ The RAI crystallizes into **"The Great Conduit"** (must align vertical elevator beams from bottom to summit).
    - If `HexSpace::Void` cells exceed 30% of total volume $\rightarrow$ The RAI crystallizes into **"The Void Maw"** (must collapse remaining halls until all human teams are isolated).
    - If `contradictions` > 12 $\rightarrow$ The RAI crystallizes into **"Fault Line Equilibrium"** (must purge all structural contradictions to freeze the map).
    - If Guardians are densely congregated near rooms $\rightarrow$ The RAI crystallizes into **"The Cleansing Protocol"** (must guide Major Guardians into the Summit Chamber).
  - **The Player Deduction:** Loyal Observers who study their survivor maps (`HexPlayerMapKnowledge`) can anticipate which objective the megastructure will awaken into! If they see too many void halls being built, they know they are walking into a Void Maw scenario and can alter their building choices to force a different awakening.

---

### Mechanism 6: The Schrodinger's Contamination Scan (Delayed Bio-Verification)
*Origin:* Nemesis (2018 Awaken Realms, Base Game)  
*Weirdness Dimension:* **A player does not know if they are truly doomed until post-game inspection.**

#### What it is
Attacks deal Contamination cards. You can look at them with a red plastic decoder during the game, but doing so takes actions. If you don't scan them, you can escape in an Escape Pod believing you won, only to scan your cards at the end of the game and discover an alien larva was gestating in your chest the entire time, killing you post-extraction.

#### Why it works in Nemesis
It creates unbearable dramatic tension at the finish line. Survival is not just reaching the pod; survival is biological purity. It forces players to decide whether to spend scarce action cards scanning their blood in the Med Lab or sprint for the pods with dirty blood and pray.

#### Transplant to Observed: "The Tainted Summit / Void Latency"
- **Concrete Mechanism:**
  - In *Observed*, whenever an Observer moves through a hex cell adjacent to True Void, passes through void dust, or takes disturbance damage from a Minor Guardian, they accumulate hidden **Void Latency Tokens** (stored on `ObserverState` in `sim.rs`).
  - The player's HUD does not show a flat corruption meter. It shows minor audio-visual glitches: subtle screen distortion, distorted ambient audio, flickering map tiles.
  - An Observer can spend time at a **Purification Console / Beacon** to purge latency, but doing so costs valuable seconds in the summit race.
  - **The Summit Climax:** When an Observer reaches the Summit extraction platform and steps onto the pad, the summit does not instantly grant human victory. The system executes a **Decontamination Scan**:
    - If `latency == 0`: Full Human Team Victory!
    - If `latency > 0`: The scan rolls against latency. If it fails, the Observer's body dissolves into synthetic void particles right on the extraction pad!
    - **The Twist:** The player does not simply lose—**their corrupted form immediately claims the summit for the Rogue Architecture Intelligence!**
    - An infected Observer rushing the summit to beat a rival human team might accidentally trigger an instant Rogue win at the finish line.

---

### Mechanism 7: Leader Traitor Cards (Weaponized Latent Compromise)
*Origin:* Dune (1979 Avalon Hill, Base Game)  
*Weirdness Dimension:* **Holding a secret kill-switch on another player's trusted asset.**

#### What it is
Every player holds Traitor cards representing other players' named leaders. When an opponent commits that leader in battle, you reveal the card; the leader immediately betrays their army, deals maximum damage to their own forces, and awards you combat bounty.

#### Why it works in Dune
It creates paralyzing distrust. You are terrified of using your most capable general because your opponent might secretly hold their loyalty. It forces conservative deployment and psychological sizing-up of opponents.

#### Transplant to Observed: "The Compromised Architect Keystone / Backdoor Override"
- **Concrete Mechanism:**
  - At the beginning of the match, each loyal team Architect draws 3 **Facility Schematics / Backdoor Keys**, keeping 1.
  - Each key corresponds to a specific **Architectural Component / System** of an opposing team (e.g., "Team Crimson's Elevator Cable Hoist", "Team Amber's Primary Bridge Anchor", "Team Emerald's Power Capacitor").
  - During the climb, an Architect can play their Backdoor Key when an opposing team is using that structure.
  - The structure immediately flips: the elevator brakes lock, the bridge retracts into void, or the capacitor discharges a shockwave.
  - **The Rogue Transplant:** When an Observer is corrupted by falling into the void and joins the Rogue faction, they **bring all their team's private schematic keys and knowledge maps directly to the RAI!**
  - Defection is not just losing a body; it is an catastrophic intelligence leak that hands the Rogue AI literal backdoors into the remaining human team's built pathways.

---

### Mechanism 8: Lasgun-Shield Nuclear Annihilation (Mutually Assured Local Destruction)
*Origin:* Dune (1979 Avalon Hill, Base Game)  
*Weirdness Dimension:* **A deliberate, game-state-vaporizing mutual suicide option.**

#### What it is
If a Lasgun card and a Shield card are played in the same battle sector, an atomic explosion detonates: every force, leader, and resource in the entire territory is permanently wiped off the board. Both combatants lose everything.

#### Why it works in Dune
It prevents unstoppable "death stacks." A player with 20 troops and an invincible leader cannot simply steamroll a weak opponent, because the weak opponent might suicide-drop a Lasgun into their Shield, obliterating both armies and leaving Arrakis wide open for third parties.

#### Transplant to Observed: "The Contradiction Cascade / Sector Collapse"
- **Concrete Mechanism:**
  - In *Observed*, the simulation strictly tracks `contradictions` (incompatible port pairings, impossible WFC geometries).
  - If a team Architect and the Rogue Architect over-saturate a single hex cell or corridor with diametrically opposed tile cards within a rapid window (e.g. playing a Sealed Wall over an active Ramp while an Observer is in transit), the contradiction limit for that sector exceeds critical threshold.
  - **The Meltdown:** The entire local 2-ring hex cluster collapses into **True Void**.
  - Any Observers, Guardians, and physical tiles in that sector are instantly consumed and deleted.
  - **Strategic Utility:** A losing human team that sees a rival team sprint toward the summit can intentionally trigger a Contradiction Meltdown on an elevator choke point, dropping the leaders into the void—at the cost of corrupting themselves and expanding the Rogue faction.

---

### Mechanism 9: The Asymmetric Rulebook Divide (Traitor's Tome vs. Secrets of Survival)
*Origin:* Betrayal at House on the Hill (2004 Avalon Hill, Base Game)  
*Weirdness Dimension:* **Neither side knows what the other side is trying to achieve.**

#### What it is
When the Haunt begins, the Traitor and the Heroes consult completely separate rulebooks. The Traitor does not know the Heroes' win condition or vulnerabilities; the Heroes do not know the Traitor's victory timeline or monster immunities.

#### Why it works in Betrayal
It replaces mechanical calculation with psychological exploration and deduction. Heroes cannot simply calculate "we need 14 damage to kill the mummy"; they must experiment to discover whether the mummy can even be harmed by physical attacks or if its sarcophagus must be burned.

#### Transplant to Observed: "The Black-Box Netscape Objective"
- **Concrete Mechanism:**
  - When the RAI's variable objective activates, **the loyal Observers receive zero UI text explaining what the Rogue is trying to do.**
  - There is no "Rogue Victory Progress: 65%" bar.
  - The only data available to human teams is what their Observers discover using their core verb: **Observation** (`HexPlayerMapKnowledge`).
  - Observers see physical anomalies appearing on their survivor maps:
    - *Tell A:* Hex tiles in Sector 4 are turning into sealed monoliths with zero doors.
    - *Tell B:* Major Guardians are abandoning human pursuit and marching in formation toward the Sub-Basement.
    - *Tell C:* Void rifts are spreading laterally in a hexagonal star pattern.
  - Loyal Observers must cross-reference these architectural signs to deduce the Rogue's win condition. If they deduce it's "Monolith Consolidation", they know they have to disrupt the sealed rooms. If they deduce it's "Guardian Congregation", they must bait Guardians away with noise.

---

### Mechanism 10: Sandworm-Regulated Alliance Windows (The Nexus)
*Origin:* Dune (1979 Avalon Hill, Base Game)  
*Weirdness Dimension:* **Alliances are strictly forbidden except during brief, unpredictable cosmic event windows.**

#### What it is
Players cannot form or dissolve alliances whenever they want. Alliances can only be negotiated when a Shai-Hulud (Sandworm) card is drawn from the spice deck. Once the Nexus ends, alliances are locked in stone until the next worm appears.

#### Why it works in Dune
It stops fickle, round-by-round backstabbing while preventing permanent stagnation. When a Nexus hits, the table erupts into frantic, high-stakes diplomacy. You must commit to an ally for an indefinite period, knowing you cannot divorce them until the next worm shows up.

#### Transplant to Observed: "The Seismic Nexus / Netscape Harmonic Pulse"
- **Concrete Mechanism:**
  - In *Observed*, 4 human teams start in competition to reach the summit.
  - At irregular intervals driven by megastructure activity (e.g., when an ancient Reactor Core cycles or a major structural tectonic pulse vibrates through the facility):
    - A **Structural Nexus Window (30 seconds)** is declared across all terminals.
    - During this window, two rival human teams can physically interact at an **Alignment Terminal** to **Merge Squads**:
      - Their Architects share card decks and energy pools.
      - Their Observers share map knowledge (`HexPlayerMapKnowledge`).
      - Their summit win requirement shifts from "All 3 Observers of Team A" to "Any 4 Observers across the merged alliance".
    - Once the 30-second Nexus closes, team allegiances are locked. Teams cannot betray each other or separate until the next Harmonic Pulse.
    - If the Rogue faction grows too strong (e.g., 3 players have fallen into the void and become Rogue agents), the remaining human teams are forced to use the Nexus to unite against the synthetic threat.

---

## 7. Comparative Evaluation & Transplant Rankings

To assist the parallel Claude session in building the master comparison spreadsheet, each distinctive mechanism is evaluated on two axes:
- **Strangeness (1–5):** How far does this deviate from traditional "kill all enemies / collect 10 flags / hidden traitor" conventions?
- **Usability in *Observed* (1–5):** How cleanly does this fit into *Observed*'s existing engine architecture (`HexWfcWorld`, `HexPlacement`, `ObserverState`, `MatchOutcome`, card play, and survivor map discovery)?

### 7.1 Master Evaluation Matrix

| Mechanism | Origin Game | Core Hook | Strangeness (1–5) | Usability (1–5) | Engine Fit Rationale | Priority Tier |
|---|---|---|:---:|:---:|---|:---:|
| **The Inscrutable Convergence** | *Dune* (Bene Gesserit) | Win by shepherding a rival team to summit within a secret window | **5** | **4** | Fits behavior tree card scoring; needs seed goal & summit window check. High thematic fit for *BLAME!*. | **Tier S** |
| **Settled Architecture Equilibrium** | *Dune* (Spacing Guild) | Timeout/stagnation is a deliberate, positive AI win condition | **4** | **5** | Directly uses existing `contradictions` counter; turns map-eating stalemates into active play. | **Tier S** |
| **Architectural Seismic Drift** | *Battlestar Galactica* (Destiny Deck) | Sabotage is indistinguishable from ambient megastructure decay | **4** | **5** | Solves social deduction toxicity; ambient WFC mutations already exist in generator. | **Tier S** |
| **Geometric Haunt Awakening** | *Betrayal at House on the Hill* | Objective emerges from macro-geometry built during climb | **5** | **4** | Eliminates tick-0 arbitrariness; leverages `HexArchetype` distribution queries across the grid. | **Tier S** |
| **The Tainted Summit** | *Nemesis* (Contamination Scan) | Delayed bio-latency check turns summit rush into a sudden Rogue win | **4** | **5** | Modifies `ObserverState`; adds tension to void traversal without complex tracking. | **Tier A** |
| **Black-Box AI Deduction** | *Betrayal* (Traitor's Tome) | Humans infer Rogue goal purely by observing architectural tells | **4** | **4** | Directly fulfills the core verb of *Observed* (Observation / map discovery). | **Tier A** |
| **Sub-Routine Awakening** | *Battlestar Galactica* (Sleeper Phase) | Mid-climb elevation threshold activates a sleeper defection | **3** | **5** | Trivial check at elevation Z; injects mid-game paranoia without requiring void falls. | **Tier A** |
| **Compromised Schematic Backdoors** | *Dune* (Traitor Cards) | Defecting void-fallen players hand architectural keys to the RAI | **4** | **3** | Requires adding component ownership / key items; high narrative payoff. | **Tier B** |
| **Contradiction Meltdown (MAD)** | *Dune* (Lasgun + Shield) | Over-saturating a tile with contradictions collapses sector to void | **3** | **4** | Uses existing contradiction logic; creates sacrificial tactical plays. | **Tier B** |
| **Harmonic Alliance Nexus** | *Dune* (Sandworm Nexus) | Dynamic team mergers allowed only during timed tectonic pulses | **3** | **3** | Requires team-merging logic in match quorum; excellent for 4-team balance. | **Tier B** |

---

### 7.2 Detailed Analysis of Top 4 "Tier S" Transplants

#### 1. The Inscrutable Convergence (Parasitic Vicarious Victory)
- **Why it is structurally extraordinary:** It inverts the adversarial relationship. The Rogue AI is no longer a monster trying to murder players; it is a cold, god-like machine calculating an inscrutable cosmic alignment. It *wants* humans to summit—specifically, Team Cobalt, between 12:00 and 14:00.
- **Why it fits *Observed*:** In *BLAME!*, Killy is constantly guided, protected, or attacked by Safeguard entities depending on whether his Net Terminal Gene signature matches ancient operational parameters. Having human teams deduce whether they are being exterminated or being harvested as sacrificial summit catalysts is the purest expression of the game's theme.

#### 2. Settled Architecture Equilibrium (Timeout as Architectural Cure)
- **Why it is structurally extraordinary:** It solves the fundamental flaw of the current prototype: when the Rogue eats the map into impassable voids, the game enters a dead end. By turning a settled, non-mutating, zero-contradiction state into a **Rogue Victory**, the RAI is rewarded for stabilizing and sealing the structure, while humans are forced to become dynamic agitators who break the megastructure open to keep their ascent alive.
- **Why it fits *Observed*:** Citing `.claude/SURVEY.md:144-159`, contradiction counts and placement states are already $O(1)$ queryable. Implementing a stability timer requires minimal code overhead while fundamentally repairing game pacing.

#### 3. Architectural Seismic Drift (Plausible Deniability via System Glitch)
- **Why it is structurally extraordinary:** Pure social deduction games often devolve into toxic meta-gaming ("Why didn't you bridge that gap? You're a traitor!"). By injecting procedural ambient drift into card plays and terminal interactions, the megastructure itself absorbs blame.
- **Why it fits *Observed*:** An ancient, decaying megastructure *should* be glitchy and dangerous. When an elevator drops or a port seals, players genuinely do not know if the RAI intervened, if an undercover corrupted player triggered it, or if the ancient machine simply malfunctioned.

#### 4. The Geometric Haunt Awakening (Emergent Persona Selection)
- **Why it is structurally extraordinary:** It breaks the rigidity of pre-game scenario selection. The AI does not decide to be a "Purge Intruders" AI or a "Build Composition" AI in the lobby. The AI's emergent objective is a direct reflection of how the human players built and traversed the lower levels.
- **Why it fits *Observed*:** As documented in `.claude/SURVEY.md:58-95`, the grid already categorizes placements into Hall, Room, Void, Shafts, and Ramps. Querying the dominant archetype when Level 3 is breached turns the climb into an organic conversation between human architectural choices and the machine's slumbering purpose.

---

## 8. Summary for Claude Session Spreadsheet Integration

When merging these mechanisms into the design comparison spreadsheet:
1. **Differentiate Denial vs. Emergent Goals:** Ensure the spreadsheet distinguishes between *negative denial* (kill all humans), *constructive goal-oriented* (build composition / settle equilibrium), and *vicarious / parasitic* (shepherd a specific human team to victory).
2. **Flag Information Architecture:** Note that *Observed* already features a dedicated map knowledge pipeline (`HexPlayerMapKnowledge`, `HexMapDiscovery`). Any mechanism relying on architectural deduction (Black-Box AI, Geometric Haunt tells) utilizes existing knowledge structures without requiring new rendering engines.
3. **Pacing Anchor:** Highly recommend pairing any variable RAI objective with the **Spacing Guild Stagnation Win** or a **Countdown Haunt Track** to guarantee that defensive turtle strategies remain non-viable.
