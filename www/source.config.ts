import {
  defineCollections,
  defineConfig,
  defineDocs,
} from "fumadocs-mdx/config";
import { metaSchema, pageSchema } from "fumadocs-core/source/schema";
import { siteOrigin } from "./lib/shared";
import { n4Pages } from "./lib/n4-examples";
import { posix } from "node:path";
import {
  formatResourceFiles,
  formatSpecFiles,
  publishedPagePath,
  resolvePublishedLink,
  timelineSpecPath,
} from "./lib/format-links";

const publishedMarkdown = [
  "**/*.md",
  "**/*.mdx",
  "!**/*.plan.md",
  "!**/*.tmp.md",
];

// You can customize Zod schemas for frontmatter and `meta.json` here
// see https://fumadocs.dev/docs/mdx/collections
export const docs = defineDocs({
  dir: "content/docs",
  docs: {
    files: publishedMarkdown,
    schema: pageSchema,
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: {
    schema: metaSchema,
  },
});

export const workingGroup = defineDocs({
  dir: "../docs/wg",
  docs: {
    files: publishedMarkdown,
    schema: pageSchema,
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: {
    schema: metaSchema,
  },
});

export const formatSpec = defineDocs({
  dir: "../ncf/spec",
  docs: {
    files: Object.keys(formatSpecFiles),
    schema: ({ path, source }) => {
      const heading = /^# (.+)$/m.exec(source)?.[1];
      if (!heading) return pageSchema;
      return pageSchema.extend({
        title: pageSchema.shape.title.default(heading),
        description: pageSchema.shape.description.default(
          formatSpecFiles[posix.basename(path)]
        ),
      });
    },
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: { schema: metaSchema },
});

export const timelineSpec = defineDocs({
  dir: "../timeline/spec",
  docs: {
    files: ["README.md"],
    schema: ({ source }) =>
      pageSchema.extend({
        title: pageSchema.shape.title.default(
          /^# (.+)$/m.exec(source)?.[1] ?? ".timeline format"
        ),
        description: pageSchema.shape.description.default(
          "The composition index format for placements, tracks, and editorial time."
        ),
      }),
    postprocess: { includeProcessedMarkdown: true },
  },
  meta: { schema: metaSchema },
});

export const formatResources = defineCollections({
  type: "doc",
  dir: "../ncf",
  files: Object.keys(formatResourceFiles),
  schema: ({ path }) => {
    const resource = formatResourceFiles[posix.basename(path)];
    return pageSchema.extend({
      title: pageSchema.shape.title.default(resource.title),
      description: pageSchema.shape.description.default(resource.description),
    });
  },
  postprocess: { includeProcessedMarkdown: true },
});

const formatArticleSchema = pageSchema.extend({
  referenceExample: pageSchema.shape.title.optional(),
});

export const formatGuides = defineDocs({
  dir: "../ncf/docs/guides",
  docs: {
    files: publishedMarkdown,
    schema: formatArticleSchema,
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: { schema: metaSchema },
});

export const formatReference = defineDocs({
  dir: "../ncf/docs/reference",
  docs: {
    files: publishedMarkdown,
    schema: formatArticleSchema,
    postprocess: {
      includeProcessedMarkdown: true,
    },
  },
  meta: { schema: metaSchema },
});

export default defineConfig({
  mdxOptions: {
    // Preserve public image URLs in processed Markdown for standalone readers.
    remarkImageOptions: { useImport: false },
    remarkPlugins: (plugins) => [remarkPublishedLinks, ...plugins],
    rehypeCodeOptions: {
      themes: {
        light: "github-light",
        dark: "github-dark",
      },
      defaultColor: false,
      langs: ["xml", "proto", "typescript", "bash"],
      langAlias: {
        svg: "xml",
        sh: "bash",
        fbs: "proto",
        webidl: "typescript",
      },
    },
  },
});

type MarkdownNode = {
  type: string;
  depth?: number;
  value?: string;
  url?: string;
  children?: MarkdownNode[];
};

function remarkPublishedLinks() {
  return (tree: MarkdownNode, file: { path: string; data: object }) => {
    const path = file.path.replaceAll("\\", "/");
    const repoPath =
      /(?:^|\/)(ncf\/.+)$/.exec(path)?.[1] ??
      (path.endsWith(`/${timelineSpecPath}`) || path === timelineSpecPath
        ? timelineSpecPath
        : undefined) ??
      /(?:^|\/)(content\/docs\/(?:format\/)?index\.mdx)$/.exec(path)?.[1] ??
      n4Pages.find(
        ({ file }) =>
          path.endsWith(`/content/docs/n4/${file}`) ||
          path === `content/docs/n4/${file}`
      )?.repo;
    if (!repoPath || !publishedPagePath(repoPath)) return;

    const { frontmatter } = file.data as {
      frontmatter?: { referenceExample?: string };
    };
    if (frontmatter?.referenceExample && tree.children) {
      let insideFallback = false;
      tree.children = tree.children.filter((node) => {
        if (
          node.type === "html" &&
          node.value?.trim() === "<!-- ncf-example -->"
        ) {
          insideFallback = true;
          return false;
        }
        if (
          node.type === "html" &&
          node.value?.trim() === "<!-- /ncf-example -->"
        ) {
          insideFallback = false;
          return false;
        }
        return !insideFallback;
      });
      if (insideFallback) throw new Error(`Unclosed example in ${repoPath}`);
    }

    // DocsTitle displays the chapter's H1 from the collection schema.
    if (
      (repoPath.startsWith("ncf/spec/") ||
        repoPath.startsWith("ncf/docs/reference/") ||
        repoPath === timelineSpecPath ||
        resourceRepoPaths.has(repoPath)) &&
      tree.children
    ) {
      const index = tree.children.findIndex(
        (node) => node.type !== "yaml" && node.type !== "html"
      );
      const first = tree.children[index];
      if (first?.type === "heading" && first.depth === 1) {
        tree.children.splice(index, 1);
      }
    }

    const currentPath = repoPath;
    function visit(node: MarkdownNode) {
      if (node.url && ["link", "definition", "image"].includes(node.type)) {
        node.url = resolvePublishedLink(node.url, currentPath);
        // Measure the staged public file. A new chapter is absent on production.
        if (node.type === "image" && node.url.startsWith(siteOrigin + "/n4/")) {
          node.url = node.url.slice(siteOrigin.length);
        }
      }
      node.children?.forEach(visit);
    }

    visit(tree);
  };
}

const resourceRepoPaths = new Set(
  Object.keys(formatResourceFiles).map((path) => `ncf/${path}`)
);
