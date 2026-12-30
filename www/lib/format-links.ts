import { films, filmPages, filmSources } from "./film-examples";
import { posix } from "node:path";
import {
  docsRoute,
  formatCompactTextRoute,
  formatRoute,
  filmDocsRoute,
  repositoryUrl,
  siteOrigin,
  timelineRoute,
} from "./shared";

export const timelineSpecPath = "timeline/spec/README.md";

export const formatSpecFiles: Record<string, string> = {
  "README.md":
    "The Level 1 document contract for source, diagnostics, canvas, clocks and scene order.",
  "graphics.md":
    "Drawable geometry, paint stacks, strokes, gradients, images and coverage.",
  "still-images.md":
    "NCF Level 1 image paints and mesh textures share PNG, JPEG, static WebP, single-image GIF and static SVG with viewBox support.",
  "boxed-geometry.md":
    "Sizing, registration and offsets for rectangles, circles and ellipses.",
  "filters.md": "Ordered source filters, backdrop blur and rectangle shadows.",
  "animation.md":
    "Property ownership, key addresses, interpolation and fill behavior.",
  "sequences.md": "Placement timing, nested scene clocks and audio mixing.",
  "shape-keys.md":
    "Drive many properties with one keyed weight through absolute morph targets.",
  "attached-drawables.md":
    "Attach artwork to a shape’s bounds, contour or authored vertices.",
  "skinning.md":
    "Bend a path or point list by moving its weighted points with groups as bones.",
  "correctives.md":
    "Drive a morph's weight from a joint angle or other weights to correct a bend.",
  "inverse-kinematics.md":
    "Turn two bones so a chain reaches a keyed target, with a bend side and a mix.",
  "springs.md":
    "Let a chain of bones lag and settle behind the motion that carries them.",
  "painted-meshes.md":
    "Deform still artwork with shape keys, bones and nested warp lattices.",
  "draw-order.md": "Key paint order within a compositing scope.",
  "poses.md": "Switch parts of a rig and fade between them over time.",
  "clips.md": "Clip a drawable to the sampled alpha of named meshes.",
  "parameters.md": "Set bounded morph weights from keys or host input.",
  "physics.md": "Drive morph weights with a chain of swinging links.",
  "performances.md":
    "Reuse a gesture, direct each placement, follow a pivot or aim at a target.",
  "spatial.md": "Local coordinates, cameras, group isolation and compositing.",
  "fonts.md":
    "Resolve font families, weights, coverage fallback and font inputs.",
  "text.md":
    "Editable copy, styled spans, line layout and held replacement keys.",
  "contour-trim.md":
    "Reveal a stroke over an interval of the original contour’s length.",
  "brush-strokes.md":
    "Stretch artwork along a stroke, reveal it progressively or scatter copies.",
  "type-model.md":
    "Structural declarations for XML elements, properties, inheritance and child slots.",
  "perspective-camera-optics.md":
    "Ratified optical behavior for perspective cameras, including focus and defocus.",
};

export const formatResourceFiles: Record<
  string,
  { slug: string; title: string; description: string }
> = {
  "CHANGELOG.md": {
    slug: "changelog",
    title: "Changelog",
    description: "Contract and tooling changes during the Level 1 rehearsal.",
  },
  "AGENT_READINESS.md": {
    slug: "implementation-support",
    title: "Implementation support",
    description:
      "Evidence for authoring, rendering and editing .nothing scenes.",
  },
};

export function publishedPagePath(repoPath: string) {
  if (repoPath === "content/docs/index.mdx") return docsRoute;
  if (repoPath === "content/docs/format/index.mdx") return formatRoute;
  const filmPage = filmPages.find((page) => page.repo === repoPath);
  if (filmPage) return filmDocsRoute + filmPage.path;
  if (repoPath === timelineSpecPath) return timelineRoute;
  if (repoPath === "ncf/llms.txt") return formatCompactTextRoute;

  const chapter = repoPath.replace(/^ncf\/spec\//, "");
  if (
    Object.hasOwn(formatSpecFiles, chapter) &&
    repoPath.startsWith("ncf/spec/")
  ) {
    return `${formatRoute}/spec${chapter === "README.md" ? "" : `/${chapter.slice(0, -3)}`}`;
  }

  const article = /^ncf\/docs\/(guides|reference)\/(.+)\.mdx?$/.exec(repoPath);
  if (article) {
    const [, section, slug] = article;
    if (/\.(?:plan|tmp)$/.test(slug)) return;
    return `${formatRoute}/${section}${slug === "index" ? "" : `/${slug}`}`;
  }

  const resource = formatResourceFiles[repoPath.replace(/^ncf\//, "")];
  if (resource && repoPath.startsWith("ncf/"))
    return `${formatRoute}/${resource.slug}`;
}

export function resolvePublishedLink(url: string, repoPath: string) {
  if (/^(?:[a-z][a-z\d+.-]*:|\/\/)/i.test(url)) return url;
  if (url.startsWith("/")) return new URL(url, siteOrigin).href;

  const [, path, suffix = ""] = /^([^?#]*)([?#].*)?$/.exec(url) ?? [];
  if (!path) return `${siteOrigin}${publishedPagePath(repoPath)}${suffix}`;

  const target = posix.join(posix.dirname(repoPath), path);
  const page = publishedPagePath(target);
  if (page) return `${siteOrigin}${page}${suffix}`;

  const file = /^runtime\/examples\/([\w-]+)\/(.+)$/.exec(target);
  if (
    file &&
    films.some(
      (film) => film.id === file[1] && filmSources(film).includes(file[2])
    )
  ) {
    return `${siteOrigin}/film/${file[1]}/${file[2]}${suffix}`;
  }
  if (/^runtime\/docs\/media\/[\w-]+\/[\w-]+\.(webp|mp4)$/.test(target)) {
    return `${siteOrigin}/film/${target.slice("runtime/docs/media/".length)}${suffix}`;
  }
  const trial =
    /^runtime\/docs\/authoring-trials\/(moonrise\/[\w.-]+|glowtip\.nothing)$/.exec(
      target
    );
  if (trial) return `${siteOrigin}/film/trials/${trial[1]}${suffix}`;
  const mediaRoot = "ncf/docs/media/";
  if (target.startsWith(mediaRoot)) {
    return new URL(
      `/format/${target.slice(mediaRoot.length)}${suffix}`,
      siteOrigin
    ).href;
  }

  return formatRepositoryUrl(target) + suffix;
}

export function formatRepositoryUrl(path: string) {
  // The root fixtures/fonts entry is a symlink to the shared fixtures repository.
  if (path.startsWith("fixtures/fonts/")) {
    return new URL(
      path.replace(/^fixtures\//, ""),
      "https://github.com/gridaco/fixtures/blob/main/"
    ).href;
  }
  return repositoryUrl(path, path.endsWith("/") ? "tree" : "blob");
}
