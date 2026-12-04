import { getFullText, isFormatPage, source } from "@/lib/source";

export const revalidate = false;

export async function GET() {
  return new Response(await getFullText(source.getPages().filter(isFormatPage)), {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
