import { fileURLToPath } from "node:url";
import { createMDX } from "fumadocs-mdx/next";

const withMDX = createMDX();

/** @type {import('next').NextConfig} */
const config = {
  reactStrictMode: true,
  // Fumadocs compiles the working-group collection from the repository root.
  turbopack: { root: fileURLToPath(new URL("../", import.meta.url)) },
  experimental: {
    useTypeScriptCli: true,
    // Avoid spawning a child for every static path request in the SDK
    // preview. On macOS the dev server can fail that fork with EBADF.
    workerThreads:
      process.env.NODE_ENV === "development" &&
      process.env.SDK_DOCS_PREVIEW === "1",
  },
};

export default withMDX(config);
