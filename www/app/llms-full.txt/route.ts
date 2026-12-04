import { getFullText, source } from "@/lib/source";

export const revalidate = false;

export async function GET() {
  return new Response(await getFullText(source.getPages()), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
