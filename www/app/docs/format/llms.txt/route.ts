import { resolvePublishedLink } from "@/lib/format-links";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

export const revalidate = false;

export async function GET() {
  const compactGuide = await readFile(join(process.cwd(), "../ncf/llms.txt"), "utf8");
  const standaloneGuide = compactGuide.replace(
    /\]\(([^\s()]+)\)/g,
    (_link, href: string) => `](${resolvePublishedLink(href, "ncf/llms.txt")})`
  );

  return new Response(standaloneGuide, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
