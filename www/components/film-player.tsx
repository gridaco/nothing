"use client";

import type { Film } from "@/lib/film-examples";
import Image from "next/image";
import { Play } from "lucide-react";
import { useRef, useState } from "react";
import styles from "./films.module.css";

export function FilmPlayer({
  film,
  detail = false,
}: {
  film: Film;
  detail?: boolean;
}) {
  const player = useRef<HTMLVideoElement>(null);
  const [view, setView] = useState<"film" | "before" | "after">("film");
  const [started, setStarted] = useState(false);
  function play() {
    setView("film");
    setStarted(true);
    void player.current?.play().catch(() => {
      // If playback is blocked, the browser's play and download controls remain available.
    });
  }
  const screenActive = started && view === "film";
  const root = `/film/${film.id}`;
  const edited = view === "after";

  return (
    <figure className={styles.player} aria-label={film.title}>
      <div className={styles.screen} data-film={film.id}>
        <video
          ref={player}
          hidden={!screenActive}
          aria-label={`${film.title}, silent film`}
          width={film.size[0]}
          height={film.size[1]}
          poster={`${root}/poster.webp`}
          src={`${root}/preview.mp4`}
          preload="none"
          controls
          muted
          playsInline
          loop
        />
        {!screenActive && (
          <Image
            unoptimized
            src={`${root}/${edited ? "edit" : "poster"}.webp`}
            width={film.size[0]}
            height={film.size[1]}
            alt={edited ? film.after : film.before}
          />
        )}
        {!started && view === "film" && (
          <button
            type="button"
            className={styles.play}
            onClick={play}
            aria-label={`Play ${film.title}`}
          >
            <span>
              <Play size={13} fill="currentColor" aria-hidden="true" />
              0:{String(Math.round(film.frames / 24)).padStart(2, "0")}
            </span>
          </button>
        )}
      </div>
      <figcaption>
        <div
          className={styles.switches}
          role="group"
          aria-label={`${film.title} preview`}
        >
          <button type="button" aria-pressed={view === "film"} onClick={play}>
            <Play size={13} aria-hidden="true" /> Film
          </button>
          {(["before", "after"] as const).map((mode) => (
            <button
              key={mode}
              type="button"
              aria-pressed={view === mode}
              onClick={() => {
                player.current?.pause();
                setView(mode);
              }}
            >
              {mode === "before" ? "Before" : "After"}
            </button>
          ))}
          <span>Frame {film.frame}</span>
        </div>
        {!detail && (
          <div className={styles.change} aria-live="polite">
            {view === "film" ? (
              film.description
            ) : (
              <>
                <code>{edited ? film.edited : film.original}</code>{" "}
                {edited ? film.after : film.before}
              </>
            )}
          </div>
        )}
      </figcaption>
    </figure>
  );
}
