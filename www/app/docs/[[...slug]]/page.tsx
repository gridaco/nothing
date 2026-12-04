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
    return (
      <RelativeLink
        href={href ? resolvePageHref(currentPage, href) : href}
        {...linkProps}
      />
    );
  }

  return (
    <DocsPage toc={toc} full={page.data.full}>
      <DocsTitle>{page.data.title}</DocsTitle>
      <DocsDescription className="mb-0">
        {page.data.description}
      </DocsDescription>
      <div className="flex flex-row gap-2 items-center border-b pb-6">
        {isFormatPage(page) && <a className="text-sm underline" href={markdownUrl}>Read as Markdown</a>}
        <MarkdownCopyButton markdownUrl={markdownUrl} />
        <ViewOptionsPopover
          markdownUrl={markdownUrl}
          githubUrl={repositoryUrl(getPageGitHubPath(page))}
        />
      </div>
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
  const pageTitle = page.data.title;
  const elementTitle = /^<[a-z][\w-]*>$/.test(pageTitle) ? `${pageTitle} element` : pageTitle;
  const title = isFormat && page.slugs.length > 1
    ? `${elementTitle} | .nothing scene format`
    : pageTitle;
  const images = getPageImage(page).url;

  return {
    title: isFormat ? { absolute: title } : title,
    description,
    alternates: {
      canonical: page.url,
      types: isFormat ? { "text/markdown": `${siteOrigin}${getPageMarkdownUrl(page).url}` } : undefined,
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
