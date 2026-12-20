# Publishing a Nothing feature through examples

Start with the edit a designer should be able to make. The reader should
be able to see its effect, predict a frame, make the edit and verify that
the rest of the shot stayed intact. [Character rig and motion](character-motion.md)
is a worked example of this process.

Choose a gallery film whose action a viewer can describe without reading
the project or the spec. A wave and a sideways glance both pass that test.
When the point is a timing rule or another edge case, put the smallest
example that demonstrates the rule beside it in the specification. Give
the expected frame and keep a conformance check for the behavior.

## A film someone can take away

1. Give the film a subject, an intentional opening frame and a short,
   readable action. Keep the viewer’s attention on one change. Look at
   full size, the gallery card and the cover at the scale of Recent Projects.
2. Put the [editable project](../examples/README.md) in its own folder.
   Include a timeline with markers at the comparison frames, scenes, all
   resources and a [cover](../format/spec/project-format.md#optional-project-cover).
   Validate an extracted copy away from the original tree. Record source
   and license for every asset under the [asset policy](assets.md).
3. Write the smallest useful edit in its README. Name the file, owner,
   existing value, replacement and frame. Give a control observation too.
   In [Wren](../examples/wren/README.md), delaying the second wave changes
   the open palm to a curled hand at frame 210. The raised shoe stays in
   place. Explain in-points and clock differences where they matter.
4. Render the actual timeline. Keep a short playable preview, a still and
   the edited version at the same frame in the documentation media folder.
   Supply a repeatable check for the stated effect and the unchanged control.
   [Character film checks](../tools/character-films.py) cover Wren and Arcade.
   Update the [media inventory](media.sha256) after inspecting the results.

## A guide someone can learn from

- Give a new author a complete worked project from an empty folder. Show
  exactly which file owns each edit and which commands validate and render it.
  Derive downloads from the tested sources. [Pip](character-motion.md) and
  its [snippet check](../tools/check-character-guide.py) illustrate this.
- Link the guide and projects from the [film guide](../llms.txt), [catalog](../examples/README.md),
  relevant format guides and [film skill](../skills/nothing-film/SKILL.md).
  Explain support limits and the difference between source editing and
  interactive editor tools.
- Register the pages, controls and downloadable media in the
  [website publishing list](../../www/lib/film-examples.ts). Follow the
  [website checks](../../www/README.md). Confirm the canonical page, title,
  summary, social image, search results, standalone Markdown, text indexes
  and full exports. Include the new inputs in CI and the deployment allowlist.
- Give an independent author just the public index and a fresh brief that
  changes the subject and timing. Ask for an original, a modification and
  predictions before any renderer feedback. Save the untouched source,
  the edit and the outcome. Fix ambiguities at their source. The
  [two character trials](authoring-trials/README.md) include the first takes
  and executable predictions.

## Review before release

Review the film in motion and both stills side by side. Report the tested
build, device, optional dependencies, any unresolved rights or unsupported
workflows, and the smallest decision still needed. Local production checks
establish what the site will serve. Verify the public URLs and downloads
after deployment. Track search indexing separately.
