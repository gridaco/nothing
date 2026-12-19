# Scripts and the working edit

An editor asks a script to inspect a title that appears twice and
correct the second use. Which copy of the work does the script see?
What does “second” identify after a recut? Where does the correction
land, and who can undo it?

| System | What the caller obtains | What that establishes |
| --- | --- | --- |
| [OpenTimelineIO](#reading-a-cut) | An editorial timeline | The clip's timing in several coordinate systems |
| [Blender](#which-scene-is-open) | Application data in a particular runtime | Which scene the interpreter can inspect |
| [DOM and Playwright](#a-list-a-handle-and-a-query) | A list, a node or a search | What stays fixed after a change |
| [OpenUSD](#where-an-edit-lands) | A composed scene and an edit target | How a scene path maps to authored data |
| [Premiere and Aseprite](#who-can-undo-the-change) | Actions or a transaction in the application | Which changes travel together through history |
| [Language Server Protocol](#who-applies-a-suggestion) | Document contents and a way to propose edits | Which party applies the change |
| [Google Docs](#when-someone-else-has-edited) | A document revision and a write policy | Whether to refuse or reconcile intervening changes |

## Reading a cut

[OpenTimelineIO 0.18](https://opentimelineio.readthedocs.io/en/v0.18.0/)
reads and writes editorial decisions. A timeline can refer to external
media. The media bytes and a running editing application are unnecessary
for many questions about the cut.

A clip's [time ranges](https://opentimelineio.readthedocs.io/en/v0.18.0/tutorials/time-ranges.html)
distinguish the selected part of the source, its placement in the
parent and the portion left by the parent's trim. Suppose two clips
start at 8 and 52 on one track. At a common rate, with no time effects,
their source in-points are 0 and 14. Track frames 30 and 60 both map
to source frame 22. Trimming the parent can hide one appearance while
leaving the source selection intact. Equal source times alone cannot
say which appearance is on screen.

## Which scene is open?

[Blender's embedded interpreter](https://docs.blender.org/api/main/info_overview.html)
lives with the application. A script using its data API can inspect the
currently loaded scene. Some operations also depend on the active
window, area or selection.

The [standalone module documented in Blender 3.5](https://docs.blender.org/api/3.5/info_advanced_blender_as_bpy.html)
initializes a scene from factory startup data. Importing `bpy` in
another interpreter resembles starting Blender in the background.
Opening a saved file there loads a separate copy. The same module name
gives no connection to a scene being changed in a running application.

## A list, a handle and a query

[DOM selection](https://developer.mozilla.org/en-US/docs/Web/API/Document/querySelectorAll)
returns a static list of matching elements in document order. The list
keeps its membership. The objects in it are still elements, so a change
to a title's text can be visible through an earlier result.

[Playwright](https://playwright.dev/python/docs/api/class-elementhandle)
distinguishes a handle to a particular element from a locator that
repeats a search when an operation runs. After two titles exchange
positions, the old second node and the new second match may differ.
A recycled element can also keep its identity while displaying different
content. [Strict matching](https://playwright.dev/python/docs/locators#strictness)
detects multiple matches for an operation that needs one target. A
single match can still be a replacement.

## Where an edit lands

In [OpenUSD](https://openusd.org/release/api/class_usd_edit_target.html)
an edit target identifies a layer and a mapping from paths in the
composed scene to paths in that layer. A model referenced at two
different shot paths can map back to the same authored model.
An [edit context](https://openusd.org/release/api/class_usd_edit_context.html)
can select a different destination for a scope and restore the previous
target on exit.

[Scenegraph instancing](https://openusd.org/release/api/_usd__page__scenegraph_instancing.html)
adds a constraint. An instance proxy permits inspection of a descendant
through an instance path. Editing through the proxy is forbidden.
Properties on the instance itself can be overridden. An independent
change to a descendant may require giving up instancing for that use.

## Who can undo the change?

In [Premiere Pro UXP](https://developer.adobe.com/premiere-pro/uxp/ppro-reference/classes/project/)
a plugin can obtain the active project. `lockedAccess` holds the
project steady during a callback. `executeTransaction` groups actions
into an undoable change and can run within that callback. Holding a
stable view and choosing the size of an undo step are separate operations.

[Aseprite](https://www.aseprite.org/api/app) exposes a transaction
around a script function. Successful edits form one undo step with an
optional label. Failure reverses the changes made in the transaction.
The API separately reports whether a user interface is available.
A batch script cannot assume it can ask the artist in a dialog.

## Who applies a suggestion?

The Language Server Protocol 3.17 separates knowing what to change
from applying it. Once a client [opens a document](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/textDocument/didOpen.md),
the client manages its contents. The server must use that text even
if it could read the same path on disk.

A [document edit](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/types/textDocumentEdit.md)
can identify the version on which a proposed correction depends.
If the client advertises support, the server can
[ask it to apply the edit](https://github.com/microsoft/language-server-protocol/blob/gh-pages/_specifications/lsp/3.17/workspace/applyEdit.md).
The client reports whether it did so and can explain a refusal.
That acknowledgement says nothing about the granularity of undo.

## When someone else has edited

[Google Docs write controls](https://developers.google.com/workspace/docs/api/reference/rest/v1/documents/batchUpdate)
offer two policies for a batch. A required revision must still be the
latest or the server refuses the write. A target revision permits the
server to reconcile recent intervening changes. A target too far behind
is rejected. These policies are independent of
[batch atomicity](https://developers.google.com/workspace/docs/api/how-tos/batch).
Even a batch that applies in full can express the wrong correction if
the author's assumption about the second title was wrong.
