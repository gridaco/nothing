import { filmDocsRoute, siteOrigin } from "@/lib/shared";
import { getLLMText, source } from "@/lib/source";

export const dynamic = "force-static";

export async function GET() {
  const page = source.getPage(["film"]);
  if (!page) throw new Error("The film authoring guide was not staged");

  return new Response(await getLLMText(page), {
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
      Link: `<${siteOrigin}${filmDocsRoute}>; rel="canonical"`,
    },
  });
}
