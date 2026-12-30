import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  copyFile,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { registerHooks } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

test("staging replaces only the format media directory", async (context) => {
  const workspace = await mkdtemp(join(tmpdir(), "ncf-site-stage-"));
  context.after(() => rm(workspace, { recursive: true, force: true }));

  const website = join(workspace, "www");
  const media = join(workspace, "ncf/docs/media");
  const source = join(media, "example");
  const publicDir = join(website, "public");
  const output = join(publicDir, "format");
  const script = join(website, "scripts/prepare-format.mjs");
  const prepare = () =>
    execFileSync(process.execPath, [script], {
      cwd: tmpdir(),
      stdio: ["ignore", "pipe", "pipe"],
    });

  await mkdir(join(website, "scripts"), { recursive: true });
  await copyFile(new URL("./prepare-format.mjs", import.meta.url), script);
  await mkdir(source, { recursive: true });
  await writeFile(join(source, "0.webp"), "first sample");
  prepare();
  assert.equal(
    await readFile(join(output, "example/0.webp"), "utf8"),
    "first sample"
  );

  await writeFile(join(publicDir, "other.txt"), "another public asset");
  await writeFile(join(output, "stale.txt"), "stale asset");
  await rm(join(source, "0.webp"));
  await writeFile(join(source, "3.webp"), "new sample");
  prepare();
  assert.equal(
    await readFile(join(output, "example/3.webp"), "utf8"),
    "new sample"
  );
  assert.equal(
    await readFile(join(publicDir, "other.txt"), "utf8"),
    "another public asset"
  );
  await assert.rejects(readFile(join(output, "example/0.webp")), {
    code: "ENOENT",
  });
  await assert.rejects(readFile(join(output, "stale.txt")), { code: "ENOENT" });

  const unrelated = join(workspace, "unrelated");
  await rm(publicDir, { recursive: true });
  await mkdir(join(unrelated, "format"), { recursive: true });
  await writeFile(join(unrelated, "format/keep.txt"), "unrelated file");
  await symlink(unrelated, publicDir, "junction");
  assert.throws(prepare, /Expected a directory/);
  assert.equal(
    await readFile(join(unrelated, "format/keep.txt"), "utf8"),
    "unrelated file"
  );
});

async function loadFormatLinks() {
  // Next resolves extensionless TypeScript imports. Use the same source in Node.
  const hooks = registerHooks({
    resolve(specifier, context, next) {
      return next(
        ["./shared", "./film-examples"].includes(specifier)
          ? `${specifier}.ts`
          : specifier,
        context
      );
    },
  });
  try {
    return await import("../lib/format-links.ts");
  } finally {
    hooks.deregister();
  }
}

test("CLI deployments include every published NCF chapter", async () => {
  const { formatSpecFiles } = await loadFormatLinks();
  const rules = await readFile(
    new URL("../../.vercelignore", import.meta.url),
    "utf8"
  );
  const chapters = rules
    .split(/\r?\n/)
    .filter((line) => line.startsWith("!/ncf/spec/"));
  assert.deepEqual(
    chapters.sort(),
    Object.keys(formatSpecFiles)
      .map((file) => `!/ncf/spec/${file}`)
      .sort()
  );
});

test("Markdown links resolve published guides, format media, and repository sources", async () => {
  const { resolvePublishedLink } = await loadFormatLinks();
  const page = "ncf/docs/reference/rect.md";
  assert.equal(
    resolvePublishedLink("../media/centered-rectangle/4.webp", page),
    "https://nothing.graphics/format/centered-rectangle/4.webp"
  );
  assert.equal(
    resolvePublishedLink("../media/camera-cuts/child.nothing?dl=1#scene", page),
    "https://nothing.graphics/format/camera-cuts/child.nothing?dl=1#scene"
  );
  assert.equal(
    resolvePublishedLink("../media/centered-rectangle/example.json", page),
    "https://nothing.graphics/format/centered-rectangle/example.json"
  );
  assert.equal(
    resolvePublishedLink("../../conformance/rectangle.nothing", page),
    "https://github.com/gridaco/nothing/blob/main/ncf/conformance/rectangle.nothing"
  );
  assert.equal(
    resolvePublishedLink("../guides/first-scene.md#render", page),
    "https://nothing.graphics/docs/format/guides/first-scene#render"
  );
  assert.equal(
    resolvePublishedLink("../ncf/spec/README.md", "runtime/llms.txt"),
    "https://nothing.graphics/docs/format/spec"
  );
  assert.equal(
    resolvePublishedLink(
      "../timeline/spec/README.md#timeline-markers",
      "runtime/llms.txt"
    ),
    "https://nothing.graphics/docs/timeline#timeline-markers"
  );
  assert.equal(
    resolvePublishedLink(
      "../../ncf/spec/sequences.md",
      "timeline/spec/README.md"
    ),
    "https://nothing.graphics/docs/format/spec/sequences"
  );
  assert.equal(
    resolvePublishedLink(
      "examples/route-card/thumbnail.nothing",
      "runtime/llms.txt"
    ),
    "https://github.com/gridaco/nothing/blob/main/runtime/examples/route-card/thumbnail.nothing"
  );
  assert.equal(
    resolvePublishedLink("templates/blank/", "runtime/llms.txt"),
    "https://github.com/gridaco/nothing/tree/main/runtime/templates/blank/"
  );
});

test("Film publishing paths resolve from the files authors actually edit", async () => {
  const { resolvePublishedLink, publishedPagePath } = await loadFormatLinks();
  const { filmPages, films, filmSources } =
    await import("../lib/film-examples.ts");
  const ignore = await readFile(
    new URL("../../.vercelignore", import.meta.url),
    "utf8"
  );
  for (const page of filmPages) {
    assert.equal(publishedPagePath(page.repo), "/docs/film" + page.path);
    assert.ok(
      ignore.split("\n").includes("!/" + page.repo.replace(/\/README\.md$/, ""))
    );
  }
  assert.equal(
    resolvePublishedLink(
      "../../runtime/docs/character-motion.md",
      "ncf/spec/README.md"
    ),
    "https://nothing.graphics/docs/film/character-motion"
  );
  for (const film of films) {
    const { id } = film;
    const repo = `runtime/examples/${id}/README.md`;
    for (const source of filmSources(film)) {
      assert.equal(
        resolvePublishedLink(source, repo),
        `https://nothing.graphics/film/${id}/${source}`
      );
    }
    assert.equal(
      resolvePublishedLink(`../../docs/media/${id}/poster.webp`, repo),
      `https://nothing.graphics/film/${id}/poster.webp`
    );
  }
  assert.equal(
    publishedPagePath("runtime/examples/working.plan.md"),
    undefined
  );
  assert.equal(publishedPagePath("runtime/examples/av/README.md"), undefined);
  assert.equal(publishedPagePath("runtime/examples/README.md"), undefined);
});
