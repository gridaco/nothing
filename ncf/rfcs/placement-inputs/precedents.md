# Where a title gets its words

Two uses of a title show different destination names. The editor changes
one name and the designer later changes the entrance. The key distinction
is **where the editor's value lives after the change**.

| Mechanism | Where the variation lives | Consequence for the next edit |
| --- | --- | --- |
| Remotion props | Inputs to a composition in code | Render the composition again with the desired data |
| After Effects Essential Properties | An exposed property on the nested use | The name can diverge while other properties stay linked |
| Motion titles | Editable template text and published controls in Final Cut Pro | The designer chooses which adjustments the editor gets |
| Rive data binding | An instance of a typed data model | Two artboards can consume different records or share one |
| Lottie slots | A value looked up by slot ID in the animation | Properties with the same ID can change together |
| SVG `use` | Styles inherited through the referencing element | Unspecified paint can vary while the referenced geometry remains shared |

These comparisons describe documented behavior. The destination edits
are applications of those mechanisms, not cross-product rendering tests.

## Generate the title with arguments

[Remotion](https://www.remotion.dev/docs/passing-props) passes input
props to a React composition. Defaults give the author something to
preview. Render-time JSON can replace those defaults. The component can
choose between layouts, calculate line length or produce a different
number of elements. Two calls can produce two destinations from one
function. Revising the shared motion means running the updated component
with the retained inputs. A rendered movie alone cannot repeat that edit.

## Publish an editable property

[After Effects Essential Properties](https://helpx.adobe.com/after-effects/desktop/motion-graphics/essential-properties/essential-properties.html)
let a designer expose selected properties, including Source Text, when
nesting a composition. An unchanged property tracks its source. Editing
one property's value on a use breaks that property's link. The designer
can still change the linked entrance motion for both uses.

Pull discards the local change and restores the link. Push changes
the source and relinks the edited property. Other uses still linked to
that property receive the change. Those outcomes distinguish “restore
the default here” from “make this the default everywhere.” The text
property describes a text layer. This precedent alone says little about
replacing a single styled run inside a line.

[Apple Motion titles](https://support.apple.com/en-asia/guide/motion/motn141bb14b/mac)
let a designer animate placeholder text and an editor supply the final
words in Final Cut Pro. The designer can separately
[publish controls](https://support.apple.com/en-sg/guide/motion/motna47583a5/mac)
such as a slider or a rig widget. The editor can change a destination
without gaining access to every detail of how it enters. The documented
workflow establishes a template interface. It does not by itself establish
how an existing cut inherits later template revisions.

## Bind artwork to data

[Rive view models](https://rive.app/docs/editor/data-binding/view-models)
describe typed properties, including strings and colors. A model
describes the fields. An instance supplies their values. A designer
can export named instances in the artwork file. Separate instances let
one destination change independently, while a global model can carry
a shared value such as a brand color.

The [web runtime](https://rive.app/docs/runtimes/web/data-binding)
can bind a default or named instance and change values at runtime.
Initial bindings take effect as the artboard or state machine advances.
Binding two artboards to distinct records addresses independence during
playback. Saving an editor's runtime changes for the next session is a
separate persistence question.

## Replace a value by name

[Lottie slots](https://lottie.github.io/lottie-spec/latest/specs/helpers/#slots)
associate a property with a slot ID. A dictionary entry can supply the
replacement for multiple properties bearing that ID. This suits a
shared accent repeated across many layers.
[dotLottie 2.0](https://dotlottie.io/spec/2.0/) can package themes and
name an initial theme for an animation. An animation-wide substitution
does not distinguish the left and right uses of the same artwork. That
requires an additional choice about the scope of each lookup.

## Inherit a style

The [SVG 2 reuse and inheritance example](https://www.w3.org/TR/SVG2/struct.html#UseElement)
shows how an instance can inherit a fill through `use` while retaining
properties specified directly on the referenced shape. A designer can
leave paint open for each caller. Explicit local styles and selector
matching affect which value wins. This mechanism can give each station
a different accent. It supplies no argument for replacing a literal
destination inside the referenced text.
