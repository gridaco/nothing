import { getPageImage, source } from "@/lib/source";
import { notFound } from "next/navigation";
import { ImageResponse } from "next/og";
import { generate as DefaultImage } from "fumadocs-ui/og";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { filmAt, films } from "@/lib/film-examples";
import { appName } from "@/lib/shared";

export const revalidate = false;

export async function GET(
  _req: Request,
  { params }: RouteContext<"/og/docs/[...slug]">
) {
  const { slug } = await params;
  const page = source.getPage(slug.slice(0, -1));
  if (!page) notFound();

  const film = filmAt(page.url);
  const poster =
    film?.id ?? (page.url === "/docs/film/examples" ? films[0].id : undefined);
  if (poster) {
    const bytes = await readFile(
      join(process.cwd(), "public/film", poster, "share.jpg")
    );
    return new ImageResponse(
      <div
        style={{
          display: "flex",
          height: "100%",
          width: "100%",
          alignItems: "center",
          background:
            poster === "wren"
              ? "linear-gradient(to bottom, #fef4ea 91.3%, #f6eadc 91.3%)"
              : "#d5d4f5",
          fontFamily: "sans-serif",
          color: "#171f22",
        }}
      >
        <div
          style={{
            display: "flex",
            flexDirection: "column",
            width: "47%",
            paddingLeft: 60,
          }}
        >
          <div style={{ fontSize: 28 }}>Nothing</div>
          <div
            style={{
              fontSize: 80,
              lineHeight: 1.05,
              letterSpacing: -3,
              marginTop: 48,
              fontWeight: 700,
            }}
          >
            {page.data.title}
          </div>
          <div style={{ fontSize: 34, marginTop: 32 }}>
            {film?.technique ?? "Character rig and motion"}
          </div>
        </div>
        {/* ImageResponse renders static JSX, outside the Next image loader. */}
        {/* oxlint-disable-next-line nextjs/no-img-element */}
        <img
          src={`data:image/jpeg;base64,${bytes.toString("base64")}`}
          width={636}
          height={630}
          alt=""
          style={{ objectFit: "contain" }}
        />
      </div>,
      { width: 1200, height: 630 }
    );
  }

  return new ImageResponse(
    <DefaultImage
      title={page.data.title}
      description={page.data.description}
      site={appName}
    />,
    {
      width: 1200,
      height: 630,
    }
  );
}

export function generateStaticParams() {
  return source.getPages().map((page) => ({
    lang: page.locale,
    slug: getPageImage(page).segments,
  }));
}
