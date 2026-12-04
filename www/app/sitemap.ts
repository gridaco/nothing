import type { MetadataRoute } from "next";
import { siteOrigin } from "@/lib/shared";
import { source } from "@/lib/source";

export default function sitemap(): MetadataRoute.Sitemap {
  return [
    { url: siteOrigin },
    ...source.getPages().map((page) => ({
      url: `${siteOrigin}${page.url}`,
    })),
  ];
}
