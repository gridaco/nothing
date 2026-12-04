import { formatRoute } from "@/lib/shared";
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

export async function GET(request: Request) {
  const query = new URL(request.url).searchParams.get("query")?.trim();
  const response = await search.GET(request);
  if (!response.ok || !query || !/^(?:[\w.-]+|<[\w.-]+>)$/.test(query)) {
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
  if (exact.length === 0) return response;

  const results: SortedResult[] = await response.json();
  const destinations = new Set(exact.map(({ url }) => url));
  return Response.json([
    ...exact,
    ...results.filter(({ url }) => !destinations.has(url)),
  ]);
}
