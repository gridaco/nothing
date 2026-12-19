use anyhow::{Result, ensure};
use std::{fs, path::Path, process::Command};

pub const MASTER: &str = concat!(
    "composition fps 24/1 size 64x36\n",
    "[0,64) V1 survey.nothing\n",
    "[0,56) V2 transmission.nothing\n",
    "[0,128) A1 assets/pings.wav\n",
    "[64,128) V1 analysis\n",
    "[128,192) V1 survey.nothing\n",
    "  marker reprise at 0f\n",
    "[128,192) V2 transmission.nothing\n",
    "[128,192) A1 assets/pings.wav in 128\n",
);

/// Repeated artwork, a nested composition, and two cuts of one sound source.
pub fn write(root: &Path, timeline: &str) -> Result<()> {
    fs::create_dir_all(root.join("analysis"))?;
    fs::create_dir_all(root.join("assets"))?;
    fs::write(root.join("composition.timeline"), timeline)?;
    fs::write(
        root.join("analysis/composition.timeline"),
        "composition fps 24/1 size 64x36\n[0,64) V1 ../sounding.nothing\n",
    )?;
    fs::write(
        root.join("survey.nothing"),
        r##"<scene background="#183756FF"/>"##,
    )?;
    fs::write(
        root.join("sounding.nothing"),
        r##"<scene background="#471521FF" frame-rate="24">
            <shape translate-x="0">
                <animate attributeName="translate-x" fill="freeze">
                    <key frame="0" value="0" ease="linear"/>
                    <key frame="63" value="45"/>
                </animate>
                <rect anchor-u="0" anchor-v="0" offset-x="3" offset-y="10" width="12" height="5"/>
                <fill><paint><solid color="#FFED69FF"/></paint></fill>
            </shape>
        </scene>"##,
    )?;
    fs::write(
        root.join("transmission.nothing"),
        r##"<scene><shape>
            <rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="2" width="16" height="4"/>
            <fill><paint><solid color="#67BC7CFF"/></paint></fill>
        </shape></scene>"##,
    )?;
    let output = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.1*sin(440*2*PI*t)|0.1*sin(330*2*PI*t):s=48000:d=8",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(root.join("assets/pings.wav"))
        .output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
