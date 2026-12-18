import { getFullText, source } from "@/lib/source";

export const dynamic = "force-static";

export async function GET() {
  const pages = source.getPages().filter((page) => page.slugs[0] === "sdk");
  if (!pages.length) return new Response("Not found", { status: 404 });

  pages.sort((a, b) => a.url.localeCompare(b.url));
  return new Response(await getFullText(pages), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
