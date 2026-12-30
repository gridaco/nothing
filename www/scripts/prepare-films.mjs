import { zipSync } from "fflate";
import {
  lstat,
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  realpath,
  rename,
  rm,
  writeFile,
} from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { repositoryUrl, siteOrigin } from "../lib/shared.ts";
import { films, filmPages, filmSources } from "../lib/film-examples.ts";

const root = fileURLToPath(new URL("../../", import.meta.url));
const website = join(root, "www");
const destination = join(website, "public/film");
const docs = join(website, "content/docs/film");
const staging = await mkdtemp(join(website, ".film-staging-"));
const assets = join(staging, "assets");
const articles = join(staging, "articles");

async function put(name, data) {
  await mkdir(dirname(name), { recursive: true });
  await writeFile(name, data);
}

// Restrict archives to sources, project instructions and the actual assets
// they reference. A developer's working copies must never end up in a ZIP.
async function project(film) {
  const base = join(root, "runtime/examples", film.id);
  const names = new Set(["README.md", ...filmSources(film)]);
  const files = {};
  for (const name of names) {
    if (
      !/^(?:studio\/(?:main\.nothing|paint\.usda|set\.usdc)|[\w-]+\.nothing|composition\.timeline|README\.md|art\/[\w-]+\.png)$/.test(
        name
      )
    ) {
      throw new Error(`Unsupported ${film.id} asset: ${name}`);
    }
    const path = join(base, name);
    const target = await realpath(path);
    if (
      target !== path &&
      !(
        film.id === "arcade" &&
        name.startsWith("art/") &&
        target === join(root, "ncf/rfcs/rig-primitives", name)
      )
    ) {
      throw new Error(`Unexpected film source link: ${path}`);
    }
    const bytes = await readFile(path);
    files[name] = bytes;
    if (name.endsWith(".nothing")) {
      for (const [, ref] of bytes.toString().matchAll(/\bhref="([^"]+)"/g))
        names.add(name.startsWith("studio/") ? `studio/${ref}` : ref);
    }
  }
  if (files[film.source].toString().split(film.original).length !== 2)
    throw new Error(`Expected one matching edit for ${film.id}`);
  // The download keeps its own source links relative. Resolve references
  // outside the checkout and include both comparison stills for offline edits.
  files["README.md"] = Buffer.from(
    files["README.md"]
      .toString()
      .replaceAll(
        `../../docs/media/${film.id}/preview.mp4`,
        `${siteOrigin}/film/${film.id}/preview.mp4`
      )
      .replaceAll(`../../docs/media/${film.id}/`, "review/")
      .replace(
        "](build.py)",
        `](${repositoryUrl(`runtime/examples/${film.id}/build.py`)})`
      )
      .replace(
        /\]\(\.\.\/\.\.\/([\w-][\w./-]*)/g,
        (_, path) => `](${repositoryUrl("runtime/" + path)}`
      )
      .replace(
        /\]\(\.\.\/\.\.\/\.\.\/([\w./-]+)/g,
        (_, path) => `](${repositoryUrl(path)}`
      )
  );
  for (const file of ["poster.webp", "edit.webp"]) {
    files[`review/${file}`] = await readFile(
      join(root, "runtime/docs/media", film.id, file)
    );
  }
  return files;
}

async function bundle(id, files) {
  const archive = {};
  for (const [name, bytes] of Object.entries(files)) {
    // The standalone README and the downloaded copy share relative links.
    await put(join(assets, id, name), bytes);
    archive[`${id}/${name}`] = bytes;
  }
  // ZIP timestamps use the local clock. A constant date makes output portable.
  await put(
    join(assets, `${id}.zip`),
    zipSync(archive, { mtime: new Date(2000, 0, 1) })
  );
}

