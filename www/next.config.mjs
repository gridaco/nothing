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
  },
};

export default withMDX(config);
