# Curiosities

Rare, ordinary places arranged slightly wrong: a reason to stop and wonder, not a
signal or an objective. From the 2026-10-09 solo playtest, which asked for things that
make a player think "I wonder why this is here?". Chosen direction: authored rooms with
real collision, in a mundane-but-wrong tone.

## The Backrooms waiting room (`back_waiting`)

A four-way Third Light junction (`forge::back::waiting`), drawn at weight 1 against
the usual 3, with a low-clearance edition that keeps the same rarity:

- three moulded chairs face the wall, an arm's length from it;
- across the corner, a door with no handle stands flush on a wall with nothing behind it;
- a water cooler waits in the corner, and a coat stand holds no coats.

It stands open, without the field's four columns, so its 39 hulls stay under the
corpus's 40-hull ratchet. Everything sits against the two walled faces. Its route
runs only along its four doors, and every door pair is walked by the controller in
`every_door_pair_clears_columns_baffle_and_low_ceiling`.

| Facing the chairs (facility lighting) | Facing the door |
| --- | --- |
| ![](back_waiting_chairs.png) | ![](back_waiting_door.png) |

![Plan, elevations and axonometric](back_waiting_cad.png)

How often: across the 24 survey seeds on the production facility, 12 matches have one
(0-2 each: `1,0,0,0,0,2,1,0,0,0,0,2,1,0,0,1,1,1,1,1,1,1,0,0`). Run
`how_often_the_waiting_room_appears` (ignored) in `observed_match` to measure again.
It appears only on the Backrooms floor, so a player passes one in about half of matches,
if their route takes them through it.
