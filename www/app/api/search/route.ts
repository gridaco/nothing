import { films, filmPages } from "@/lib/film-examples";
import { filmDocsRoute, formatRoute } from "@/lib/shared";
import { source } from "@/lib/source";
import type { SortedResult } from "fumadocs-core/search";
import { createFromSource } from "fumadocs-core/search/server";

const search = createFromSource(source, { language: "english" });

// Use generated heading spellings and anchors independently of full-text rank.
const indexedHeadings = ["elements", "attributes"].map((index) => {
  const page = source.getPage(["format", "reference", index]);
  return new Map(
    page?.data.structuredData?.headings.map(({ id, content }) => [
      content,
      `${formatRoute}/reference/${index}#${id}`,
    ])
  );
});

// Keep the owner in each hit even when the reader types only the method.
const sdkMembers = source
  .getPages()
  .flatMap((page) => {
    if (page.slugs[0] !== "sdk" || page.slugs[1] !== "reference") return [];
    const data = page.data.structuredData;
    const headings = (data?.headings ?? []).flatMap(({ id, content }) => {
      const name = /^`([^`]+)`$/.exec(content)?.[1];
      return name
        ? [{ name, url: `${page.url}#${id}`, title: page.data.title }]
        : [];
    });
    // One inherited definition can be reached through several public handles.
    const aliases = (data?.contents ?? []).flatMap(({ content, heading }) => {
      if (!heading || !content.startsWith("Also available as ")) return [];
      return [...content.matchAll(/`(\w+\.\w+)`/g)].map(([, name]) => ({
        name,
        url: `${page.url}#${heading}`,
        title: page.data.title,
      }));
    });
    return [...headings, ...aliases];
  })
  .sort((a, b) => {
    // A bare spelling such as set_key should lead to the introductory
    // track edit. Keep the channel shortcut and every other owner visible.
    const priority = (url: string) =>
      Number(!/\/reference\/(js|python)#/.test(url));
    return priority(a.url) - priority(b.url);
  });
const sdkGuides = source
  .getPages()
  .filter((page) => page.slugs[0] === "sdk" && page.slugs[1] === "guides");

// A named project or learning task should open its own guide even when
// the catalog and the engine design notes use the same words more often.
const tutorials = new Map(
  filmPages.map((page) => [page.title.toLowerCase(), page.path])
);
for (const film of films) tutorials.set(film.id, `/examples/${film.id}`);
for (const name of [
  "character rig",
  "rigging",
  "character rigging",
  "character motion",
  "character animation",
  "animate a character",
  "pip",
]) {
  tutorials.set(name, "/character-motion");
}
tutorials.set("n4 examples", "/examples");
tutorials.set("moonrise", "/authoring-trials");
tutorials.set("glowtip", "/authoring-trials");

export async function GET(request: Request) {
  const query = new URL(request.url).searchParams.get("query")?.trim();
  const response = await search.GET(request);
  if (!response.ok || !query) {
    return response;
  }

  const explicitTag = query.startsWith("<");
  const tag = explicitTag ? query : `<${query}>`;
  const [elements, attributes] = indexedHeadings;
  const exact: SortedResult[] = [];

  function add(url: string | undefined, name: string, kind: string) {
    if (url)
      exact.push({
        id: url,
        url,
        type: "page",
        content: `\`${name}\` · ${kind}`,
      });
  }

  add(elements.get(`\`${tag}\``), tag, "Element");
  if (!explicitTag) {
    const kind = query.includes(".") ? "Animation target" : "Attribute";
    add(attributes.get(`\`${query}\``), query, kind);
    const member = query.replace(/\(\)$/, "");
    for (const { name, url, title } of sdkMembers) {
      if (
        (name === member || name.endsWith(`.${member}`)) &&
        !exact.some((hit) => hit.url === url)
      )
        add(url, name, title);
    }
    const term = query.toLowerCase();
    for (const { url, slugs, data } of sdkGuides) {
      if (term === slugs[2] || term === data.title.toLowerCase()) {
        exact.push({ id: url, url, type: "page", content: data.title });
      }
    }
  }
  const tutorial = tutorials.get(query.toLowerCase().replace(/\s+/g, " "));
  if (tutorial !== undefined) {
    const url = filmDocsRoute + tutorial;
    const page = source.getPage(url.split("/").slice(2));
    if (page)
      exact.push({ id: url, url, type: "page", content: page.data.title });
  }
  if (exact.length === 0) return response;

  const results: SortedResult[] = await response.json();
  const destinations = new Set(exact.map(({ url }) => url));
  return Response.json([
    ...exact,
    ...results.filter(({ url }) => !destinations.has(url)),
  ]);
}
