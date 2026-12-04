import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { formatRepositoryUrl } from "./format-links";
import { siteOrigin } from "./shared";

type FormatExampleManifest = {
  id: string;
  description?: string;
  source: string;
  resourceSha256: Record<string, string>;
  renderer: string;
  fontBindings?: { binding: string; path: string }[];
  downloads?: Record<string, string>;
  viewport: { width: number; height: number };
  xml: string;
  frames: {
    frame: number;
    time?: string;
    label: string;
    description: string;
    src: string;
  }[];
};

export const formatExampleTitle = "Examples";

export function getFormatExample(id: string) {
  if (!/^[a-z][a-z0-9-]*$/.test(id)) {
    throw new Error(`Invalid format example ID ${id}`);
  }
  // These are the same manifests served alongside the checked WebPs.
  const manifest = JSON.parse(
    readFileSync(
      join(process.cwd(), "public/format", id, "example.json"),
      "utf8"
    )
  ) as FormatExampleManifest;
  return {
    ...manifest,
    anchor: `${manifest.id}-example`,
    sourceUrl: formatRepositoryUrl(manifest.source),
    sourceDownload: `/format/${id}/source.nothing`,
    sourceFilename: basename(manifest.source),
    resources: Object.keys(manifest.resourceSha256).map((path) => ({
      path,
      url: manifest.downloads?.[path] ?? formatRepositoryUrl(path),
      binding: manifest.fontBindings?.find((font) => font.path === path)
        ?.binding,
    })),
  };
}

export type FormatExample = ReturnType<typeof getFormatExample>;

export function getFormatExampleMarkdown(example: FormatExample) {
  const frames = example.frames.map(
    ({ label, description, src, time }) =>
      `- [${label}](${siteOrigin}${src})${time ? ` at ${time}` : ""}. ${description}`
  );
  const resources = example.resources.map(
    ({ path, url, binding }) =>
      `- [${path}](${new URL(url, siteOrigin).href})${binding ? ` for \`${binding}\`` : ""}`
  );

  const xml = example.xml ? `\n\n\`\`\`xml\n${example.xml}\n\`\`\`` : "";
  return `## ${formatExampleTitle}

${example.description ? `${example.description}\n\n` : ""}[Download the complete .nothing source](${siteOrigin}${example.sourceDownload}) · [Source on GitHub](${example.sourceUrl})

Rendered with ${example.renderer} at ${example.viewport.width} × ${example.viewport.height}.

${resources.length ? `Bound resources\n\n${resources.join("\n")}\n\n` : ""}${frames.join("\n")}${xml}

`;
}
