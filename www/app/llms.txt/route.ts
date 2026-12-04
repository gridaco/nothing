import {
  formatCompactTextRoute,
  formatFullTextRoute,
  formatRoute,
  siteOrigin,
} from "@/lib/shared";
import { source } from "@/lib/source";
import { llms } from "fumadocs-core/source";

export const revalidate = false;

export function GET() {
  const [, ...contents] = llms(source).index().split("\n");
  const index = contents.join("\n").replaceAll("](/", `](${siteOrigin}/`);
  const format = `## The .nothing scene format

- [Online manual](${siteOrigin}${formatRoute})
- [Compact authoring guide](${siteOrigin}${formatCompactTextRoute})
- [Complete scene format manual as plain text](${siteOrigin}${formatFullTextRoute})
- [Complete site documentation as plain text](${siteOrigin}/llms-full.txt)`;

  return new Response(
    `# Nothing documentation\n\n${format}\n\n## Site documentation\n${index}\n`,
    {
      headers: { "Content-Type": "text/plain; charset=utf-8" },
    }
  );
}
