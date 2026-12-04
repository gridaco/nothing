import type { MetadataRoute } from "next";
import { siteOrigin } from "@/lib/shared";
import { source } from "@/lib/source";

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    { url: siteOrigin, priority: 1 },
    ...source.getPages().map((page) => ({
      url: `${siteOrigin}${page.url}`,
      priority: page.slugs.length === 0 ? 0.9 : 0.7,
    })),
  ];
}
