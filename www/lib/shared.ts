export const siteOrigin = "https://nothing.graphics";
export const appName = "Nothing";
export const docsRoute = "/docs";
export const docsIndexTextRoute = `${docsRoute}/llms.txt`;
export const n4Route = `${docsRoute}/n4`;
export const n4TextRoute = `${n4Route}/llms.txt`;
export const n4FullTextRoute = `${n4Route}/llms-full.txt`;
export const sdkRoute = `${docsRoute}/sdk`;
export const sdkTextRoute = `${sdkRoute}/llms.txt`;
export const sdkFullTextRoute = `${sdkRoute}/llms-full.txt`;
export const timelineRoute = `${docsRoute}/timeline`;
export const formatRoute = `${docsRoute}/format`;
export const formatCompactTextRoute = `${formatRoute}/llms.txt`;
export const formatFullTextRoute = `${formatRoute}/llms-full.txt`;
export const docsImageRoute = "/og/docs";
export const docsContentRoute = "/llms.mdx/docs";

export const gitConfig = {
  user: "gridaco",
  repo: "nothing",
  branch: "main",
};

export function repositoryUrl(path: string, kind: "blob" | "tree" = "blob") {
  const encodedPath = path.split("/").map(encodeURIComponent).join("/");
  return `https://github.com/${gitConfig.user}/${gitConfig.repo}/${kind}/${gitConfig.branch}/${encodedPath}`;
}
