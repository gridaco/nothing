import { sdkRoute, siteOrigin } from "@/lib/shared";
import { getLLMText, source } from "@/lib/source";

export const dynamic = "force-static";

export async function GET() {
  const index = source.getPage(["sdk"]);
  if (!index) return new Response("Not found", { status: 404 });

  return new Response(await getLLMText(index), {
    headers: {
      "Content-Type": "text/plain; charset=utf-8",
      Link: `<${siteOrigin}${sdkRoute}>; rel="canonical"`,
    },
  });
}
