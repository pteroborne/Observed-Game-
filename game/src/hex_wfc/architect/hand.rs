//! The hand, held: cards fanned in a shallow arc and overlapping as a hand of cards is
//! held, each one a board-game card, and moving like one.
//!
//! The 2026-10-14 playtest asked for "another AAA art pass on the cards themselves and the
//! animations used when selecting and playing them". The desk's cards were flat panels
//! that changed border colour when picked up and jumped ten pixels. Now:
//!
//! - **The frame** is the card's district's colour, the light its floors are lit by, so a
//!   hand of mixed districts reads as one at a glance; picked up, it is amber and breathes.
//! - **The road glyph** beside its number is the tile's shape as the board draws it
//!   (`paths`): a road from the centre out through each doorway, seen at the board's
//!   pitch as the tile beside it is, and turned with the card. The tile itself spins into
//!   each new turn (`cards::spin`).
//! - **The fan**: each card is tilted a little and set a little lower the further it is
//!   from the middle. Pointed at, a card straightens and rises; picked up, it rises
//!   further and stands over its neighbours.
//! - **Dealt cards** rise into place from below with a small overshoot, one after another
//!   when the hand is dealt whole; so does the card that replaces one played or
//!   discarded. A play the rules refuse shakes the card picked up.
//!
//! The motion is all eased toward a target each frame, so nothing snaps.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use observed_hex::{HexCoord, HexFace, HexGridSize, hex_origin};
use observed_match::ascent::session::Refusal;
use observed_match::ascent::sim::{Card, CardId, CardKind};
use observed_style::architect::{Role, color};

use super::ArchitectDesk;
use super::desk::Slot;
use crate::hex_wfc::sim::HexWfcRuntime;

/// Degrees between neighbouring cards' tilts, and how far each card from the middle sits
/// below it, in pixels, by the square of its place.
const FAN_DEGREES: f32 = 2.4;
const ARC: f32 = 2.0;
/// How far a card rises when pointed at, and when picked up, in pixels; and how much it
/// grows.
/// A card rests mostly below the window's edge (`desk::PEEK`): pointed at, it rises whole.
const HOVER_LIFT: f32 = super::desk::CARD.y - super::desk::PEEK + 8.0;
const SELECTED_LIFT: f32 = super::desk::CARD.y - super::desk::PEEK + 22.0;
const HOVER_SCALE: f32 = 1.035;
const SELECTED_SCALE: f32 = 1.07;
/// How fast a card settles toward where it should be: the share of the way covered per
/// second, as an exponential rate.
const SETTLE: f32 = 16.0;
/// How long a dealt card takes to rise into place, how far below it starts, and how long
/// a whole hand's cards wait one after another.
const DEAL_SECONDS: f32 = 0.34;
const DEAL_DROP: f32 = 110.0;
const DEAL_STAGGER: f32 = 0.07;
/// How long a refused card shakes, and how far.
const SHAKE_SECONDS: f32 = 0.36;
const SHAKE_PX: f32 = 9.0;
/// How long a picked-up card's tile takes to spin into a new turn (`cards::spin`).
pub(super) const SPIN_SECONDS: f32 = 0.2;
/// The glyph image's side, in pixels: twice what it is shown at.
const GLYPH: u32 = 56;

/// Where a card in hand is, and what it last showed.
#[derive(Component, Default)]
pub(super) struct CardMotion {
    lift: f32,
    scale: f32,
    tilt: f32,
    /// The card it shows, to tell a new one dealt into its place.
    card: Option<CardId>,
    /// When the card was dealt, in app seconds.
    dealt_at: Option<f32>,
    /// When the card picked up last shook.
    shaken_at: Option<f32>,
    /// The rules' last refusal this card has seen, so each refusal shakes it once.
    refusal: Option<Refusal>,
}

/// A card's road glyph, by its place in the hand.
#[derive(Component)]
pub(super) struct CardGlyph(pub(super) usize);

/// A card's fit badge, by its place in the hand: green where the card fits this floor.
#[derive(Component)]
pub(super) struct CardPill(pub(super) usize);

/// The road glyph of every door mask drawn so far.
#[derive(Resource, Default)]
pub(super) struct Glyphs {
    images: HashMap<u8, Handle<Image>>,
}

/// How a card in the hand at `index` of `count` is fanned: its tilt in degrees, clockwise,
/// and how far below the middle card it sits, in pixels.
#[must_use]
pub(super) fn fan(index: usize, count: usize) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let from_middle = index as f32 - (count.max(1) as f32 - 1.0) / 2.0;
    (from_middle * FAN_DEGREES, ARC * from_middle * from_middle)
}

