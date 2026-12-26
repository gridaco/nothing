import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  cp,
  mkdir,
  mkdtemp,
  readFile,
  rm,
  symlink,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { unzipSync } from "fflate";

const repository = fileURLToPath(new URL("../../", import.meta.url));

// The files a deployment receives. Staging from this list catches an input
// that exists in the checkout but is missing from the production build.
function deployedFiles() {
  const list = (...args) =>
    execFileSync("git", ["ls-files", "-z", ...args, "--", "sdk", "ncf"], {
      cwd: repository,
      encoding: "utf8",
    })
      .split("\0")
      .filter(Boolean);
  const ignored = new Set(
    list("--cached", "--ignored", "--exclude-from=.vercelignore")
  );
  return list().filter((path) => !ignored.has(path));
}

test("The SDK manual builds from deployed files and rejects unreviewed inputs", async (t) => {
  const root = await mkdtemp(join(tmpdir(), "sdk-site-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const website = join(root, "www");
  const script = "www/scripts/prepare-sdk.mjs";
  const stage = (env = {}) =>
    execFileSync(process.execPath, [join(root, script)], {
      cwd: website,
      env: {
        ...process.env,
        SDK_DOCS_API: "",
        ...env,
      },
      stdio: "pipe",
    });
  const example = join(root, "sdk/docs/examples/first-cut");
  const source = join(example, "main.ts");
  const guide = join(website, "content/docs/sdk/guides/first-cut.md");
  const asset = join(website, "public/sdk/examples/first-cut/main.ts");

  await mkdir(join(website, "content/docs"), { recursive: true });
  await symlink(
    new URL("../node_modules", import.meta.url),
    join(website, "node_modules"),
    "junction"
  );
  const bird = "ncf/docs/media/bird-pair/bird-hop.nothing";
  const deployed = deployedFiles();
  assert.ok(deployed.includes(bird));
  const sdkFiles = deployed.filter((path) => path.startsWith("sdk/"));
  for (const path of [script, bird, ...sdkFiles]) {
    await mkdir(dirname(join(root, path)), { recursive: true });
    await cp(join(repository, path), join(root, path));
  }
  await writeFile(join(root, "sdk/docs/guides/private.plan.md"), "local notes");
  // A new guide should appear without another hand-edited index or language list.
  await cp(example, join(root, "sdk/docs/examples/alternate"), {
    recursive: true,
  });
  const reuse = join(root, "sdk/docs/examples/alternate/example.json");
  await writeFile(reuse, JSON.stringify({ verify: "first-cut" }));
  await writeFile(
    join(root, "sdk/docs/guides/alternate.md"),
    "---\ntitle: Another take\n---\n\n[Run](../examples/alternate/)\n"
  );
  stage();
  const staged = join(website, "content/docs/sdk");
  // The SDK section opens the landing page without a duplicate sidebar item.
  const navigation = JSON.parse(
    await readFile(join(staged, "meta.json"), "utf8")
  );
  assert.deepEqual(navigation, {
    title: "SDK",
    pages: ["guides", "reference", "recipes"],
  });
  const landing = await readFile(join(staged, "index.md"), "utf8");
  assert.match(landing, /Start with a shot/);
  const book = join(root, "sdk/python/README.md");
  const originalBook = await readFile(book, "utf8");
  await writeFile(book, originalBook + "\n[Broken](#missing-section)\n");
  assert.throws(() => stage(), /Unknown Python recipe anchor/);
  await writeFile(book, originalBook);
  const guidePath = join(root, "sdk/docs/guides/first-cut.md");
  const originalGuide = await readFile(guidePath, "utf8");
  await writeFile(
    guidePath,
    originalGuide.replace("calls: ", "calls: Scene.missing, ")
  );
  assert.throws(() => stage(), /unknown calls Scene.missing/);
  await writeFile(guidePath, originalGuide);
  for (const path of ["index.md", "reference/js.md", "reference/python.md"]) {
    assert.match(
      await readFile(join(staged, path), "utf8"),
      /Another take\]\(\/docs\/sdk\/guides\/alternate\)/
    );
  }
  assert.ok(
    (await readFile(join(staged, "guides/alternate.md"), "utf8")).includes(
      "main.ts"
    )
  );
  await writeFile(reuse, JSON.stringify({ verify: "../first-cut" }));
  assert.throws(() => stage(), /expected a guide name/);
  await writeFile(reuse, JSON.stringify({ asset: "../private.nothing" }));
  assert.throws(() => stage(), /unknown drawing input/);
  await writeFile(reuse, JSON.stringify({ language: "python" }));
  assert.throws(() => stage(), /requires exactly/);
  await writeFile(reuse, JSON.stringify({ verify: "first-cut" }));
  const original = await readFile(source, "utf8");
  assert.equal(await readFile(asset, "utf8"), original);
  assert.ok((await readFile(guide, "utf8")).includes(original));
  await assert.rejects(
    readFile(join(website, "content/docs/sdk/guides/private.plan.md")),
    { code: "ENOENT" }
  );

  const peach = join(website, "public/sdk/examples/peach");
  const manifest = join(root, "sdk/docs/examples/peach/example.json");
  const spec = JSON.parse(await readFile(manifest, "utf8"));
  const bundle = join(peach, "peach.zip");
  const first = await readFile(bundle);
  assert.deepEqual(Object.keys(unzipSync(first)).sort(), [
    "_short.py",
    "peach.py",
  ]);
  for (const change of [
    { source: "python/examples/../private.py" },
    { companions: ["../../private.py"] },
    { companions: ["_short.py", "_short.py"] },
    { runs: [["../output"]] },
  ]) {
    await writeFile(manifest, JSON.stringify({ ...spec, ...change }));
    assert.throws(() => stage(), /example.json/);
  }
  await writeFile(manifest, JSON.stringify(spec));
  const helper = join(root, "sdk/python/examples/_short.py");
  const content = await readFile(helper, "utf8");
  await rm(helper);
  assert.throws(() => stage(), /_short.py/);
  assert.deepEqual(await readFile(bundle), first);
  await symlink(join(peach, "_short.py"), helper);
  assert.throws(() => stage(), /Unexpected link/);
  await rm(helper);
  await writeFile(helper, content);
  stage();
  assert.deepEqual(await readFile(bundle), first);
  await writeFile(helper, content + "# revised\n");
  stage({ SDK_DOCS_API: join(root, "sdk/docs/generated/api.json") });
  const changed = unzipSync(await readFile(bundle));
  assert.equal(
    Buffer.from(changed["_short.py"]).toString(),
    content + "# revised\n"
  );

  await rm(source);
  assert.throws(() => stage(), /requires exactly/);
  await symlink(asset, source);
  assert.throws(() => stage(), /Unexpected link/);
  assert.equal(await readFile(asset, "utf8"), original);
  await rm(source);
  await writeFile(source, original + "// revised\n");
  stage({ SDK_DOCS_API: join(root, "sdk/docs/generated/api.json") });
  assert.equal(await readFile(asset, "utf8"), original + "// revised\n");
  // Missing sources fail the build instead of quietly dropping the manual.
  await rm(join(root, "sdk/docs"), { recursive: true });
  assert.throws(() => stage(), /ENOENT/);
});

test("Deployments rebuild SDK pages from sources and leave out SDK code", async () => {
  const rules = (
    await readFile(new URL("../../.vercelignore", import.meta.url), "utf8")
  ).split("\n");
  for (const path of [
    "/www/content/docs/sdk",
    "/www/public/sdk",
    "/www/.sdk-staging-*",
  ]) {
    assert.ok(rules.includes(path), path);
  }
  const deployed = deployedFiles();
  for (const path of ["sdk/python/src/", "sdk/js/", "sdk/parity/"])
    assert.ok(!deployed.some((file) => file.startsWith(path)), path);
});
