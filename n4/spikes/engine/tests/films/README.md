# Films the editor tests open

Each folder is a small film. A test copies it to a temporary folder, adds the
font it names from the Signal Atlas example, and opens it there.

They are files, and not text inside a test, so that a change of format can
convert them with the same tool that converts any other film. A test here
asserts through the editor's requests: what a layer has, what a value is after
an edit, and what the picture shows. The tests that compare bytes live beside
the code that reads and writes the format.

- `properties` is the film the properties tests edit.
- `properties-edited` is the same film with three values of its title changed
  by hand. An edited film has to list the same values as this one.
- `keys` is the film the key tests edit. Its card starts at frame 12 of the
  film, and its mark is inside a group that starts four frames into the card,
  so a key at frame 0 of the mark's clock is at frame 16 of the film.
- `keys-edited` is the same film with the plate moved by two keys and the
  mark's turn held, keyed once more and ended later, by hand.
