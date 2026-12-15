import { films, n4Pages } from "@/lib/n4-examples";
import { n4Route, formatRoute } from "@/lib/shared";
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

// A named project or learning task should open its own guide even when
// the catalog and the engine design notes use the same words more often.
const tutorials = new Map(
  n4Pages.map((page) => [page.title.toLowerCase(), page.path])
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
  }
  const tutorial = tutorials.get(query.toLowerCase().replace(/\s+/g, " "));
  if (tutorial !== undefined) {
    const url = n4Route + tutorial;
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
