import assert from "node:assert/strict";
import { readFile, realpath } from "node:fs/promises";
import { unzipSync } from "fflate";
import { manual } from "../../sdk/tools/docs/manual.mjs";

const origin = "http://127.0.0.1:" + (process.env.SDK_SMOKE_PORT || "3419");
const preview = process.env.SDK_DOCS_PREVIEW === "1";
const base = "/docs/sdk";
const { docs, examples, downloads } = manual(
  await realpath(new URL("../../sdk/docs", import.meta.url))
);
const pages = [
  base,
  ...[...docs.keys()]
    .filter((p) => p.endsWith(".md") && p !== "index.md")
    .map((p) => base + "/" + p.slice(0, -3)),
];
const assets = [...downloads.keys()];
for (const { folder, archive } of examples.values()) {
  if (archive) assets.push(folder + "/" + archive);
}

async function get(path, status = 200, accept = "*/*") {
  const response = await fetch(origin + path, {
    headers: { Accept: accept },
    redirect: "error",
    signal: AbortSignal.timeout(15000),
  });
  assert.equal(response.status, status, path);
  return path.endsWith(".zip")
    ? Buffer.from(await response.arrayBuffer())
    : response.text();
}

function checkLink(html, markdown, file) {
  const url = "/sdk/" + file;
  assert.ok(markdown.includes("https://nothing.graphics" + url), url);
  const link = [...html.matchAll(/<a\b[^>]*>/g)].find(([tag]) =>
    tag.includes('href="' + url + '"')
  );
  assert.ok(link && /\bdownload\b/.test(link[0]), url);
}

// The copy button reads the text of the pre, including the inactive tab.
// Compare it independently of the Markdown export and download.
function codeBlocks(html) {
  return [...html.matchAll(/<pre\b[^>]*>([\s\S]*?)<\/pre>/g)].map(([, pre]) =>
    pre
      .replace(/<[^>]*>/g, "")
      .replaceAll("&quot;", '"')
      .replaceAll("&#x27;", "'")
      .replaceAll("&lt;", "<")
      .replaceAll("&gt;", ">")
      .replaceAll("&amp;", "&")
      .trimEnd()
  );
}

