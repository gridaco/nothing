import { formatExampleTitle, type FormatExample } from "@/lib/format-examples";
import { CodeBlock, Pre } from "fumadocs-ui/components/codeblock";
import { FormatFrames } from "./format-frames";

export function FormatExampleSection({ example }: { example: FormatExample }) {
  return (
    <section aria-labelledby={example.anchor}>
      <h2 id={example.anchor}>{formatExampleTitle}</h2>
      {example.description && <p>{example.description}</p>}
      <p>
        <a href={example.sourceDownload} download={example.sourceFilename}>
          Download the complete .nothing source
        </a>
        {" · "}
        <a href={example.sourceUrl}>Source on GitHub</a>
      </p>
      <p>
        Rendered with {example.renderer} at {example.viewport.width} ×{" "}
        {example.viewport.height}.
      </p>
      {example.resources.length > 0 && (
        <>
          <p>Bound resources</p>
          <ul>
            {example.resources.map(({ path, url, binding }) => (
              <li key={path}>
                <a href={url}>{path}</a>
                {binding && (
                  <>
                    {" "}
                    for <code>{binding}</code>
                  </>
                )}
              </li>
            ))}
          </ul>
        </>
      )}
      <div
        className={
          example.xml
            ? "grid grid-cols-[minmax(0,1fr)] items-start gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]"
            : "max-w-52"
        }
      >
        <FormatFrames frames={example.frames} viewport={example.viewport} />
        {example.xml && (
          <CodeBlock
            className="m-0"
            title="XML source"
            viewportProps={{ "aria-label": "XML source" }}
          >
            <Pre className="px-4">
              <code>{example.xml}</code>
            </Pre>
          </CodeBlock>
        )}
      </div>
    </section>
  );
}
