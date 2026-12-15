import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFile, readdir } from "node:fs/promises";
import { checkFormatNegotiation } from "./smoke-format-edge.mjs";

const origin = process.env.FORMAT_SMOKE_ORIGIN ?? "http://127.0.0.1:3419";
const expectEdgeHeaders = !["localhost", "127.0.0.1", "[::1]"].includes(
  new URL(origin).hostname
);
const canonicalOrigin = "https://nothing.graphics";
const format = "/docs/format";
const n4 = "/docs/n4";
const timeline = "/docs/timeline";
const reference = `${format}/reference`;
const markdownPath = (path) => `/llms.mdx${path}/content.md`;

async function request(path, options) {
  return fetch(new URL(path, origin), {
    redirect: "error",
    signal: AbortSignal.timeout(15_000),
    ...options,
  });
}

async function checkedResponse(path, mime, options) {
  const response = await request(path, options);
  assert.ok(response.ok, `${path} returned HTTP ${response.status}`);
  if (mime) {
    const contentType = response.headers.get("content-type")?.split(";")[0];
    assert.equal(contentType, mime, `${path} content type`);
  }
  return response;
}

async function read(path, mime, options) {
  return (await checkedResponse(path, mime, options)).text();
}

function withoutScripts(html) {
  return html.replaceAll(/<script\b[^>]*>[\s\S]*?<\/script>/gi, "");
}

function canonicalLink(path) {
  return `[Canonical page](${canonicalOrigin}${path})`;
}

function checkMarkdownDiscovery(path, html) {
  const markdown = markdownPath(path);
  assert.ok(
    [...html.matchAll(/<a\b[^>]*>/g)].some(([tag]) =>
      tag.includes(`href="${markdown}"`)
    ),
    `${path} server-rendered Markdown link`
  );
  assert.ok(
    html.includes(
      `rel="alternate" type="text/markdown" href="${canonicalOrigin}${markdown}"`
    ),
    `${path} Markdown alternate metadata`
  );
}

async function search(query) {
  return JSON.parse(
    await read(
      `/api/search?${new URLSearchParams({ query })}`,
      "application/json"
    )
  );
}

async function checkSearch(query, expected) {
  const results = await search(query);
  const matches = results.slice(0, expected.length).map(({ url, content }) => ({
    url,
    kind: content.split(" · ").at(-1),
  }));
  assert.deepEqual(
    matches.sort((a, b) => a.url.localeCompare(b.url)),
    expected
      .map(([suffix, kind]) => ({ url: `${reference}/${suffix}`, kind }))
      .sort((a, b) => a.url.localeCompare(b.url)),
    `Exact XML hits for ${query}`
  );
  return results;
}

const [
  home,
  docs,
  siteIndex,
  docsIndex,
  compact,
  full,
  siteFull,
  sitemap,
  robots,
] = await Promise.all([
  read("/", "text/html"),
  read("/docs", "text/html"),
  checkedResponse("/llms.txt", "text/plain").then(async (response) =>
    Buffer.from(await response.arrayBuffer())
  ),
  read("/docs/llms.txt", "text/plain"),
  read(`${format}/llms.txt`, "text/plain"),
  read(`${format}/llms-full.txt`, "text/plain"),
  read("/llms-full.txt", "text/plain"),
  read("/sitemap.xml", "application/xml"),
  read("/robots.txt", "text/plain"),
]);

