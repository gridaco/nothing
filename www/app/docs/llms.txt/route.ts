import { siteOrigin } from "@/lib/shared";
import { source } from "@/lib/source";
import { llms } from "fumadocs-core/source";

export const dynamic = "force-static";

export function GET() {
  const [, ...contents] = llms(source).index().split("\n");
  const index = contents.join("\n").replaceAll("](/", `](${siteOrigin}/`);

  return new Response(`# Nothing documentation\n${index}\n`, {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
