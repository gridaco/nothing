# Working on this N4 film

Start with [composition.timeline](composition.timeline) for the timeline and [main.xml](main.xml) for the artwork. The initial film has one two-second shot at 24 fps. Edit the sequence to make the first shot, and change the index when the edit needs different timing or another shot.

Use the [N4 film skill](.agents/skills/n4-film/SKILL.md) for artwork, timing, and checking an edit. The [local guide](llms.txt) shows how to run the CLI from this folder or review in the viewer.

An Assistant comment from the editor can include a captured frame, layer, clip, media item, or picture region. Start with that attachment and the request in the message. Use the [context inspection commands](llms.txt#inspect-an-editor-comment) if the request needs more detail.

Read the [alpha notes](alpha.txt) before opening this film in a newer N4 build or migrating it.
