//! Generate one premultiplied RGBA8 reference for the linked SVG replay.
//! Run from a separate workspace to keep CPU paint out of native builds.
use anyhow::{Context, Result};
use ncf_image::{Format, Still, decode, premultiply};
use std::{
    env, fs,
    io::{self, Write},
};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let file = args
        .next()
        .context("expected a document path, width and height")?;
    let mut dimension = || -> Result<u32> {
        Ok(args
            .next()
            .context("missing dimension")?
            .to_string_lossy()
            .parse()?)
    };
    let size = [dimension()?, dimension()?];
    let doc = match decode(Format::Svg, &fs::read(file)?) {
        Ok(Still::Svg(doc)) => doc,
        Ok(Still::Raster(_)) => unreachable!(),
        Err(error) => {
            eprintln!("{error:#}");
            std::process::exit(2);
        }
    };
    // The comparison runner keeps the two workspaces in separate
    // processes. Leave stdout as raw RGBA, including for binary callers.
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--intrinsic")) {
        if let Some([w, h]) = doc.intrinsic() {
            eprintln!("[{w:?},{h:?}]");
        } else {
            eprintln!("null");
        }
    }
    io::stdout().write_all(&premultiply(doc.rasterize(size)?.rgba))?;
    Ok(())
}