async function guideDelivery(
  html,
  markdown,
  { folder, programs, archive, inputs }
) {
  const copied = codeBlocks(html);
  const tabs = [
    ...html.matchAll(/<button\b[^>]*role="tab"[^>]*>(.*?)<\/button>/gs),
  ].map(([, label]) => label.replace(/<[^>]*>/g, "").trim());
  assert.deepEqual(
    tabs,
    programs.length === 1 ? [] : ["Python", "TypeScript"],
    folder
  );
  if (programs.length === 1) {
    assert.match(markdown, /Python only/);
    assert.doesNotMatch(markdown, /```typescript\b/);
  }
  assert.doesNotMatch(markdown, /main\.mjs|```javascript\b/);
  for (const input of inputs) {
    const path = folder + "/" + input;
    checkLink(html, markdown, path);
    assert.equal(await get("/sdk/" + path), downloads.get(path), path);
  }
  let unpacked;
  if (archive) {
    checkLink(html, markdown, folder + "/" + archive);
    unpacked = unzipSync(await get("/sdk/" + folder + "/" + archive));
    assert.deepEqual(
      Object.keys(unpacked).sort(),
      programs.flatMap((p) => p.files).sort()
    );
  }
  for (const { syntax, files } of programs) {
    for (const file of files) {
      const path = folder + "/" + file;
      const source = downloads.get(path);
      checkLink(html, markdown, path);
      assert.ok(copied.includes(source.trimEnd()), "Copy code for " + path);
      assert.equal(await get("/sdk/" + path), source, path);
      assert.ok(
        markdown.includes("```" + syntax + ' title="' + file + '"\n' + source),
        path
      );
      if (unpacked)
        assert.deepEqual(
          Buffer.from(unpacked[file]),
          Buffer.from(source),
          path
        );
    }
  }
}

for (const path of ["/docs/llms.txt", "/llms-full.txt", "/sitemap.xml"]) {
  const body = await get(path);
  for (const page of pages)
    assert.equal(
      body.includes("https://nothing.graphics" + page),
      preview,
      path + " " + page
    );
}
const search = async (q) =>
  JSON.parse(await get("/api/search?query=" + encodeURIComponent(q)));
if (!preview) {
  for (const path of [
    ...pages,
    ...pages.map((p) => p + ".md"),
    base + "/llms.txt",
    base + "/llms-full.txt",
    ...assets.map((file) => "/sdk/" + file),
  ]) {
    await get(path, 404);
  }
  for (const term of ["set_key", "slip", ...examples.keys()]) {
    assert.ok(
      !(await search(term)).some(({ url }) => url.startsWith(base)),
      term
    );
  }
} else {
  const full = await get(base + "/llms-full.txt", 200, "text/plain");
  const index = await get(base + "/llms.txt", 200, "text/plain");
  const cookbook = await readFile(
    new URL("../../sdk/python/README.md", import.meta.url),
    "utf8"
  );
  const blocks = [...cookbook.matchAll(/^```(?:python|py)\n([\s\S]*?)^```/gm)];
  assert.ok(blocks.length > 0);
  for (const [, code] of blocks)
    assert.ok(full.includes(code.trimEnd()), code.slice(0, 80));
  assert.doesNotMatch(full, /&#x2A;\*/);
  const documents = new Map();
  const htmlAt = (path) => {
    if (!documents.has(path)) documents.set(path, get(path));
    return documents.get(path);
  };
  assert.ok(
    (await htmlAt(base + "/recipes/projects")).includes(
      'id="edit-a-saved-shot-with-nothing"'
    ),
    "the saved-shot recipe links to the Nothing walkthrough"
  );
  for (const page of pages) {
    const html = await htmlAt(page);
    const markdown = await get(page + ".md");
    assert.equal(await get(page, 200, "text/markdown"), markdown);
    assert.ok(full.includes(markdown.trim()), page);
    assert.ok(index.includes("https://nothing.graphics" + page), page);
    assert.ok(
      html.includes('href="https://nothing.graphics' + page + '"'),
      page
    );
    if (page.startsWith(base + "/guides/")) {
      const slug = page.split("/").at(-1);
      await guideDelivery(html, markdown, examples.get(slug));
      assert.equal((await search(slug))[0]?.url, page);
    }
    for (const [, path, anchor] of markdown.matchAll(
      /\]\(https:\/\/nothing\.graphics(\/docs\/sdk[^)#]*)(?:#([\w-]+))?\)/g
    )) {
      assert.ok(pages.includes(path), path);
      if (anchor)
        assert.ok(
          (await htmlAt(path)).includes('id="' + anchor + '"'),
          path + "#" + anchor
        );
    }
  }
  for (const [query, target] of [
    ["set_key", "python#trackset_key"],
    ["Track.setKey", "js#tracksetkey"],
    ["Placement.replace_window", "python#placementreplace_window"],
    ["Sequence.replaceWindow", "js#sequencereplacewindow"],
    ["Brush.spacing", "python-paint#brushspacing"],
    ["Circle.opacity", "python-transform#groupopacity"],
    ["Timeline.replace_source", "python-timeline#timelinereplace_source"],
    ["resolveRuntime", "js-runtime#resolveruntime"],
  ]) {
    const url = base + "/reference/" + target;
    assert.equal((await search(query))[0]?.url, url);
    const [page, id] = url.split("#");
    assert.ok((await get(page)).includes('id="' + id + '"'), url);
  }
  const slip = new Set((await search("slip")).map((hit) => hit.url));
  for (const lang of ["python", "js"]) {
    for (const owner of ["sequence", "placement"]) {
      const url = base + "/reference/" + lang + "#" + owner + "slip";
      assert.ok(slip.has(url), url);
    }
  }
}
console.log(preview ? "SDK preview delivery verified" : "SDK preview excluded");
