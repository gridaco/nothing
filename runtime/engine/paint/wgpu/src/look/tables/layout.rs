//! Where the parts of a list stand, and which lists a constant can be.
//!
//! What Metal can't have here was found on macOS 26 with an M4 Pro. On another
//! system `a_card_takes_every_list` and `letters_come_out_as_they_are_written`
//! tell.
use wgpu::naga::{
    ArraySize, Module, ScalarKind, Type, TypeInner, UniqueArena, VectorSize, proc::Layouter,
};

/// Let every part stand where Metal's own compiler puts it. WGSL places them as
/// buffers need it, so the library packs rows of three, and Metal refuses many
/// constants with those. An author's shader has no buffers.
pub(super) fn place_parts(module: &mut Module) {
    let mut layouts = Layouter::default();
    if layouts.update(module.to_ctx()).is_err() {
        // Nobody has room for such a type, see `limits::in_room`.
        return;
    }
    let mut sizes: Vec<u64> = Vec::with_capacity(module.types.len());
    let mut moved = Vec::new();
    // One only has parts that stand before it.
    for (handle, ty) in module.types.iter() {
        let fits = |size: u64| u32::try_from(size).ok().filter(|&size| size <= LARGEST);
        let mut now = ty.clone();
        let size = match &mut now.inner {
            TypeInner::Struct { members, span } => {
                let mut end = 0;
                for part in members {
                    let place = layouts[part.ty].alignment.round_up(end);
                    part.offset = place;
                    let Some(next) = fits(u64::from(place) + sizes[part.ty.index()]) else {
                        return;
                    };
                    end = next;
                }
                *span = layouts[handle].alignment.round_up(end);
                u64::from(*span)
            }
            TypeInner::Array { base, stride, size } => {
                let Some(one) = fits(sizes[base.index()]) else {
                    return;
                };
                *stride = layouts[*base].alignment.round_up(one);
                match size {
                    ArraySize::Constant(count) => u64::from(*stride) * u64::from(count.get()),
                    _ => u64::from(*stride),
                }
            }
            // One that isn't packed takes the room of four.
            TypeInner::Vector {
                size: VectorSize::Tri,
                scalar,
            } => 4 * u64::from(scalar.width),
            _ => u64::from(layouts[handle].size),
        };
        sizes.push(size);
        if now != *ty {
            moved.push((handle, now));
        }
    }
    for (handle, ty) in moved {
        module.types.replace(handle, ty);
    }
}

/// So many bytes can a type have that is placed anew.
const LARGEST: u32 = 1 << 30;

/// Which types a constant can have on every graphics card. Two are trouble on
/// Metal as a part of a list or structure. It refuses many with a matrix. And
/// many with a `bool` come out mixed up, without a word. Only a list of nothing
/// but `bool` is fine.
pub(super) fn fit(types: &UniqueArena<Type>) -> Vec<bool> {
    let mut fit = Vec::with_capacity(types.len());
    let mut fit_inside: Vec<bool> = Vec::with_capacity(types.len());
    for (_, ty) in types.iter() {
        let is_bool = |ty: &TypeInner| ty.scalar_kind() == Some(ScalarKind::Bool);
        let (alone, inside) = match &ty.inner {
            TypeInner::Matrix { .. } => (true, false),
            TypeInner::Array { base, .. } => {
                let fits = fit_inside[base.index()];
                (fits || is_bool(&types[*base].inner), fits)
            }
            TypeInner::Struct { members, .. } => {
                let fits = members.iter().all(|part| fit_inside[part.ty.index()]);
                (fits, fits)
            }
            number => (true, !is_bool(number)),
        };
        fit.push(alone);
        fit_inside.push(inside);
    }
    fit
}
