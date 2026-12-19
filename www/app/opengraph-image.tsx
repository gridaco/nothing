import { siteTitle } from "@/lib/shared";
import { ImageResponse } from "next/og";

export const alt = siteTitle;
export const size = {
  width: 1200,
  height: 630,
};
export const contentType = "image/png";

export default function Image() {
  return new ImageResponse(
    <div
      style={{
        width: "100%",
        height: "100%",
        display: "flex",
        flexDirection: "column",
        justifyContent: "space-between",
        color: "#0a0a0a",
        background: "#ffffff",
        padding: "64px 72px",
        fontFamily: "Arial, Helvetica, sans-serif",
      }}
    >
      <div
        style={{
          fontSize: 34,
          fontWeight: 700,
          letterSpacing: "-0.04em",
        }}
      >
        Nothing
      </div>
      <div style={{ display: "flex", flexDirection: "column", gap: 24 }}>
        <div
          style={{
            maxWidth: 940,
            fontSize: 78,
            lineHeight: 0.98,
            fontWeight: 700,
            letterSpacing: "-0.065em",
          }}
        >
          Create graphics, animation, and film.
        </div>
        <div style={{ color: "#666666", fontSize: 28 }}>
          Editable .nothing scenes and .timeline film compositions
        </div>
      </div>
    </div>,
    size
  );
}