/// Eased out with an overshoot, `t` from 0 to 1: past 1 a little, and back.
#[must_use]
pub(super) fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// A shake's sideways offset, `t` seconds in: quick, and dying away.
#[must_use]
pub(super) fn shake(t: f32) -> f32 {
    if !(0.0..SHAKE_SECONDS).contains(&t) {
        return 0.0;
    }
    let decay = 1.0 - t / SHAKE_SECONDS;
    (t * 52.0).sin() * SHAKE_PX * decay * decay
}

/// `current` moved toward `target` over `dt` seconds, at the settling rate.
#[must_use]
pub(super) fn settle(current: f32, target: f32, dt: f32) -> f32 {
    current + (target - current) * (1.0 - (-SETTLE * dt).exp())
}

/// The colour a card of `card`'s district is framed in: the light its floors are lit by,
/// toned down to sit in the desk's dark palette.
#[must_use]
pub(super) fn accent(card: Card) -> Color {
    let lit = card.district.map_or(color(Role::Border), |district| {
        observed_style::district(observed_style::district_for_architecture(
            district.register(),
        ))
        .light_color
    });
    blend(color(Role::Border), lit, 0.55)
}

fn blend(from: Color, to: Color, share: f32) -> Color {
    let (a, b) = (from.to_srgba(), to.to_srgba());
    Color::srgb(
        a.red + (b.red - a.red) * share,
        a.green + (b.green - a.green) * share,
        a.blue + (b.blue - a.blue) * share,
    )
}

/// Each lateral face's outward direction in plan, unit length, east first.
fn plan_faces() -> [Vec2; 6] {
    let grid = HexGridSize {
        cols: 4,
        rows: 4,
        levels: 1,
    };
    let centre = HexCoord {
        q: 2,
        r: 2,
        level: 0,
    };
    let at = hex_origin(centre);
    HexFace::LATERAL.map(|face| {
        let next = hex_origin(grid.neighbor(centre, face).expect("inside the grid"));
        Vec2::new(next[0] - at[0], next[2] - at[2]).normalize()
    })
}

/// A plan direction as the cards' and the board's camera sees it (`pick::rotation`), at
/// its isometric pitch: x right, y down, foreshortened as the tile beside the glyph is.
#[must_use]
fn on_screen(plan: Vec2) -> Vec2 {
    let rotation = super::pick::rotation();
    let (right, up) = (rotation * Vec3::X, rotation * Vec3::Y);
    let v = Vec3::new(plan.x, 0.0, plan.y);
    Vec2::new(v.dot(right), -v.dot(up))
}

/// The glyph's outline corners and each doorway's road mouth, on screen in glyph pixels,
/// about the glyph's centre: a hexagon of the tile's shape, seen as the tile is.
#[must_use]
pub(super) fn glyph_geometry() -> ([Vec2; 6], [Vec2; 6]) {
    let faces = plan_faces();
    let half_turn = (std::f32::consts::PI / 6.0).cos();
    let corners_plan: [Vec2; 6] =
        std::array::from_fn(|face| (faces[face] + faces[(face + 1) % 6]).normalize() / half_turn);
    let corners = corners_plan.map(on_screen);
    let extent = corners.iter().fold(0.0_f32, |most, corner| {
        most.max(corner.x.abs()).max(corner.y.abs())
    });
    #[allow(clippy::cast_precision_loss)]
    let scale = GLYPH as f32 * 0.46 / extent;
    (
        corners.map(|corner| corner * scale),
        faces.map(|face| on_screen(face) * scale),
    )
}