assert.ok(withoutScripts(home).includes(`href="${format}"`));
assert.ok(withoutScripts(docs).includes(`href="${format}"`));
assert.ok(withoutScripts(docs).includes(`href="${n4}"`));
assert.ok(withoutScripts(docs).includes(`href="${timeline}"`));
assert.ok(
  withoutScripts(home).includes(`rel="canonical" href="${canonicalOrigin}"`),
  "Homepage declares the same canonical URL as the sitemap"
);
assert.ok(withoutScripts(docs).includes('href="/llms.txt"'));
assert.ok(withoutScripts(docs).includes('href="/docs/llms.txt"'));
assert.ok(withoutScripts(docs).includes('href="/llms-full.txt"'));
assert.equal(
  await read("/docs.md", "text/markdown"),
  await read(markdownPath("/docs"), "text/markdown")
);
assert.deepEqual(
  siteIndex,
  await readFile(new URL("../../llms.txt", import.meta.url)),
  "The website serves the repository index byte for byte"
);
for (const path of [
  "/docs",
  "/docs/llms.txt",
  "/docs/wg.md",
  n4,
  `${n4}/llms.txt`,
  timeline,
  format,
  `${format}/llms.txt`,
  `${format}/llms-full.txt`,
  "/llms-full.txt",
  "/sitemap.xml",
]) {
  assert.ok(
    siteIndex.includes(`${canonicalOrigin}${path})`),
    `Text index links to ${path}`
  );
}
assert.match(docsIndex, /^# Nothing documentation\n/);
assert.ok(docsIndex.includes(`${canonicalOrigin}${n4})`));
assert.equal(
  await read("/docs/llms.txt", "text/plain", {
    headers: { Accept: "text/markdown" },
  }),
  docsIndex,
  "Documentation index keeps its representation for Markdown requests"
);
assert.ok(
  (await read("/docs/wg.md", "text/markdown")).includes(
    canonicalLink("/docs/wg")
  ),
  "The project index links to the working-group landing in Markdown"
);
checkMarkdownDiscovery(
  "/docs/wg",
  withoutScripts(await read("/docs/wg", "text/html"))
);
assert.match(compact, /# Authoring \.nothing Level 1/);
assert.ok(compact.includes(`${canonicalOrigin}${format}/spec/`));
assert.ok(full.includes(canonicalLink(format)));
assert.ok(siteFull.includes(canonicalLink("/docs/wg")));
assert.ok(siteFull.includes(canonicalLink(n4)));
assert.ok(!full.includes(canonicalLink("/docs/wg")));
assert.match(robots, /User-Agent: \*/i);
assert.match(robots, /^Allow: \/$/m);
assert.doesNotMatch(robots, /^Disallow:[ \t]*\S/im);
assert.ok(robots.includes(`Sitemap: ${canonicalOrigin}/sitemap.xml`));
assert.doesNotMatch(sitemap, /\.(?:plan|tmp)<\/loc>/);
assert.doesNotMatch(
  sitemap,
  /<lastmod>/,
  "Sitemap does not assign build dates to pages"
);

const locations = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map(
  ([, url]) => url
);
assert.equal(
  new Set(locations).size,
  locations.length,
  "Sitemap URLs are unique"
);
for (const path of ["", "/docs", "/docs/wg", n4, timeline]) {
  assert.ok(
    locations.includes(`${canonicalOrigin}${path}`),
    `Sitemap missing ${path || "/"}`
  );
}

const [n4Html, n4Markdown, n4Plain, n4Search] = await Promise.all([
  read(n4, "text/html"),
  read(`${n4}.md`, "text/markdown"),
  checkedResponse(`${n4}/llms.txt`, "text/plain", {
    headers: { Accept: "text/markdown" },
  }),
  search("N4 film authoring"),
]);
const n4Page = withoutScripts(n4Html);
const coverSource =
  "https://github.com/gridaco/nothing/blob/main/n4/examples/route-card/thumbnail.nothing";
assert.ok(n4Page.includes(`rel="canonical" href="${canonicalOrigin}${n4}"`));
assert.ok(n4Page.includes('id="author-a-project-cover"'));
assert.ok(n4Page.includes(`href="${coverSource}"`));
checkMarkdownDiscovery(n4, n4Page);
assert.match(n4Markdown, /^# N4 film authoring\n/);
assert.ok(n4Markdown.includes(canonicalLink(n4)));
assert.ok(n4Markdown.includes(coverSource));
assert.ok(n4Markdown.includes(`${canonicalOrigin}${format}/spec`));
assert.equal(
  n4Plain.headers.get("link"),
  `<${canonicalOrigin}${n4}>; rel="canonical"`
);
assert.equal(await n4Plain.text(), n4Markdown);
assert.equal(
  await read(n4, "text/markdown", { headers: { Accept: "text/markdown" } }),
  n4Markdown
);
assert.ok(n4Search.some(({ url }) => url === n4));

const [timelineHtml, timelineMarkdown] = await Promise.all([
  read(timeline, "text/html"),
  read(`${timeline}.md`, "text/markdown"),
]);
const timelinePage = withoutScripts(timelineHtml);
assert.equal([...timelinePage.matchAll(/<h1\b/g)].length, 1);
assert.ok(timelinePage.includes('id="timeline-markers"'));
assert.ok(
  timelinePage.includes(`rel="canonical" href="${canonicalOrigin}${timeline}"`)
);
assert.ok(n4Page.includes(`href="${timeline}#timeline-markers"`));
assert.ok(timelineMarkdown.includes(canonicalLink(timeline)));
assert.ok(timelineMarkdown.includes("#timeline 0.9"));
checkMarkdownDiscovery(timeline, timelinePage);

for (const location of locations) {
  const url = new URL(location);
  assert.equal(url.origin, canonicalOrigin);
  assert.doesNotMatch(url.pathname, /^\/(?:api|llms\.mdx|og)(?:\/|$)/);
  assert.doesNotMatch(url.pathname, /\.(?:md|txt)$/);
  assert.equal(url.search + url.hash, "");
  if (url.pathname === "/docs" || url.pathname.startsWith("/docs/")) {
    assert.ok(
      docsIndex.includes(`](${location})`),
      `Documentation index missing ${location}`
    );
  }
}
const pages = new Set(
  locations
    .map((location) => new URL(location).pathname)
    .filter((path) => path === format || path.startsWith(`${format}/`))
);
for (const required of [
  "",
  "/spec",
  "/spec/animation",
  "/spec/attached-drawables",
  "/spec/boxed-geometry",
  "/spec/brush-strokes",
  "/spec/contour-trim",
  "/spec/filters",
  "/spec/fonts",
  "/spec/graphics",
  "/spec/still-images",
  "/spec/perspective-camera-optics",
  "/spec/sequences",
  "/spec/skinning",
  "/spec/correctives",
  "/spec/inverse-kinematics",
  "/spec/springs",
  "/spec/shape-keys",
  "/spec/painted-meshes",
  "/spec/draw-order",
  "/spec/poses",
  "/spec/clips",
  "/spec/parameters",
  "/spec/physics",
  "/spec/performances",
  "/spec/spatial",
  "/spec/text",
  "/spec/type-model",
  "/changelog",
  "/implementation-support",
  "/guides/first-scene",
  "/guides/animate-a-property",
  "/guides/paints-and-strokes",
  "/guides/rotate-and-resize",
  "/guides/sequences-and-audio",
  "/guides/editable-text",
  "/reference/rect",
  "/reference/scene",
  "/reference/plane",
  ...[
    "morph",
    "morph-target",
    "skin",
    "drive",
    "combine",
    "ik",
    "spring",
    "input",
    "mesh",
    "warp",
    "pose",
    "clip",
    "action",
    "play",
    "performance",
    "follow",
    "aim",
  ].map((element) => `/reference/${element}`),
]) {
  assert.ok(
    pages.has(format + required),
    `Sitemap missing ${format + required}`
  );
}

const pageByPath = new Map();
const markdownByPath = new Map();
const paths = [...pages];
for (let cursor = 0; cursor < paths.length; cursor += 12) {
  await Promise.all(
    paths.slice(cursor, cursor + 12).map(async (path) => {
      const [response, markdown] = await Promise.all([
        checkedResponse(path, "text/html"),
        read(markdownPath(path), "text/markdown"),
      ]);
      assert.notEqual(response.headers.get("x-robots-tag"), "noindex");
      const html = withoutScripts(await response.text());
      assert.equal(
        [...html.matchAll(/<h1\b/g)].length,
        1,
        `${path} has one page title`
      );
      assert.ok(
        html.includes(`rel="canonical" href="${canonicalOrigin}${path}"`),
        `${path} canonical HTML URL`
      );
      checkMarkdownDiscovery(path, html);
      assert.ok(
        markdown.includes(canonicalLink(path)),
        `${path} canonical Markdown URL`
      );
      assert.ok(
        full.includes(markdown.trimEnd()),
        `${path} complete in scoped export`
      );
      pageByPath.set(path, html);
      markdownByPath.set(path, markdown);
    })
  );
}

function checkFormatLink(from, destination) {
  const url = new URL(destination, canonicalOrigin + from);
  if (url.origin !== canonicalOrigin || !url.pathname.startsWith(format))
    return;
  if ([`${format}/llms.txt`, `${format}/llms-full.txt`].includes(url.pathname))
    return;
  const target = pageByPath.get(url.pathname);
  assert.ok(target, `${from} links to unknown format page ${destination}`);
  if (url.hash) {
    const id = decodeURIComponent(url.hash.slice(1));
    assert.ok(
      target.includes(`id="${id}"`) || target.includes(`name="${id}"`),
      `${from} links to unknown anchor ${destination}`
    );
  }
}

for (const [path, html] of pageByPath) {
  for (const [, href] of html.matchAll(/\bhref="([^"]+)"/g)) {
    if (href.startsWith(format)) checkFormatLink(path, href);
  }
  const markdown = markdownByPath.get(path);
  for (const [, href] of markdown.matchAll(/\]\(([^()\s]+)\)/g)) {
    assert.match(
      href,
      /^[a-z][\w+.-]*:/i,
      `${path} Markdown link must be standalone`
    );
    checkFormatLink(path, href);
  }
}

for (const [index, title] of [
  ["elements", "Elements"],
  ["attributes", "Attributes"],
  ["types", "Abstract types"],
  ["mixins", "Mixins"],
]) {
  const page = `${reference}/${index}`;
  assert.ok(markdownByPath.get(page).startsWith(`# ${title}\n`));
}

const rectangle = `${reference}/rect`;
assert.ok(
  pageByPath
    .get(rectangle)
    .includes("<title>&lt;rect&gt; element | .nothing scene format</title>")
);
assert.ok(
  pageByPath.get(rectangle).includes('id="centered-rectangle-example"')
);
assert.ok(
  markdownByPath.get(`${format}/spec`).includes("Source and names"),
  "Source and diagnostics rule appears in the export"
);
assert.ok(
  pageByPath.get(`${reference}/morph`).includes('id="turn-and-blink-example"'),
  "The morph article shows the independent turn and blink"
);
for (const [element, id] of [
  ["action", "bird-hop"],
  ["play", "bird-hop"],
  ["performance", "bird-pair"],
  ["follow", "ball-tracker"],
  ["aim", "ball-tracker"],
]) {
  assert.ok(
    pageByPath
      .get(`${reference}/${element}`)
      .includes(`href="/format/${id}/source.nothing"`),
    `${element} links to the complete ${id} example`
  );
}
const firstScene = `${format}/guides/first-scene`;
const firstSceneMarkdown = markdownByPath.get(firstScene);
assert.ok(
  firstSceneMarkdown.includes('width="40"'),
  "First-scene journey includes runnable XML"
);
assert.ok(
  firstSceneMarkdown.indexOf("```xml") <
    firstSceneMarkdown.indexOf("## Examples"),
  "First-scene instructions precede its rendered example in Markdown"
);
const firstSceneHTML = pageByPath.get(firstScene);
assert.match(
  firstSceneHTML,
  /Save the complete example below[\s\S]+id="first-scene-example"/,
  "First-scene instructions precede its rendered example in HTML"
);

assert.equal(
  await checkFormatNegotiation(checkedResponse, { expectEdgeHeaders }),
  markdownByPath.get(rectangle)
);
assert.equal(
  await read(`${rectangle}.md`, "text/markdown"),
  markdownByPath.get(rectangle)
);
assert.equal((await request(`/llms.mdx${rectangle}/typo.md`)).status, 404);
assert.equal(
  (await request(markdownPath(`${reference}/does-not-exist`))).status,
  404
);

const manifests = new Map();
for (const [path, html] of pageByPath) {
  const markdown = markdownByPath.get(path);
  for (const content of [withoutScripts(html), markdown]) {
    assert.ok(
      !content.includes("/blob/main/ncf/docs/media/"),
      `${path} renders the website gallery in place of the GitHub preview`
    );
  }
  assert.ok(!markdown.includes("<!-- ncf-example -->"), path);
  for (const [, id] of html.matchAll(
    /href="\/format\/([^/]+)\/source\.nothing"/g
  )) {
    if (!manifests.has(id)) {
      const manifest = JSON.parse(
        await read(`/format/${id}/example.json`, "application/json")
      );
      const source = await checkedResponse(`/format/${id}/source.nothing`);
      const sourceBytes = Buffer.from(await source.arrayBuffer());
      assert.equal(
        createHash("sha256").update(sourceBytes).digest("hex"),
        manifest.sourceSha256
      );
      for (const frame of manifest.frames) {
        const image = await checkedResponse(frame.src, "image/webp");
        assert.ok((await image.arrayBuffer()).byteLength > 0);
      }
      for (const [resource, url] of Object.entries(manifest.downloads ?? {})) {
        const download = await checkedResponse(url);
        const bytes = Buffer.from(await download.arrayBuffer());
        assert.equal(
          createHash("sha256").update(bytes).digest("hex"),
          manifest.resourceSha256[resource]
        );
      }
      manifests.set(id, manifest);
    }
    for (const frame of manifests.get(id).frames) {
      assert.equal(
        withoutScripts(html).split(`src="${frame.src}"`).length - 1,
        1,
        `${path} server renders ${frame.src} once`
      );
      assert.equal(
        markdown.split(`${canonicalOrigin}${frame.src}`).length - 1,
        1,
        `${path} Markdown links to ${frame.src} once`
      );
      assert.ok(markdown.includes(frame.description));
    }
    assert.ok(
      markdown.includes(`${canonicalOrigin}/format/${id}/source.nothing`)
    );
  }
}
const checkedMedia = await readdir(
  new URL("../../ncf/docs/media/", import.meta.url),
  { withFileTypes: true }
);
assert.deepEqual(
  [...manifests.keys()].sort(),
  checkedMedia
    .filter((entry) => entry.isDirectory())
    .map(({ name }) => name)
    .sort(),
  "Every checked gallery has a page and served assets"
);

await checkSearch("fill", [
  ["attributes#fill", "Attribute"],
  ["elements#fill", "Element"],
]);
const tagResults = await checkSearch("<fill>", [["elements#fill", "Element"]]);
assert.ok(
  !tagResults.some(({ content }) => content === "`fill` · Attribute"),
  "An explicit XML tag keeps element lookup distinct from the attribute"
);
await checkSearch("action", [
  ["attributes#action", "Attribute"],
  ["elements#action", "Element"],
]);
await checkSearch("fade-in", [["attributes#fade-in", "Attribute"]]);
await checkSearch("anchor-u", [["attributes#anchor-u", "Attribute"]]);
await checkSearch("attributeName", [["attributes#attributename", "Attribute"]]);
await checkSearch("width", [["attributes#width", "Attribute"]]);
await checkSearch("value", [["attributes#value", "Attribute"]]);
await checkSearch("text.value", [["attributes#textvalue", "Animation target"]]);
const generalResults = await search("rotate or resize");
assert.ok(
  generalResults.some(
    ({ url }) => url === `${format}/guides/rotate-and-resize`
  ),
  "Full-text search finds the rotation and resize guide"
);

console.log(
  `Format smoke check passed for ${pages.size} pages, ${manifests.size} rendered examples, and HTML, Markdown, text exports, and search.`
);

// Exercise the same URLs a reader gets, including a project with a source
// dependency and another with painted layers outside its checkout folder.
const { films, n4Pages } = await import("../lib/n4-examples.ts");
const { unzipSync } = await import("fflate");
const n4Full = await read(`${n4}/llms-full.txt`, "text/plain", {
  headers: { Accept: "text/markdown" },
});
assert.doesNotMatch(n4Full, /__img\d+|\]\(\.{0,2}\//);
assert.doesNotMatch(docsIndex, /\[<[\w-]+>\]\(/);
assert.ok(docsIndex.includes("[`<performance>`]("));

const gallery = canonicalOrigin + n4 + "/examples";
const filmPages = films.map(({ id }) => `${gallery}/${id}`);
assert.deepEqual(
  locations.filter((url) => url.startsWith(gallery + "/")).sort(),
  [...filmPages].sort(),
  "Only the selected films belong in the gallery sitemap"
);
assert.equal((await search("N4 examples"))[0]?.url, n4 + "/examples");

for (const page of n4Pages) {
  const path = n4 + page.path;
  const canonical = canonicalOrigin + path;
  const html = await read(path, "text/html");
  const body = withoutScripts(html);
  const markdown = await read(path + ".md", "text/markdown");
  const negotiated = await read(path, "text/markdown", {
    headers: { Accept: "text/markdown" },
  });
  assert.equal(negotiated, markdown, path);
  assert.ok(locations.includes(canonical), path);
  assert.ok(body.includes(`rel="canonical" href="${canonical}"`), path);
  assert.ok(body.includes(`property="og:url" content="${canonical}"`), path);
  assert.ok(
    body.includes('name="twitter:card" content="summary_large_image"'),
    path
  );
  assert.doesNotMatch(body, /name="robots" content="[^"]*noindex/);
  checkMarkdownDiscovery(path, body);
  assert.ok(markdown.includes(canonicalLink(path)), path);
  assert.ok(
    markdown.includes("github.com/gridaco/nothing/blob/main/" + page.repo),
    path
  );
  assert.ok(
    n4Full.includes(markdown.trimEnd()) &&
      siteFull.includes(markdown.trimEnd()),
    path
  );
  if (page.path) {
    const json = JSON.parse(
      html.match(
        /<script type="application\/ld\+json">([^<]+)<\/script>/
      )?.[1] ?? "null"
    );
    assert.equal(json?.url, canonical, path);
    if (canonical === gallery || filmPages.includes(canonical)) {
      const response = await checkedResponse(
        `/og${path}/image.png`,
        "image/png"
      );
      const share = Buffer.from(await response.arrayBuffer());
      assert.equal(share.readUInt32BE(16), 1200);
      assert.equal(share.readUInt32BE(20), 630);
    }
    if (canonical === gallery) {
      assert.deepEqual(
        json.mainEntity.itemListElement.map(({ url }) => url),
        filmPages,
        "The gallery and its structured data must list the same films"
      );
      assert.deepEqual(
        [...body.matchAll(/data-film="([^"]+)"/g)].map(([, id]) => id),
        films.map(({ id }) => id)
      );
      for (const film of films) {
        assert.ok(markdown.includes(`${gallery}/${film.id})`));
        assert.ok(markdown.includes(`${canonicalOrigin}/n4/${film.id}.zip)`));
      }
    }
  }
  for (const [, href] of markdown.matchAll(/\]\(([^()\s]+)\)/g)) {
    checkFormatLink(path, href);
    const url = new URL(href);
    if (url.origin === canonicalOrigin && url.pathname.startsWith(n4 + "/")) {
      assert.ok(locations.includes(canonicalOrigin + url.pathname), href);
    }
  }
  if (page.path === "/character-motion") {
    for (const frame of [12, 18])
      assert.ok(markdown.includes(`${canonicalOrigin}/n4/pip/${frame}.webp`));
  }
}

for (const id of ["pip", "trials", ...films.map((film) => film.id)]) {
  const root = `/n4/${id}`;
  const film = films.find((f) => f.id === id);
  const bytes = async (url) =>
    Buffer.from(await (await checkedResponse(url)).arrayBuffer());
  const files = unzipSync(await bytes(root + ".zip"));
  assert.ok(n4Full.includes(canonicalOrigin + root + ".zip"));
  const folder = id === "trials" ? "trials/moonrise" : id;
  assert.ok(
    files[folder + "/composition.timeline"] && files[id + "/README.md"]
  );
  if (id === "trials") assert.ok(files["trials/glowtip.nothing"]);
  for (const [name, content] of Object.entries(files)) {
    assert.ok(name.startsWith(id + "/") && !name.includes(".."), name);
    const relative = name.slice(id.length + 1);
    assert.deepEqual(await bytes("/n4/" + name), Buffer.from(content), name);
    if (relative.endsWith(".nothing")) {
      for (const [, ref] of Buffer.from(content)
        .toString()
        .matchAll(/\bhref="([^"]+)"/g)) {
        assert.ok(
          files[name.slice(0, name.lastIndexOf("/") + 1) + ref],
          `${name} needs ${ref}`
        );
      }
    }
  }
  const readme = Buffer.from(files[id + "/README.md"]).toString();
  assert.doesNotMatch(readme, /\]\(\.\.\//);
  assert.match(readme, /CC0 1\.0/);
  if (!film) continue;
  const page = n4 + "/examples/" + id;
  const source = Buffer.from(files[id + "/" + film.source]).toString();
  assert.equal(source.split(film.original).length, 2, id);
  if (id === "arcade") {
    assert.match(source, /<morph id="pitch"/);
    assert.equal(
      Object.keys(files).filter((name) => name.startsWith("arcade/art/"))
        .length,
      51,
      "The gallery must serve the 51 painted parts of Arcade V3"
    );
  }
  assert.ok(
    readme.includes(film.edited) && readme.includes(String(film.frame)),
    id
  );
  for (const name of ["poster.webp", "edit.webp", "preview.mp4"]) {
    const url = `${root}/${name}`;
    assert.ok(n4Full.includes(canonicalOrigin + url), url);
    const media = await bytes(url);
    assert.deepEqual(
      media,
      await readFile(
        new URL(`../../n4/docs/media/${id}/${name}`, import.meta.url)
      ),
      url
    );
    if (name.endsWith(".webp"))
      assert.deepEqual(media, Buffer.from(files[id + "/review/" + name]));
  }
  assert.equal((await search(film.title))[0]?.url, page);
}
for (const term of [
  "character rig",
  "character motion",
  "animate a character",
  "Pip",
]) {
  assert.equal((await search(term))[0]?.url, n4 + "/character-motion", term);
}
console.log(
  `N4 smoke check passed for ${n4Pages.length} pages, ${films.length} films, tutorial, project archives, metadata and search.`
);
