import { fileURLToPath } from "node:url";
import { createMDX } from "fumadocs-mdx/next";

const withMDX = createMDX();

const renamedWorkingGroupPages = [
  "consolidation/n0-join-point",
  "format/n0-xml",
  "format/n0-xml-addressing",
  "format/n0-xml-animation",
  "format/n0-xml-component-parameters",
  "format/n0-xml-component-slots",
  "format/n0-xml-modules",
  "format/n0-xml-properties",
];

/** @type {import('next').NextConfig} */
const config = {
  reactStrictMode: true,
  redirects() {
    return renamedWorkingGroupPages.flatMap((slug) => {
      const oldPath = `/docs/wg/${slug}`;
      const newPath = oldPath.replace("/n0-", "/n2-");
      return [
        { source: oldPath, destination: newPath, permanent: true },
        {
          source: `${oldPath}.md`,
          destination: `${newPath}.md`,
          permanent: true,
        },
        {
          source: `/llms.mdx${oldPath}/content.md`,
          destination: `/llms.mdx${newPath}/content.md`,
          permanent: true,
        },
      ];
    });
  },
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
