import {
  docs,
  formatGuides,
  formatReference,
  formatResources,
  formatSpec,
  timelineSpec,
  workingGroup,
} from "collections/server";
import { loader } from "fumadocs-core/source";
import { toFumadocsSource } from "fumadocs-mdx/runtime/server";
import { lucideIconsPlugin } from "fumadocs-core/source/lucide-icons";
import { filmPages, films, filmAt } from "./film-examples";
import { posix } from "node:path";
import { getFormatExample, getFormatExampleMarkdown } from "./format-examples";
import { formatResourceFiles, timelineSpecPath } from "./format-links";
import {
  docsContentRoute,
  docsImageRoute,
  docsRoute,
  formatRoute,
  gitConfig,
  filmDocsRoute,
  repositoryUrl,
  siteOrigin,
} from "./shared";

const specSource = formatSpec.toFumadocsSource({ baseDir: "format/spec" });
specSource.files = specSource.files.map((file) =>
  file.path === "format/spec/README.md"
    ? { ...file, path: "format/spec/index.md" }
    : file
);

const resourcesSource = toFumadocsSource(formatResources, []);
resourcesSource.files = resourcesSource.files.map((file) => ({
  ...file,
  path: `format/${formatResourceFiles[file.path].slug}.md`,
}));

const timelineSource = timelineSpec.toFumadocsSource();
timelineSource.files = timelineSource.files.map((file) => ({
  ...file,
  path: "timeline.md",
}));

// See https://fumadocs.dev/docs/headless/source-api for more info
export const source = loader({
  baseUrl: docsRoute,
  source: {
    root: docs.toFumadocsSource(),
    formatSpec: specSource,
    formatResources: resourcesSource,
    formatGuides: formatGuides.toFumadocsSource({ baseDir: "format/guides" }),
    formatReference: formatReference.toFumadocsSource({
      baseDir: "format/reference",
    }),
    timelineSpec: timelineSource,
    workingGroup: workingGroup.toFumadocsSource({ baseDir: "wg" }),
  },
  plugins: [lucideIconsPlugin()],
});

type DocPage = (typeof source)["$inferPage"];

export function isFormatPage(page: DocPage) {
  return page.url === formatRoute || page.url.startsWith(`${formatRoute}/`);
}

export function getFormatPageExample(page: DocPage) {
  const id =
    page.type === "formatGuides" || page.type === "formatReference"
      ? page.data.referenceExample
      : undefined;
  if (id) {
    const example = getFormatExample(id);
    // The first-scene guide already displays these exact source bytes inline.
    return page.url === `${formatRoute}/guides/first-scene`
      ? { ...example, xml: "" }
      : example;
  }
}

