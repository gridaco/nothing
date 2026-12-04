import { cp, lstat, mkdir, mkdtemp, rename, rm } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const media = fileURLToPath(new URL("../../ncf/docs/media", import.meta.url));
const website = fileURLToPath(new URL("../", import.meta.url));
const publicDir = join(website, "public");
const destination = join(publicDir, "format");

await mkdir(publicDir, { recursive: true });
if (!(await lstat(publicDir)).isDirectory()) {
  throw new Error(`Expected a directory at ${publicDir}`);
}

const staging = await mkdtemp(join(website, ".format-staging-"));
try {
  const bundle = join(staging, "format");
  await cp(media, bundle, { recursive: true });
  if (!(await lstat(bundle)).isDirectory()) {
    throw new Error(`Expected a directory at ${media}`);
  }
  await rm(destination, { recursive: true, force: true });
  await rename(bundle, destination);
} finally {
  await rm(staging, { recursive: true, force: true });
}
