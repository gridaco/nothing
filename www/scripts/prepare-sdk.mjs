import {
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

const www = await realpath(join(import.meta.dirname, ".."));
const articles = join(www, "content/docs/sdk");
const assets = join(www, "public/sdk");

// Preserve the watched directories on ordinary saves. Changes to the set
// of pages or downloads fall through to a full replacement.
async function refresh(path, staged, files) {
  if (!process.env.SDK_DOCS_API) return false;
  const current = await readdir(path, {
    recursive: true,
    withFileTypes: true,
  }).catch((error) => {
    if (error.code !== "ENOENT") throw error;
    return [];
  });
  const paths = new Set(
    current
      .filter((file) => file.isFile())
      .map((file) => join(file.parentPath, file.name))
  );
  if (
    paths.size !== files.size ||
    [...files.keys()].some((file) => !paths.has(join(path, file)))
  )
    return false;
  if ((await realpath(path)) !== path)
    throw new Error("Unexpected SDK staging path " + path);
  for (const [file, content] of files) {
    const target = join(path, file);
    if (!(await readFile(target)).equals(Buffer.from(content)))
      await rename(join(staged, file), target);
  }
  return true;
}

for (const parent of [dirname(articles), dirname(assets)]) {
  await mkdir(parent, { recursive: true });
  if ((await realpath(parent)) !== parent)
    throw new Error("Unexpected SDK staging path " + parent);
}

// A production checkout may lack the entire SDK. Clear a previous preview
// before Fumadocs discovers pages, including those outside the sidebar.
if (process.env.SDK_DOCS_PREVIEW !== "1" || process.env.VERCEL) {
  for (const path of [articles, assets])
    await rm(path, { recursive: true, force: true });
} else {
  const { manual } = await import("../../sdk/tools/docs/manual.mjs");
  const api = process.env.SDK_DOCS_API
    ? JSON.parse(await readFile(process.env.SDK_DOCS_API, "utf8"))
    : undefined;
  const { docs, downloads, examples } = manual(join(www, "../sdk/docs"), api);
  for (const { folder, archive, programs } of examples.values()) {
    if (!archive) continue;
    const { zipSync } = await import("fflate");
    const files = {};
    for (const { files: names } of programs) {
      for (const name of names) {
        files[name] = Buffer.from(downloads.get(folder + "/" + name));
      }
    }
    downloads.set(
      folder + "/" + archive,
      zipSync(files, { mtime: new Date(2000, 0, 1) })
    );
  }
  const staging = await mkdtemp(join(www, ".sdk-staging-"));
  try {
    const groups = [
      [docs, "articles", articles],
      [downloads, "downloads", assets],
    ];
    for (const [files, name] of groups) {
      for (const [path, content] of files) {
        const dest = join(staging, name, path);
        await mkdir(dirname(dest), { recursive: true });
        await writeFile(dest, content);
      }
    }
    for (const [files, name, path] of groups) {
      if (await refresh(path, join(staging, name), files)) continue;
      await rm(path, { recursive: true, force: true });
      await rename(join(staging, name), path);
    }
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}