/// The glyph of `doors`: the tile's hexagon in outline, and a road from its centre out
/// through each doorway, as `paths` draws them on the board, seen as the card's tile is.
/// Straight RGBA bytes, `GLYPH` square.
#[must_use]
pub(super) fn glyph_pixels(doors: u8) -> Vec<u8> {
    let (corners, mouths) = glyph_geometry();
    #[allow(clippy::cast_precision_loss)]
    let size = GLYPH as f32;
    let centre = Vec2::splat(size / 2.0);
    let road = color(Role::Observer).to_srgba();
    let rim = color(Role::Muted).to_srgba();
    let near_segment = |p: Vec2, a: Vec2, b: Vec2| {
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        p.distance(a + ab * t)
    };
    let mut pixels = Vec::with_capacity((GLYPH * GLYPH * 4) as usize);
    for y in 0..GLYPH {
        for x in 0..GLYPH {
            #[allow(clippy::cast_precision_loss)]
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            // Coverage, anti-aliased by a pixel's width at each shape's edge.
            let cover =
                |distance: f32, half_width: f32| (half_width + 0.5 - distance).clamp(0.0, 1.0);
            let outline = (0..6)
                .map(|face| {
                    near_segment(p, centre + corners[(face + 5) % 6], centre + corners[face])
                })
                .fold(f32::INFINITY, f32::min);
            let edge = cover(outline, 1.2) * 0.8;
            let mut roads = cover(p.distance(centre), size * 0.08);
            for (face, &mouth) in mouths.iter().enumerate() {
                if doors & (1 << face) != 0 {
                    roads = roads.max(cover(near_segment(p, centre, centre + mouth), size * 0.07));
                }
            }
            let (colour, alpha) = if roads > 0.0 {
                (road, roads.max(edge))
            } else {
                (rim, edge)
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixels.extend([
                (colour.red * 255.0) as u8,
                (colour.green * 255.0) as u8,
                (colour.blue * 255.0) as u8,
                (alpha * 255.0) as u8,
            ]);
        }
    }
    pixels
}

/// Move every card toward where it should be: fanned, raised when pointed at or picked
/// up, rising into place when dealt, shaking when refused; and frame it in its colour.
#[allow(clippy::type_complexity)]
pub(super) fn animate(
    time: Res<Time>,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut cards: Query<(
        &Slot,
        &Interaction,
        &mut CardMotion,
        &mut UiTransform,
        &mut ZIndex,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    let count = hand.deck.hand.len();
    let mut dealt_now = 0.0;
    for (slot, interaction, mut motion, mut transform, mut z, mut border, mut fill) in &mut cards {
        let Some(&card) = hand.deck.hand.get(slot.0) else {
            motion.card = None;
            continue;
        };
        if motion.card != Some(card.id) {
            motion.card = Some(card.id);
            motion.dealt_at = Some(now + dealt_now);
            dealt_now += DEAL_STAGGER;
        }
        let selected = desk.selected == Some(slot.0);
        let pointed = matches!(interaction, Interaction::Hovered | Interaction::Pressed);
        // A refusal newly come back from the rules shakes the card picked up.
        if motion.refusal != desk.last_refusal {
            motion.refusal = desk.last_refusal;
            if selected && desk.last_refusal.is_some() {
                motion.shaken_at = Some(now);
            }
        }
        let (fan_tilt, drop) = fan(slot.0, count);
        let (lift, scale, tilt) = if selected {
            (SELECTED_LIFT, SELECTED_SCALE, 0.0)
        } else if pointed {
            (HOVER_LIFT, HOVER_SCALE, 0.0)
        } else {
            (-drop, 1.0, fan_tilt)
        };
        if motion.scale == 0.0 {
            // First seen: start where it should be, so the fan does not swing in.
            (motion.lift, motion.scale, motion.tilt) = (lift, scale, tilt);
        }
        motion.lift = settle(motion.lift, lift, dt);
        motion.scale = settle(motion.scale, scale, dt);
        motion.tilt = settle(motion.tilt, tilt, dt);
        // Dealt: from below, overshooting into place.
        let dealt = motion
            .dealt_at
            .map_or(1.0, |at| ease_out_back((now - at).max(0.0) / DEAL_SECONDS));
        let rising = (1.0 - dealt) * DEAL_DROP;
        let sideways = motion.shaken_at.map_or(0.0, |at| shake(now - at));
        transform.translation = Val2::px(sideways, rising - motion.lift);
        transform.scale = Vec2::splat(motion.scale * (0.86 + 0.14 * dealt.min(1.0)));
        transform.rotation = Rot2::degrees(motion.tilt);
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        let layer = slot.0 as i32;
        *z = ZIndex(if selected {
            40
        } else if pointed {
            30
        } else {
            layer
        });
        let frame = if selected {
            // Amber, breathing.
            let breath = 0.5 + 0.5 * (now * 3.2).sin();
            blend(color(Role::Selected), Color::WHITE, 0.25 * breath)
        } else if pointed {
            blend(accent(card), Color::WHITE, 0.3)
        } else {
            accent(card)
        };
        *border = BorderColor::all(frame);
        fill.0 = color(if selected || pointed {
            Role::Hover
        } else {
            Role::Card
        });
    }
}

/// Show each card's road glyph, turned as the card is, and colour its fit badge.
pub(super) fn glyphs(
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    fit: Option<Res<super::fit::HandFit>>,
    mut glyphs: ResMut<Glyphs>,
    mut images: ResMut<Assets<Image>>,
    mut nodes: Query<(&CardGlyph, &mut ImageNode, &mut Visibility)>,
    mut pills: Query<(&CardPill, &mut BackgroundColor)>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    for (glyph, mut image, mut visibility) in &mut nodes {
        let shape = hand
            .deck
            .hand
            .get(glyph.0)
            .and_then(|card| match card.kind {
                CardKind::Tile(shape) => Some(shape),
                _ => None,
            });
        let Some(shape) = shape else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        let rotation = if desk.selected == Some(glyph.0) {
            desk.rotation
        } else {
            0
        };
        let doors = shape.doors(rotation);
        let handle = glyphs
            .images
            .entry(doors)
            .or_insert_with(|| {
                images.add(Image::new(
                    Extent3d {
                        width: GLYPH,
                        height: GLYPH,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    glyph_pixels(doors),
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::default(),
                ))
            })
            .clone();
        if image.image != handle {
            image.image = handle;
        }
    }
    let floors = ascent.rules().world.config.levels;
    for (pill, mut fill) in &mut pills {
        let here = super::fit::badge(
            fit.as_ref().and_then(|fit| fit.cards.get(pill.0)),
            desk.floor,
            floors,
        )
        .1;
        fill.0 = if here {
            blend(color(Role::Card), color(Role::Valid), 0.28)
        } else {
            blend(color(Role::Card), color(Role::Border), 0.35)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fan is symmetric about the middle card, tilts outward, and lowers the ends.
    #[test]
    fn the_hand_fans_about_its_middle() {
        assert_eq!(fan(2, 5), (0.0, 0.0));
        let (left_tilt, left_drop) = fan(0, 5);
        let (right_tilt, right_drop) = fan(4, 5);
        assert!(left_tilt < 0.0 && right_tilt > 0.0);
        assert!((left_tilt + right_tilt).abs() < 1e-6);
        assert!(left_drop > 0.0 && (left_drop - right_drop).abs() < 1e-6);
        // Six cards have no middle card: the two middle ones lean apart, alike.
        let (a, _) = fan(2, 6);
        let (b, _) = fan(3, 6);
        assert!(a < 0.0 && b > 0.0 && (a + b).abs() < 1e-6);
    }

    /// A dealt card overshoots and settles; a shake dies away; settling closes the gap
    /// without passing it.
    #[test]
    fn the_motion_eases_in_and_dies_away() {
        assert!(ease_out_back(0.0).abs() < 1e-6);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-6);
        assert!(
            (1..10)
                .map(|i| ease_out_back(i as f32 / 10.0))
                .any(|v| v > 1.0)
        );
        assert_eq!(shake(-0.1), 0.0);
        assert_eq!(shake(SHAKE_SECONDS), 0.0);
        assert!(shake(0.03).abs() > 0.0);
        let next = settle(0.0, 10.0, 1.0 / 60.0);
        assert!(next > 0.0 && next < 10.0);
    }

    /// The glyph's roads go out where the doorways are and nowhere else: a pixel along
    /// each doorway's road is lit, and along each wall's direction it is clear.
    #[test]
    fn a_glyph_shows_a_road_through_each_doorway() {
        let doors = 0b10_0001; // east and north-east: a turn
        let pixels = glyph_pixels(doors);
        #[allow(clippy::cast_precision_loss)]
        let centre = Vec2::splat(GLYPH as f32 / 2.0);
        let (_, mouths) = glyph_geometry();
        let alpha_at = |p: Vec2| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (x, y) = (p.x as usize, p.y as usize);
            pixels[(y * GLYPH as usize + x) * 4 + 3]
        };
        for (face, mouth) in mouths.into_iter().enumerate() {
            let lit = alpha_at(centre + mouth * 0.65) > 128;
            assert_eq!(lit, doors & (1 << face) != 0, "face {face}");
        }
    }

    /// The glyph is seen as the board's tiles are: squashed by the pitch, its outline
    /// wider than it is tall, and inside its image.
    #[test]
    fn the_glyph_is_foreshortened_like_the_tile() {
        let (corners, _) = glyph_geometry();
        let width = corners.iter().map(|c| c.x).fold(f32::MIN, f32::max)
            - corners.iter().map(|c| c.x).fold(f32::MAX, f32::min);
        let height = corners.iter().map(|c| c.y).fold(f32::MIN, f32::max)
            - corners.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        assert!(width > height * 1.2, "{width} by {height}");
        #[allow(clippy::cast_precision_loss)]
        let half = GLYPH as f32 / 2.0;
        assert!(corners.iter().all(|c| c.x.abs() < half && c.y.abs() < half));
    }
}