async function tutorial(body) {
  const scenes = [...body.matchAll(/^```xml\r?\n([\s\S]*?)^```/gm)];
  const timeline = /^```text\r?\n(#timeline[\s\S]*?)^```/m.exec(body);
  if (scenes.length !== 2 || !timeline)
    throw new Error(
      "Expected two complete scenes and a timeline in the character tutorial"
    );
  await bundle("pip", {
    "README.md": Buffer.from(
      `# Pip\n\nOpen this folder as a film in Nothing. At frame 18 the right robot tilts and blinks. In duet.nothing, change tilt.delay=6f to tilt.delay=0f. At frame 12 both heads should tilt together.\n\n[Build the rig step by step](${siteOrigin}/docs/film/character-motion)\n\nOriginal Pip artwork from Nothing, CC0 1.0.\n`
    ),
    "pip.nothing": Buffer.from(scenes[0][1]),
    "duet.nothing": Buffer.from(scenes[1][1]),
    "composition.timeline": Buffer.from(timeline[1]),
  });
  for (const frame of [12, 18]) {
    const file = `${frame}.webp`;
    await put(
      join(assets, "pip", file),
      await readFile(join(root, "runtime/docs/media/pip", file))
    );
  }
}

try {
  // Next serves every file under public. Catch stale generated copies
  // after a route move without deleting another directory on the user's disk.
  for (const [current, example] of [
    [destination, "wren.zip"],
    [docs, "examples/wren.md"],
  ]) {
    const parent = dirname(current);
    await mkdir(parent, { recursive: true });
    for (const entry of await readdir(parent, { withFileTypes: true })) {
      const path = join(parent, entry.name);
      if (path === current || !entry.isDirectory()) continue;
      try {
        await lstat(join(path, example));
      } catch (error) {
        if (error.code === "ENOENT") continue;
        throw error;
      }
      throw new Error(`Move the stale film output at ${path} before building`);
    }
  }
  // Put the tutorial and the films ahead of the independent trial records.
  await put(
    join(articles, "meta.json"),
    JSON.stringify({
      pages: ["character-motion", "examples", "authoring-trials"],
    })
  );
  await put(
    join(articles, "examples/meta.json"),
    JSON.stringify({ pages: films.map(({ id }) => id) })
  );
  for (const page of filmPages) {
    const guide = await readFile(join(root, page.repo), "utf8");
    const body = guide.replace(/^# [^\r\n]+\r?\n(?:\r?\n)*/, "");
    if (body === guide) throw new Error(`Expected an H1 in ${page.repo}`);
    if (page.path === "/character-motion") await tutorial(body);
    await put(
      join(articles, page.file),
      `---
title: ${JSON.stringify(page.title)}
description: ${JSON.stringify(page.description)}
${page.path.startsWith("/examples") ? "full: true\n" : ""}---

${body}`
    );
  }
  const trials = {};
  for (const file of [
    "moonrise/composition.timeline",
    "moonrise/acorn.nothing",
    "moonrise/moonrise.nothing",
    "glowtip.nothing",
  ]) {
    trials[file] = await readFile(
      join(root, "runtime/docs/authoring-trials", file)
    );
  }
  for (const file of ["moonrise.webp", "glowtip.webp"]) {
    trials[file] = await readFile(
      join(root, "runtime/docs/media/trials", file)
    );
  }
  trials["README.md"] = Buffer.from(
    `# Character authoring trials\n\nOpen moonrise/ as a project or glowtip.nothing as a standalone scene.\n\n[Edit instructions and frame predictions](${siteOrigin}/docs/film/authoring-trials)\n\nOriginal XML artwork and stills from Nothing, CC0 1.0.\n`
  );
  await bundle("trials", trials);
  for (const film of films) {
    await bundle(film.id, await project(film));
    for (const name of ["poster.webp", "edit.webp", "preview.mp4"]) {
      const bytes = await readFile(
        join(root, "runtime/docs/media", film.id, name)
      );
      await put(join(assets, film.id, name), bytes);
    }
    // Open Graph readers commonly expect a JPEG or PNG thumbnail.
    await sharp(join(assets, film.id, "poster.webp"))
      .resize(800, 800, { fit: "inside" })
      .jpeg({ quality: 92 })
      .toFile(join(assets, film.id, "share.jpg"));
  }
  await mkdir(dirname(destination), { recursive: true });
  for (const dir of [dirname(destination), dirname(docs)]) {
    if (!(await lstat(dir)).isDirectory())
      throw new Error(`Expected a directory at ${dir}`);
  }
  for (const [from, to] of [
    [articles, docs],
    [assets, destination],
  ]) {
    await rm(to, { recursive: true, force: true });
    await rename(from, to);
  }
} finally {
  await rm(staging, { recursive: true, force: true });
}
