// Keep the publication list explicit. Other projects may depend on optional
// SDKs, locally generated media or fixtures outside the website checkout.
export const films = [
  {
    id: "wren",
    title: "Wren",
    technique: "Actions and body motion",
    description:
      "Delay Wren’s second wave by a quarter second. Her feet keep marching to the same beat.",
    size: [720, 1080],
    frames: 288,
    frame: 210,
    entry: "composition.timeline",
    source: "wren.nothing",
    original: 'begin="184f"',
    edited: 'begin="190f"',
    before: "Wren holds up an open hand during the second wave.",
    after: "Her fingers are still curled. Her step stays on the same beat.",
  },
  {
    id: "arcade",
    title: "Arcade",
    technique: "Painted meshes and expressions",
    description:
      "Turn Arcade’s head the other way. Watch her eyes lead the turn and her earrings settle.",
    size: [960, 920],
    frames: 96,
    frame: 24,
    entry: "composition.timeline",
    source: "arcade.nothing",
    original: 'frame="24" value="0.92"',
    edited: 'frame="24" value="-0.92"',
    before: "Arcade turns to the viewer’s right. Her hair trails behind.",
    after:
      "She turns to the viewer’s left. The same painted layers bend with her.",
  },
  {
    id: "afterglow",
    title: "Afterglow",
    technique: "Light and reflection in 3D",
    description:
      "Change the sunset on a tabletop television. Follow its light into a chrome ball in a standalone N3 shot for Apple silicon.",
    size: [1280, 720],
    frames: 72,
    frame: 36,
    entry: "studio/main.nothing",
    source: "studio/paint.usda",
    original: "(3.4, 0.68, 0.066)",
    edited: "(0.025, 0.72, 3.4)",
    before: "The sun, indicator and reflected disk glow amber.",
    after: "All three turn blue. The sky stays violet.",
  },
] as const;

export type Film = (typeof films)[number];

// These relative files are served directly and go in the project ZIP.
// A standalone shot has no timeline. Its material layer includes the set.
export function filmSources(film: Film): string[] {
  return [
    film.entry,
    film.source,
    film.id === "afterglow" ? "studio/set.usdc" : "thumbnail.nothing",
  ];
}

export const filmPages = [
  {
    path: "",
    file: "index.md",
    repo: "runtime/llms.txt",
    title: "Nothing film authoring",
    description:
      "Create, validate, review, and export an editable film with Nothing.",
  },
  {
    path: "/character-motion",
    file: "character-motion.md",
    repo: "runtime/docs/character-motion.md",
    title: "Character rig and motion",
    description:
      "Build a 2D character from shapes. Animate a gesture and a blink, then direct two performances from one drawing.",
  },
  {
    path: "/authoring-trials",
    file: "authoring-trials.md",
    repo: "runtime/docs/authoring-trials/README.md",
    title: "Two characters built from the manual",
    description:
      "Try the Moonrise owl duet and Glowtip’s skinned tail. Compare two independent authors’ predictions with the rendered frames.",
  },
  {
    path: "/examples",
    file: "examples/index.md",
    repo: "runtime/examples/gallery.md",
    title: "Editable film examples",
    description:
      "Watch Wren, Arcade and Afterglow in motion, compare a single edit and download each project.",
  },
  ...films.map((film) => ({
    path: `/examples/${film.id}`,
    file: `examples/${film.id}.md`,
    repo: `runtime/examples/${film.id}/README.md`,
    title: film.title,
    description: film.description,
  })),
];

export function filmAt(url: string) {
  return films.find((film) => url === `/docs/film/examples/${film.id}`);
}
