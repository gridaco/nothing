//! Two whole shaders, the way films have them. Both move on with every drawing,
//! by random numbers that can differ between two cards. So this checks what all
//! drawings have in common.
use super::*;

const CUTOUT: &str = include_str!("cutout.wgsl");
const TV: &str = include_str!("tv.wgsl");

/// One thick, uneven edge of paper goes around a figure on a layer.
#[test]
fn a_figure_is_cut_out_of_paper() {
    let width = 6.;
    let (min, max) = ([28., 24.], [54., 44.]);
    let mut painter = painter();
    let mut cut = |drawn: f32| {
        let [width, drawn] = numbers([width, drawn]);
        let paper = Value::Color(color(1., 1., 1., 1.));
        let steps = vec![look(CUTOUT, &[width, paper, drawn], 1.6 * 6.)];
        let ink = plain(color(0.2, 0.6, 0.8, 1.));
        let figure = vec![(Place::HERE, drawing(rect(min, max), ink))];
        let items = grouped(Place::HERE, effects(steps), figure);
        finished(&mut painter, items, Quality::Finished)
    };
    let shown = cut(4.);
    // It is cut out anew for the next drawing, and only then.
    assert_eq!(cut(4.9), shown);
    assert!(apart(&cut(5.), &shown).0 > 100);
    for (at, pixel) in shown.iter().enumerate() {
        let at = [at % SIZE[0] as usize, at / SIZE[0] as usize].map(|at| at as f32 + 0.5);
        // How far it is outside of the figure, across and down.
        let off = [0, 1].map(|axis| (min[axis] - at[axis]).max(at[axis] - max[axis]));
        let is_beside = off[0].min(off[1]) < -2.;
        match off[0].max(off[1]) {
            // The cut-out is set down a bit beside its place, by less than a pixel.
            far if far < -2. => {
                let (_, most) = apart(&[*pixel], &[[51, 153, 204, 255]]);
                assert!(most <= 1, "{at:?}: {pixel:?}");
            }
            far if (1. ..2.).contains(&far) && is_beside => {
                assert!(pixel.iter().all(|part| *part >= 240), "{at:?}: {pixel:?}");
            }
            far if far > 1.6 * width => assert_eq!(*pixel, [0; 4], "{at:?}"),
            _ => {}
        }
    }
}

/// The picture of a camera rolls through a television, with a dark bar between
/// the end of one and the beginning of the next.
#[test]
fn a_picture_rolls_and_tears() {
    let (size, high) = ([90, 100], 107);
    let mut painter = painter();
    let mut seen = |steps: Vec<Effect>| {
        let mut items = Items::default();
        for row in 0..20 {
            let shade = 0.4 + 0.02 * row as f32;
            let [top, left] = [row as f32 * 5., (row * 37 % 70) as f32];
            let wide = rect([0., top], [90., top + 5.]);
            items.push(
                Place::HERE,
                drawing(wide, plain(color(shade, 0.5, 0.8, 1.))),
            );
            let mark = rect([left, top], [left + 20., top + 5.]);
            items.push(
                Place::HERE,
                drawing(mark, plain(color(0.7, shade, 0.4, 1.))),
            );
        }
        let scene = scene(size.map(f64::from), items, steps);
        let picture = Picture::of(size, placed(Place::HERE, scene));
        paint(&mut painter, &picture, Quality::Finished)
    };
    let plain = seen(Vec::new());
    let mut on_tv = |roll, tear, snow, drawn| {
        seen(vec![look(
            TV,
            &numbers([100., roll, tear, snow, drawn]),
            0.,
        )])
    };
    let [wide, tall] = size.map(|side| side as usize);
    for by in [0, 20, 60, 3 * high + 33] {
        let shown = on_tv(by as f32 / high as f32, 0., 0., 4.);
        for (row, shown) in shown.chunks(wide).enumerate() {
            let from = (row + by) % high;
            if from < tall {
                let (_, most) = apart(shown, &plain[from * wide..][..wide]);
                assert!(f64::from(most) <= 1. + coarse(), "{by}, {row}: {most}");
            } else {
                let dark = |[red, green, blue, _]: &[u8; 4]| *red.max(green).max(blue) < 90;
                assert!(shown.iter().all(dark), "{by}, {row}: {shown:?}");
            }
        }
    }
    // It tears and snows anew for the next drawing, and only then.
    let torn = on_tv(0.3, 30., 0.5, 4.);
    assert_eq!(on_tv(0.3, 30., 0.5, 4.9), torn);
    assert!(apart(&on_tv(0.3, 30., 0.5, 5.), &torn).0 > 1000);
}
