import { n4Pages } from "@/lib/n4-examples";
import { getFullText, source } from "@/lib/source";

export const dynamic = "force-static";

export async function GET() {
  const pages = n4Pages.map(({ path }) => {
    const page = source.getPage(["n4", ...path.split("/").filter(Boolean)]);
    if (!page) throw new Error(`Missing N4 documentation: ${path}`);
    return page;
  });
  return new Response(await getFullText(pages), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