export function getPageGitHubPath(page: DocPage) {
  if (page.slugs[0] === "sdk") {
    if (page.slugs[1] === "recipes") return "sdk/python/README.md";
    return page.slugs[1] === "reference"
      ? "sdk/docs/generated/api.json"
      : page.path.replace(/^sdk\//, "sdk/docs/");
  }
  const filmPage = filmPages.find((p) => filmDocsRoute + p.path === page.url);
  if (filmPage) return filmPage.repo;
  if (page.type === "timelineSpec") return timelineSpecPath;
  if (page.type === "formatResources") {
    const resource = Object.entries(formatResourceFiles).find(
      ([, { slug }]) => slug === page.slugs.at(-1)
    );
    if (!resource) throw new Error(`Unknown format resource ${page.path}`);
    return `ncf/${resource[0]}`;
  }
  if (page.type === "workingGroup") {
    return `docs/${page.path}`;
  }
  if (page.type === "formatSpec") {
    return page.path === "format/spec/index.md"
      ? "ncf/spec/README.md"
      : page.path.replace("format/spec/", "ncf/spec/");
  }
  if (page.type === "formatGuides" || page.type === "formatReference") {
    return page.path.replace("format/", "ncf/docs/");
  }

  return `www/content/docs/${page.path}`;
}

export function resolvePageHref(
  page: (typeof source)["$inferPage"],
  href: string
) {
  if (href.startsWith(`${siteOrigin}/`)) {
    const local = href.slice(siteOrigin.length);
    if (local.startsWith(`${page.url}#`)) return local.slice(page.url.length);
    return local;
  }
  const resolved = source.resolveHref(href, page);
  if (resolved !== href || !/^\.{1,2}\//.test(href)) return resolved;

  const hashIndex = href.indexOf("#");
  const hash = hashIndex === -1 ? "" : href.slice(hashIndex);
  const pathWithQuery = hashIndex === -1 ? href : href.slice(0, hashIndex);
  const queryIndex = pathWithQuery.indexOf("?");
  const query = queryIndex === -1 ? "" : pathWithQuery.slice(queryIndex);
  const targetPath =
    queryIndex === -1 ? pathWithQuery : pathWithQuery.slice(0, queryIndex);
  const suffix = `${query}${hash}`;

  const candidates: string[] = [];
  if (targetPath.endsWith("/")) {
    candidates.push(`${targetPath}index.md`);
  } else if (posix.extname(targetPath) === "") {
    candidates.push(`${targetPath}.md`, `${targetPath}/index.md`);
  }

  for (const candidate of candidates) {
    const candidateHref = `${candidate}${suffix}`;
    const candidateResolved = source.resolveHref(candidateHref, page);
    if (candidateResolved !== candidateHref) return candidateResolved;
  }

  if (page.type !== "workingGroup") return href;

  const repoPath = posix.normalize(
    posix.join(posix.dirname(getPageGitHubPath(page)), targetPath)
  );
  if (repoPath === ".." || repoPath.startsWith("../")) return href;

  const kind =
    targetPath.endsWith("/") || posix.extname(targetPath) === ""
      ? "tree"
      : "blob";
  const encodedPath = repoPath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");

  return `https://github.com/${gitConfig.user}/${gitConfig.repo}/${kind}/${gitConfig.branch}/${encodedPath}${suffix}`;
}

export function getPageImage(page: (typeof source)["$inferPage"]) {
  const segments = [...page.slugs, "image.png"];

  return {
    segments,
    url: `${docsImageRoute}/${segments.join("/")}`,
  };
}

export function getPageMarkdownUrl(page: (typeof source)["$inferPage"]) {
  const segments = [...page.slugs, "content.md"];

  return {
    segments,
    url: `${docsContentRoute}/${segments.join("/")}`,
  };
}

function filmMediaMarkdown(url: string) {
  if (url === `${filmDocsRoute}/character-motion`) {
    return `[Download the Pip project](${siteOrigin}/film/pip.zip) · [Character films](${siteOrigin}${filmDocsRoute}/examples)`;
  }
  if (url === `${filmDocsRoute}/authoring-trials`) {
    return `[Download both original submissions](${siteOrigin}/film/trials.zip)`;
  }
  if (url === `${filmDocsRoute}/examples`) {
    return films
      .map(
        (film) =>
          `- [${film.title}](${siteOrigin}${url}/${film.id}) · [Project ZIP](${siteOrigin}/film/${film.id}.zip) · ${film.technique}`
      )
      .join("\n");
  }
  const film = filmAt(url);
  if (!film) return "";
  const base = `${siteOrigin}/film/${film.id}`;
  const entry = film.entry === "composition.timeline" ? "Timeline" : "Scene";
  return `[Download the editable project](${base}.zip) · [Watch the silent film](${base}/preview.mp4) · [${entry}](${base}/${film.entry}) · [Edit ${film.source}](${base}/${film.source})

Compare project frame ${film.frame} at 24 fps.

- [Before](${base}/poster.webp) · \`${film.original}\` · ${film.before}
- [After](${base}/edit.webp) · \`${film.edited}\` · ${film.after}`;
}

export async function getLLMText(page: DocPage) {
  const text = await page.data.getText("processed");
  const processed =
    page.slugs[0] === "film"
      ? text.replaceAll("](/film/", `](${siteOrigin}/film/`)
      : text;
  const example = getFormatPageExample(page);
  const { title, description } = page.data;
  const heading =
    page.type === "formatReference" && /^<[a-z][\w-]*>$/.test(title)
      ? `\`${title}\``
      : title;
  const intro =
    isFormatPage(page) ||
    page.slugs[0] === "sdk" ||
    page.slugs.length === 0 ||
    (page.slugs[0] === "film" && page.slugs.length > 1)
      ? description
      : undefined;
  const exampleMarkdown = example
    ? getFormatExampleMarkdown(example).trimEnd()
    : "";
  const sections =
    page.type === "formatGuides"
      ? [processed.trimEnd(), exampleMarkdown]
      : [filmMediaMarkdown(page.url), exampleMarkdown, processed.trimEnd()];
  const content = sections.filter(Boolean).join("\n\n");

  return `# ${heading}

[Canonical page](${siteOrigin}${page.url})${
    isFormatPage(page) ||
    page.slugs[0] === "film" ||
    page.slugs[0] === "sdk" ||
    page.type === "timelineSpec"
      ? ` · [Page source on GitHub](${repositoryUrl(getPageGitHubPath(page))})`
      : ""
  }

${intro ? `${intro}\n\n` : ""}${content}\n`;
}

export async function getFullText(pages: DocPage[]) {
  return (await Promise.all(pages.map(getLLMText))).join("\n\n");
}
