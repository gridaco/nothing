import { filmAt, films, type Film } from "@/lib/film-examples";
import { filmDocsRoute, siteOrigin } from "@/lib/shared";
import { ArrowUpRight, Download } from "lucide-react";
import Link from "next/link";
import Image from "next/image";
import { FilmPlayer } from "./film-player";
import styles from "./films.module.css";

const gallery = filmDocsRoute + "/examples";
const tutorial = filmDocsRoute + "/character-motion";

function DownloadProject({ id }: { id: string }) {
  return (
    <a href={`/film/${id}.zip`} download className={styles.download}>
      <Download size={16} aria-hidden="true" /> Download project
    </a>
  );
}

function FilmCard({ film }: { film: Film }) {
  return (
    <article className={styles.card}>
      <div className={styles.actions}>
        <Link href={`${gallery}/${film.id}`}>
          {film.title} <ArrowUpRight size={18} aria-hidden="true" />
        </Link>
        <a
          href={`/film/${film.id}.zip`}
          download
          aria-label={`Download ${film.title} project`}
        >
          <Download size={15} aria-hidden="true" /> ZIP
        </a>
      </div>
      <FilmPlayer film={film} />
    </article>
  );
}

export function FilmShowcase({ url }: { url: string }) {
  if (url === filmDocsRoute)
    return (
      <aside className={styles.intro}>
        <Image
          unoptimized
          src="/film/pip/18.webp"
          width={560}
          height={256}
          alt="Two Pip robots share one drawing. The right one blinks."
        />
        <div>
          <h2>Try a single edit</h2>
          <p>
            Turn a drawing into a character and direct two performances on one
            timeline.
          </p>
          <div className={styles.links}>
            <Link href={tutorial}>Build a character</Link>
            <Link href={gallery}>Watch the films</Link>
          </div>
        </div>
      </aside>
    );
  if (url === filmDocsRoute + "/authoring-trials")
    return (
      <div className={styles.links}>
        <a href="/film/trials.zip" className={styles.download} download>
          <Download size={16} aria-hidden="true" /> Download both examples
        </a>
        <Link href={tutorial}>Build a character from scratch</Link>
      </div>
    );
  if (url === tutorial)
    return (
      <div className={styles.links}>
        <DownloadProject id="pip" />
        <Link href={gallery}>Explore the examples</Link>
        <Link href={filmDocsRoute + "/authoring-trials"}>
          Try two more edits
        </Link>
      </div>
    );
  if (url === gallery)
    return (
      <section aria-label="Editable examples" className={styles.collection}>
        <div className={styles.heading}>
          <h2>Try a single edit</h2>
          <Link href={tutorial}>
            Build your first character{" "}
            <ArrowUpRight size={16} aria-hidden="true" />
          </Link>
        </div>
        <div className={styles.grid}>
          {films.map((film) => (
            <FilmCard key={film.id} film={film} />
          ))}
        </div>
      </section>
    );
  const film = filmAt(url);
  if (!film) return null;
  const root = `/film/${film.id}`;
  return (
    <section className={styles.detail} aria-label={film.technique}>
      <FilmPlayer film={film} detail />
      <div>
        <Link href={gallery}>← All example films</Link>
        <h2>{film.technique}</h2>
        <p className={styles.info}>
          {film.frames} frames · 24 fps · {film.size.join(" × ")}
        </p>
        <DownloadProject id={film.id} />
        <div className={styles.links}>
          <a href={`${root}/${film.entry}`}>
            {film.entry === "composition.timeline" ? "Timeline" : "Scene"}
          </a>
          <a href={`${root}/${film.source}`}>{film.source}</a>
          <a href={`${root}/preview.mp4`}>MP4</a>
        </div>
        <h3>Compare frame {film.frame}</h3>
        <p>
          <a href={`${root}/poster.webp`}>Before</a> ·{" "}
          <code>{film.original}</code>
          <br />
          {film.before}
        </p>
        <p>
          <a href={`${root}/edit.webp`}>After</a> · <code>{film.edited}</code>
          <br />
          {film.after}
        </p>
        {film.entry === "composition.timeline" && (
          <Link href={tutorial}>Learn how to build a character →</Link>
        )}
      </div>
    </section>
  );
}

// Site pages and the film files have stable, separate URLs. Describe the
// resources that a reader can actually see and download without executing JS.
export function FilmStructuredData({
  url,
  title,
  description,
}: {
  url: string;
  title: string;
  description?: string;
}) {
  if (!url.startsWith(filmDocsRoute + "/")) return null;
  const film = filmAt(url);
  const data = {
    "@context": "https://schema.org",
    "@type": url === gallery ? "CollectionPage" : "TechArticle",
    url: siteOrigin + url,
    name: title,
    description,
    ...(url === gallery && {
      mainEntity: {
        "@type": "ItemList",
        itemListElement: films.map((entry, i) => ({
          "@type": "ListItem",
          position: i + 1,
          name: entry.title,
          url: `${siteOrigin}${gallery}/${entry.id}`,
        })),
      },
    }),
    ...(film && {
      image: `${siteOrigin}/film/${film.id}/poster.webp`,
      about: film.technique,
      associatedMedia: [
        {
          "@type": "MediaObject",
          contentUrl: `${siteOrigin}/film/${film.id}/preview.mp4`,
          encodingFormat: "video/mp4",
          name: film.title,
          description: film.description,
          thumbnailUrl: `${siteOrigin}/film/${film.id}/poster.webp`,
        },
        {
          "@type": "MediaObject",
          contentUrl: `${siteOrigin}/film/${film.id}.zip`,
          encodingFormat: "application/zip",
          name: film.title + " editable film project",
        },
      ],
    }),
  };
  return (
    <script
      type="application/ld+json"
      dangerouslySetInnerHTML={{
        __html: JSON.stringify(data).replace(/</g, "\\u003c"),
      }}
    />
  );
}
