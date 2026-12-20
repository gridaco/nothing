import {
  getFormatPageExample,
  getPageGitHubPath,
  getPageImage,
  getPageMarkdownUrl,
  isFormatPage,
  resolvePageHref,
  source,
} from "@/lib/source";
import {
  DocsBody,
  DocsDescription,
  DocsPage,
  DocsTitle,
  MarkdownCopyButton,
  ViewOptionsPopover,
} from "fumadocs-ui/layouts/docs/page";
import { notFound } from "next/navigation";
import { getMDXComponents } from "@/components/mdx";
import { FilmShowcase, FilmStructuredData } from "@/components/film-showcase";
import { filmAt } from "@/lib/film-examples";
import { FormatExampleSection } from "@/components/format-example";
import { formatExampleTitle } from "@/lib/format-examples";
import type { Metadata } from "next";
import { createRelativeLink } from "fumadocs-ui/mdx";
import { repositoryUrl, siteOrigin } from "@/lib/shared";
import type { ComponentProps } from "react";

export default async function Page(props: PageProps<"/docs/[[...slug]]">) {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();
  const currentPage = page;

  const MDX = page.data.body;
  const markdownUrl = getPageMarkdownUrl(page).url;
  const RelativeLink = createRelativeLink(source, page);
  const example = getFormatPageExample(page);
  const guide = page.type === "formatGuides";
  const exampleToc = example
    ? [{ title: formatExampleTitle, url: `#${example.anchor}`, depth: 2 }]
    : [];
  const toc = guide
    ? [...page.data.toc, ...exampleToc]
    : [...exampleToc, ...page.data.toc];
  const exampleSection = example && <FormatExampleSection example={example} />;

  function PageLink({ href, ...linkProps }: ComponentProps<"a">) {
    const target = href ? resolvePageHref(currentPage, href) : href;
    if (currentPage.slugs[0] === "sdk" && target?.startsWith("/sdk/examples/")) {
      return <a {...linkProps} href={target} download />;
    }
    return <RelativeLink href={target} {...linkProps} />;
  }

  return (
    <DocsPage toc={toc} full={page.data.full}>
      <DocsTitle>{page.data.title}</DocsTitle>
      <DocsDescription className="mb-0">
        {page.data.description}
      </DocsDescription>
      <div className="flex flex-row gap-2 items-center border-b pb-6">
        <a className="text-sm underline" href={markdownUrl}>
          Read as Markdown
        </a>
        <MarkdownCopyButton markdownUrl={markdownUrl} />
        <ViewOptionsPopover
          markdownUrl={markdownUrl}
          githubUrl={repositoryUrl(getPageGitHubPath(page))}
        />
      </div>
      {page.slugs[0] === "film" && (
        <>
          <FilmStructuredData
            url={page.url}
            title={page.data.title}
            description={page.data.description}
          />
          <FilmShowcase url={page.url} />
        </>
      )}
      <DocsBody>
        {!guide && exampleSection}
        <MDX
          components={getMDXComponents({
            a: PageLink,
          })}
        />
        {guide && exampleSection}
      </DocsBody>
    </DocsPage>
  );
}

export async function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata(
  props: PageProps<"/docs/[[...slug]]">
): Promise<Metadata> {
  const params = await props.params;
  const page = source.getPage(params.slug);
  if (!page) notFound();

  const { description } = page.data;
  const isFormat = isFormatPage(page);
  const film = filmAt(page.url);
  const pageTitle = film
    ? `${film.title} · ${film.technique}`
    : page.url === "/docs/film/character-motion"
      ? "Character rig and motion | 2D animation tutorial"
      : page.data.title;
  const elementTitle = /^<[a-z][\w-]*>$/.test(pageTitle)
    ? `${pageTitle} element`
    : pageTitle;
  const title =
    isFormat && page.slugs.length > 1
      ? `${elementTitle} | .nothing scene format`
      : pageTitle;
  const images = getPageImage(page).url;

  return {
    title: isFormat ? { absolute: title } : title,
    description,
    alternates: {
      canonical: page.url,
      types: {
        "text/markdown": `${siteOrigin}${getPageMarkdownUrl(page).url}`,
      },
    },
    openGraph: {
      type: "website",
      siteName: "Nothing",
      url: page.url,
      title,
      description,
      images,
    },
    twitter: {
      card: "summary_large_image",
      title,
      description,
      images,
    },
  };
}
