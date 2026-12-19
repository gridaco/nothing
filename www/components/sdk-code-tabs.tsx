"use client";

import {
  CodeBlockTab,
  CodeBlockTabs,
  CodeBlockTabsList,
  CodeBlockTabsTrigger,
} from "fumadocs-ui/components/codeblock";
import {
  Children,
  type CSSProperties,
  Fragment,
  isValidElement,
  type ReactNode,
  useEffect,
  useReducer,
} from "react";

// Preserve Shiki's theme variables and exact clipboard text in live previews.
export function LiveCode({ lines }: { lines: string }) {
  const tokens: [string, CSSProperties | null][][] = JSON.parse(lines);
  return (
    <code>
      {tokens.map((line, i) => (
        <Fragment key={i}>
          {i > 0 && "\n"}
          <span className="line">
            {line.map(([text, style], j) => (
              <span key={j} style={style ?? undefined}>
                {text}
              </span>
            ))}
          </span>
        </Fragment>
      ))}
    </code>
  );
}

export function SdkCodeTabs({
  children,
  suffix,
}: {
  children: ReactNode;
  suffix: string;
}) {
  const [python, typescript] =
    Children.toArray(children).filter(isValidElement);
  const [revision, remount] = useReducer((n: number) => n + 1, 0);

  // Fumadocs resolves an anchor against the saved preference only on mount.
  useEffect(() => {
    function followAnchor() {
      const hash = window.location.hash;
      if (hash === `#python${suffix}` || hash === `#typescript${suffix}`)
        remount();
    }
    window.addEventListener("hashchange", followAnchor);
    return () => window.removeEventListener("hashchange", followAnchor);
  }, [suffix]);

  return (
    <CodeBlockTabs
      key={revision}
      className="scroll-mt-24"
      defaultValue="python"
      groupId="sdk-example-language"
      persist
      updateAnchor
    >
      <CodeBlockTabsList aria-label="Example language">
        <CodeBlockTabsTrigger value="python">Python</CodeBlockTabsTrigger>
        <CodeBlockTabsTrigger value="typescript">
          TypeScript
        </CodeBlockTabsTrigger>
      </CodeBlockTabsList>
      <CodeBlockTab id={`python${suffix}`} value="python" keepMounted>
        {python}
      </CodeBlockTab>
      <CodeBlockTab id={`typescript${suffix}`} value="typescript" keepMounted>
        {typescript}
      </CodeBlockTab>
    </CodeBlockTabs>
  );
}
