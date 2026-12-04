import assert from "node:assert/strict";

const path = "/docs/format/reference/rect";
const canonical = `<https://nothing.graphics${path}>; rel="canonical"`;

function checkVary(response, ...expected) {
  const tokens = new Set(
    (response.headers.get("vary") ?? "")
      .split(",")
      .map((token) => token.trim().toLowerCase())
  );
  for (const name of expected) {
    assert.ok(tokens.has(name), `${response.url} is missing Vary: ${name}`);
  }
}

export async function checkFormatNegotiation(
  checkedResponse,
  { expectEdgeHeaders = true } = {}
) {
  const routerHeaders = [
    "rsc",
    "next-router-state-tree",
    "next-router-prefetch",
    "next-router-segment-prefetch",
  ];
  const htmlAccept = "text/html;q=1, text/markdown;q=0.5";
  const markdownAccept = "text/markdown, text/html;q=0.5";
  const html = await checkedResponse(path, "text/html", {
    headers: { Accept: htmlAccept },
  });
  checkVary(html, ...routerHeaders);
  const markdown = await checkedResponse(path, "text/markdown", {
    headers: { Accept: markdownAccept },
  });
  assert.equal(markdown.headers.get("link"), canonical);

  const htmlHead = await checkedResponse(path, "text/html", {
    method: "HEAD",
    headers: { Accept: htmlAccept },
  });
  checkVary(htmlHead, ...routerHeaders);
  const markdownHead = await checkedResponse(path, "text/markdown", {
    method: "HEAD",
    headers: { Accept: markdownAccept },
  });
  assert.equal(markdownHead.headers.get("link"), canonical);

  if (expectEdgeHeaders) {
    checkVary(html, "accept");
    checkVary(markdown, "accept");
    checkVary(htmlHead, "accept");
    checkVary(markdownHead, "accept");
  }

  return markdown.text();
}

if (import.meta.main) {
  const origin = process.env.FORMAT_SMOKE_ORIGIN ?? "https://nothing.graphics";
  await checkFormatNegotiation(async (path, mime, options) => {
    const response = await fetch(new URL(path, origin), {
      redirect: "error",
      signal: AbortSignal.timeout(15_000),
      ...options,
    });
    assert.ok(response.ok, `${path} returned HTTP ${response.status}`);
    assert.equal(response.headers.get("content-type")?.split(";")[0], mime);
    return response;
  });
  console.log(`Format edge negotiation passed at ${origin}.`);
}
