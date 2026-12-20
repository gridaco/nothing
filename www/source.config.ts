import {
  defineCollections,
  defineConfig,
  defineDocs,
} from "fumadocs-mdx/config";
import { metaSchema, pageSchema } from "fumadocs-core/source/schema";
import { siteOrigin } from "./lib/shared";
import { filmPages } from "./lib/film-examples";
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
      // Only the live editor needs this. React's development server records
      // a stack per syntax token, which can exhaust the heap on long examples.
      transformers: process.env.SDK_DOCS_API
        ? [
            {
              name: "sdk-live-code",
              code(node) {
                if (!["python", "py", "typescript"].includes(this.options.lang))
                  return;
                node.tagName = "LiveCode";
                node.properties.lines = JSON.stringify(
                  this.tokens.map((line) =>
                    line.map(({ content, htmlStyle }) => [content, htmlStyle])
                  )
                );
                node.children = [];
              },
            },
          ]
        : [],
      langs: ["xml", "proto", "javascript", "typescript", "python", "bash"],
      langAlias: {
        js: "javascript",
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
  lang?: string;
  name?: string;
  data?: { _stringify?: "children-only" };
  attributes?: { type: string; name: string; value: string }[];
  children?: MarkdownNode[];
};

// Group only the runnable pair. Markdown exports keep both original fences.
function groupExampleTabs(nodes: MarkdownNode[]) {
  let pair = 0;
  for (let i = 0; i + 1 < nodes.length; i++) {
    const python = nodes[i];
    const typescript = nodes[i + 1];
    if (python.lang !== "python" || typescript.lang !== "typescript") continue;
    pair++;
    nodes.splice(i, 2, {
      type: "mdxJsxFlowElement",
      name: "SdkCodeTabs",
      data: { _stringify: "children-only" },
      attributes: [
        {
          type: "mdxJsxAttribute",
          name: "suffix",
          value: pair === 1 ? "" : `-${pair}`,
        },
      ],
      children: [python, typescript],
    });
  }
}

function remarkPublishedLinks() {
  return (tree: MarkdownNode, file: { path: string; data: object }) => {
    const path = file.path.replaceAll("\\", "/");
    if (/(?:^|\/)content\/docs\/sdk\//.test(path)) {
      if (path.includes("/sdk/guides/") && tree.children) {
        groupExampleTabs(tree.children);
      }
      function standaloneLinks(node: MarkdownNode) {
        if (node.url?.startsWith("/") && !node.url.startsWith("//")) {
          node.url = siteOrigin + node.url;
        }
        node.children?.forEach(standaloneLinks);
      }
      standaloneLinks(tree);
      return;
    }
    const repoPath =
      /(?:^|\/)(ncf\/.+)$/.exec(path)?.[1] ??
      (path.endsWith(`/${timelineSpecPath}`) || path === timelineSpecPath
        ? timelineSpecPath
        : undefined) ??
      /(?:^|\/)(content\/docs\/(?:format\/)?index\.mdx)$/.exec(path)?.[1] ??
      filmPages.find(
        ({ file }) =>
          path.endsWith(`/content/docs/film/${file}`) ||
          path === `content/docs/film/${file}`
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
        if (
          node.type === "image" &&
          node.url.startsWith(siteOrigin + "/film/")
        ) {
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
