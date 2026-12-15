import { siteOrigin } from "@/lib/shared";
import { source } from "@/lib/source";
import { llms } from "fumadocs-core/source";

export const dynamic = "force-static";

export function GET() {
  const [, ...contents] = llms(source).index().split("\n");
  // Raw tag names are HTML nodes in Markdown and can lose their link labels.
  const index = contents
    .join("\n")
    .replace(/\[(<[a-z][\w-]*>)\]\(/g, "[`$1`](")
    .replaceAll("](/", `](${siteOrigin}/`);

  return new Response(`# Nothing documentation\n${index}\n`, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
