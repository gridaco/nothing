import Link from "next/link";
import { ArrowRight } from "lucide-react";

export default function HomePage() {
  return (
    <main className="landing">
      <section className="landing__hero">
        <span className="eyebrow">Native preview</span>
        <h1>Nothing</h1>
        <p>
          A creative engine for graphics, animation, and film. Create editable
          artwork in <code>.nothing</code> scenes, then arrange scenes and media
          with a <code>.timeline</code> index to edit, play, and export a film.
        </p>
        <div className="landing__actions">
          <Link href="/docs/quickstart" className="button button--primary">
            Try the preview <ArrowRight size={15} aria-hidden="true" />
          </Link>
          <Link href="/docs/format" className="button">
            .nothing scene format
          </Link>
          <Link href="/docs/film/examples" className="button">
            Example films
          </Link>
        </div>
      </section>
      <footer className="landing__footer">
        <a href="https://github.com/gridaco/nothing/releases">Release notes</a>
        <Link href="/docs/wg">Engine development</Link>
      </footer>
    </main>
  );
}
