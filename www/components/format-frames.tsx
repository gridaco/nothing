"use client";

import type { FormatExample } from "@/lib/format-examples";
import { useState, useSyncExternalStore } from "react";

const subscribe = () => () => {};
const clientSnapshot = () => true;
const serverSnapshot = () => false;

export function FormatFrames({
  frames,
  viewport,
}: Pick<FormatExample, "frames" | "viewport">) {
  const [selectedFrame, setSelectedFrame] = useState(0);
  const interactive =
    useSyncExternalStore(subscribe, clientSnapshot, serverSnapshot) &&
    frames.length > 1;

  return (
    <div className="not-prose space-y-3">
      {interactive && (
        <div
          role="group"
          aria-label="Sampled frames"
          className="flex flex-wrap gap-2"
        >
          {frames.map(({ frame }, index) => (
            <button
              key={frame}
              type="button"
              aria-pressed={index === selectedFrame}
              onClick={() => setSelectedFrame(index)}
              className="rounded-md border px-3 py-1.5 text-sm hover:bg-fd-accent focus-visible:outline-2 focus-visible:outline-fd-primary aria-pressed:border-fd-primary aria-pressed:bg-fd-accent aria-pressed:font-semibold"
            >
              Frame {frame}
            </button>
          ))}
        </div>
      )}
      <div aria-live={interactive ? "polite" : undefined} className="space-y-4">
        {frames.map(({ frame, src, label, description, time }, index) => (
          <figure
            className="m-0 space-y-2"
            hidden={interactive && index !== selectedFrame}
            key={frame}
          >
            {/* Keep the checked lossless sample and preserve its pixels when scaling. */}
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img
              src={src}
              alt={description}
              width={viewport.width}
              height={viewport.height}
              className="w-full rounded-lg bg-zinc-900 [image-rendering:pixelated]"
            />
            <figcaption className="text-sm">
              <strong className="block">
                {label}
                {time ? ` at ${time}` : ""}
              </strong>
              <span>{description}</span>
            </figcaption>
          </figure>
        ))}
      </div>
    </div>
  );
}
