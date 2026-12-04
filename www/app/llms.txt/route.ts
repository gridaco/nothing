import { readFile } from "node:fs/promises";
import { join } from "node:path";

export const dynamic = "force-static";

export async function GET() {
  const index = await readFile(join(process.cwd(), "../llms.txt"));
  return new Response(index, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
