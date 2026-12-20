import { filmPages } from "@/lib/film-examples";
import { getFullText, source } from "@/lib/source";

export const dynamic = "force-static";

export async function GET() {
  const pages = filmPages.map(({ path }) => {
    const page = source.getPage(["film", ...path.split("/").filter(Boolean)]);
    if (!page) throw new Error(`Missing film documentation: ${path}`);
    return page;
  });
  return new Response(await getFullText(pages), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
