//! What effects do to an area: where they leave something, and what they have
//! to see for that.
use crate::{
    pixels::{Area, Growth, ToPixels},
    soften::{Spread, falls},
};
use nothing_picture::{Effect, Shadow};

/// Whether an effect leaves everything as it is.
fn is_idle(effect: &Effect) -> bool {
    match effect {
        Effect::Blur { sigma } => *sigma == 0.,
        Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => shadow.color.alpha == 0.,
        // Nobody knows that before it runs.
        Effect::Look(_) => false,
    }
}

/// The effects, unless none of them changes anything.
pub(crate) fn busy(effects: &[Effect]) -> &[Effect] {
    if effects.iter().all(is_idle) {
        &[]
    } else {
        effects
    }
}

/// Where something can be once an effect has changed what is in an area.
pub(crate) fn leaves(area: Area, effect: &Effect, place: &ToPixels) -> Area {
    match effect {
        Effect::Blur { sigma } => area.grown(Spread::new(*sigma, place).reach()),
        Effect::DropShadow(shadow) => {
            let reach = Spread::new(shadow.sigma, place).reach();
            area.grown(both(reach, falls(shadow, place)))
        }
        Effect::InnerShadow(_) => area,
        Effect::Look(look) => (look.within()).map_or(Area::NOTHING, |within| place.area(&within)),
    }
}

/// Where the shadow of something falls.
pub(crate) fn cast(area: Area, shadow: &Shadow, place: &ToPixels) -> Area {
    area.grown(Spread::new(shadow.sigma, place).reach())
        .moved(falls(shadow, place))
}

/// All that an effect has to see to show an area.
pub(crate) fn needs(area: Area, effect: &Effect, place: &ToPixels) -> Area {
    needs_by(area, effect, place, Spread::reach)
}

/// The same as the description has it. `None` if that has no end.
pub(crate) fn may_need(area: Area, effect: &Effect, place: &ToPixels) -> Option<Area> {
    let ends = !matches!(effect, Effect::Look(_));
    ends.then(|| needs_by(area, effect, place, Spread::deviations))
}

fn needs_by(area: Area, effect: &Effect, place: &ToPixels, reach: fn(&Spread) -> Growth) -> Area {
    match effect {
        Effect::Blur { sigma } => area.grown(reach(&Spread::new(*sigma, place))),
        Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => {
            let reach = reach(&Spread::new(shadow.sigma, place));
            area.grown(both(reach, falls(shadow, place).map(|by| -by)))
        }
        // It can read any point.
        Effect::Look(_) if area.is_empty() => area,
        Effect::Look(_) => Area::ALL,
    }
}

/// How much farther something soft goes than what it is made of, when both
/// count and it has been moved.
fn both(reach: Growth, by: [f64; 2]) -> Growth {
    // A shadow between two pixels takes some of both.
    let part = by.map(|by| f64::from(u8::from(by.fract() != 0.)));
    let min = [0, 1].map(|axis| reach.min[axis] - by[axis] + part[axis]);
    let max = [0, 1].map(|axis| reach.max[axis] + by[axis] + part[axis]);
    Growth {
        min: min.map(|by| by.max(0.)),
        max: max.map(|by| by.max(0.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::Color;

    /// Otherwise something would be missing where a window ends.
    #[test]
    fn an_effect_sees_all_that_it_leaves_in_an_area() {
        let mut random = 7_u32;
        let mut next = |far: f64| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (f64::from(random >> 16) / 65_536. * 2. - 1.) * far
        };
        let shown = Area {
            min: [-20., -10.],
            max: [30., 25.],
        };
        let mut meets = [0; 2];
        for number in 0..3000 {
            let place = ToPixels {
                across: [next(3.), next(3.), next(9.)],
                down: [next(3.), next(3.), next(9.)],
            };
            let shadow = Shadow {
                sigma: next(4.).max(0.) as f32,
                offset: [next(20.), next(20.)].map(|by| by as f32),
                color: Color {
                    red: 0.,
                    green: 0.,
                    blue: 0.,
                    alpha: 1.,
                },
            };
            let effect = match number % 3 {
                0 => Effect::Blur {
                    sigma: shadow.sigma,
                },
                1 => Effect::DropShadow(shadow),
                _ => Effect::InnerShadow(shadow),
            };
            let [x, y] = [next(60.), next(60.)];
            let thing = Area {
                min: [x, y],
                max: [x + 3., y + 3.],
            };
            let leaves = leaves(thing, &effect, &place).within(shown);
            let sees = needs(shown, &effect, &place).within(thing);
            assert!(
                leaves.is_empty() || !sees.is_empty(),
                "{effect:?} {place:?}"
            );
            meets[usize::from(!leaves.is_empty())] += 1;
        }
        assert!(meets.iter().all(|&count| count > 500), "{meets:?}");
    }
}
