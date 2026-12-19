import { NextRequest, NextResponse } from "next/server";
import { getNegotiator, rewritePath } from "fumadocs-core/negotiation";
import {
  docsContentRoute,
  docsIndexTextRoute,
  docsRoute,
  formatCompactTextRoute,
  formatFullTextRoute,
  filmTextRoute,
  filmFullTextRoute,
  sdkTextRoute,
  sdkFullTextRoute,
} from "@/lib/shared";

const { rewrite: rewriteDocs } = rewritePath(
  `${docsRoute}{/*path}`,
  `${docsContentRoute}{/*path}/content.md`
);
const { rewrite: rewriteSuffix } = rewritePath(
  `${docsRoute}{/*path}.md`,
  `${docsContentRoute}{/*path}/content.md`
);
const html = "text/html";

export function proxy(request: NextRequest) {
  const pathname = request.nextUrl.pathname;
  if (
    !["GET", "HEAD"].includes(request.method) ||
    pathname === docsIndexTextRoute ||
    pathname === formatCompactTextRoute ||
    pathname === formatFullTextRoute ||
    pathname === filmTextRoute ||
    pathname === filmFullTextRoute ||
    pathname === sdkTextRoute ||
    pathname === sdkFullTextRoute
  ) {
    return NextResponse.next();
  }

  const suffix = rewriteSuffix(pathname);
  if (suffix) return NextResponse.rewrite(new URL(suffix, request.nextUrl));

  const result = rewriteDocs(pathname);
  if (!result) return NextResponse.next();

  const [preferred] = getNegotiator(request).mediaTypes([
    html,
    "text/markdown",
    "text/x-markdown",
    "text/plain",
  ]);
  const response =
    preferred && preferred !== html
      ? NextResponse.rewrite(new URL(result, request.nextUrl))
      : NextResponse.next();
  response.headers.append("Vary", "Accept");
  return response;
}

export const config = {
  matcher: ["/docs/:path*", "/docs.md"],
};
