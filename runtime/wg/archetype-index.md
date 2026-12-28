# Ledger cases for the foundation review

[Standing method](archetypes.md) · [Candidate rules and owners](archetype-study.md) · [Source inventory](sdk-harness/inventory.md)

**17 December 2026 · 110 distinct headings.** The production ledger
contributes 53 headings and the SDK register 65, with eight in common.
The [five edits](sdk-harness/five-edits.md) and six new [film and animation
jobs](sdk-harness/film-animation.md) extended the initial 88 cases to 99.
The [M9 audit](sdk-harness/completeness.md) adds eleven comparisons and
retains both meanings of push-in and picture-in-picture.
**[M11 reconciliation](sdk-harness/foundation.md) · 18 December 2026.**
Each source heading appears once below, including aliases. The index
uses the distinction most likely to be lost in the proposed comparison.
Other dependencies can still matter. The comparisons are design probes,
with no implication of execution, native support or approval.

Keep the original vocabulary in the two source ledgers. At each review,
compare the set of terms here with the combined inventory, record new
counterexamples and retain the reasoning for splits. A heading can move
without changing its evidence or the meaning of a saved file.
Run `python3 wg/sdk-harness/check_ledger.py` from Nothing to check the
headings and the [coverage counts](ring-0.md#coverage-and-residual-cases).

Read [Ring 0](ring-0.md) as the rules at risk and [Ring 1](ring-1.md)
as the operations contributing to the comparison. A dash means no P
operation is needed for the deciding step. For an open question the
listed operations are the smaller controls that fall short.

- **Direct** uses an existing operation at its owner, possibly native only.
- **Compose** combines existing operations, supplied data or ordinary
  calculation. Check the stated preconditions before choosing it.
- **External** leaves the deciding step to a producer, specialist pass,
  operator or human judgment. A native pass may already exist.
- **Open** identifies a missing relationship, input or rule for the
  stated in-project result. A narrower recipe can still work.

These routes answer the distinguishing edit. For shared names keep
both source claims in view. Use the [inventory](sdk-harness/inventory.md)
for the separate evidence grade and trial decision.

## Authored identity

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Caption cue | Move a page break while retaining word times and original text. | R0.1, R0.4 | P01, P02 | Compose | Retain word IDs, copy and addresses. Regroup pages and issue span keys again. |
| Character performance | Delay one play of a shared wave. The other play, underlying action and march keep their timing. | R0.1, R0.3, R0.4 | P02, P06, P12 | Compose | Check the action and play schedule before patching the received source. One play on just one linked copy is a stronger, open request. |
| Editable bar chart | Edit a single count in the delivered chart without redrawing bars. | R0.1 | P01, P04, P12 | Compose | Keep labels and bars distinct in the source. A live link from count to length needs the generating rule. |
| Editable text | Reopen and correct spelling. Outlines can pass a pixel comparison. | R0.1 | P01, P04, P12 | Direct | Save literal spans and address the copy in a supported source edit. An outline has lost the letters. |
| Instance override | Reorder and temporarily hide the overridden part, then remove it permanently. | R0.1, R0.9 | P01, P12 | Open | A producer can reconcile explicit roles. Without a roster the same missing target can mean deletion or a broken match. |
| Make independent | Change shared geometry after detaching one instance. Only linked uses follow. | R0.1, R0.3, R0.9 | P06, P07, P12 | Compose | Copy the definition beside its inputs and rewrite the selected reference on a detached revision. Fork shared ancestors first. A live commit needs a writer. |
| Parameter and action discovery | Give an action and a bounded input the same name. List both declarations on the owner, exclude computed outputs and leave linked declarations with their sources. | R0.1, R0.7 | P13 | Direct | Read names by kind in one document. Exclude driven, combined and spring outputs. Re-read on revision. |
| Pose grid | Move a pose column after another artist adds a correction. Delete every target for one part to expose incomplete recovery. | R0.1, R0.2, R0.9 | P01, P12 | Compose | Use the reviewed part list and prior target rows, check surviving corrections, then patch just the missing rows. Stop on conflict. |
| Reading pause | Reinstate a pause while keeping the original overlay available. | R0.1, R0.4, R0.9 | P06, P12 | Compose | Retain original times and overlay bytes alongside the analysis mask. Reapply only the selected omissions. |

## Occurrences and intervals

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Chapter marker | Shorten the previous shot. Move the bound chapter and retain an unrelated ruler note. | R0.1, R0.3, R0.4 | P06, P12, P13 | Compose | Compute V1 starts, then issue ruler points. Change a saved point through its owning file and marker ID. |
| Clip marker | Trim away the cue, then extend the clip. A hidden point still has an owner. | R0.1, R0.3, R0.4 | P06, P07, P13 | Compose | Intersect the local cue with each source window. Keep the original point even when its projection vanishes. |
| Cross dissolve | Center a blend on the cut. Shorten the outgoing source by one required frame and check which handle is missing. | R0.3, R0.4, R0.6 | P02, P06, P10 | Compose | Extend both windows against declared supply. Fade the upper opaque shot once. A centered blend can lack either handle. |
| Find uses / source usage | Slip a parent and look up the same instant through two child paths. | R0.3, R0.4, R0.7 | P06, P07 | Compose | Invert each clipped row with its adjusted in-point exactly once. Require an entry, catalog and complete report from one revision. |
| Handles (head and tail handles) | Extend both ends. Distinguish unused available material from missing media. | R0.3, R0.4 | P06 | Compose | Subtract the requested window from the producer’s declared available interval on both ends. Unknown extent stays unknown. |
| Hard cut (straight cut) | At the shared boundary exactly one adjacent picture row is active. | R0.3 | P06 | Direct | Use adjacent half-open rows on one track. The right row owns the boundary. |
| J-cut (split edit) | Advance incoming sound while outgoing picture continues. One active clip cannot name both. | R0.3, R0.6 | P06, P11 | Compose | Start the sound row early. Evaluate the mix on its own sample grid while the old picture continues. |
| Slip edit | Change the source window without moving its occupied interval. | R0.3, R0.4 | P06 | Direct | Change the source head and retain both parent endpoints. Recheck available material. |

## Selecting samples

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Animate on twos (shoot on twos, animation on twos) | Apply pairing on opposite sides of a rate conversion. Compare at the first disagreement. | R0.3, R0.4 | P02, P05 | Compose | Pair indices on the selected grid and advance the pan separately. Choose which side of conversion owns the pair. |
| Exposure sheet | Extend just the middle hold of three unequal exposures. Background samples must keep advancing. | R0.3, R0.4 | P02, P06 | Compose | Sum individual hold lengths, select one cel per interval and leave the background clock alone. A moving cel can still animate. |
| Frame rate conversion | Choose a picture for a time between two source ticks. Require the selection policy. | R0.3, R0.4, R0.7 | P06, P09 | Direct | Map to exact local time, then ask the media reader for its containing presentation interval. Do not round a property key. |
| Freeze frame | Extend the display interval while continuing to request one instant. | R0.4, R0.8 | P05, P09 | Compose | Capture one result and reuse it for the interval. Repeating a callback address can yield a new result. |
| Line boil, texture boil | Keep the pose fixed while ink variation advances. | R0.4, R0.5 | P01, P02 | Compose | Key the mark or substitute ink drawings on a second cadence. Preserve the pose keys. |
| Loop | Seek across the seam without appending the first sample twice. | R0.3, R0.4 | P05, P06 | Compose | Reduce elapsed ticks modulo the positive cycle length. Exclude the duplicate end and keep the source seek policy. |
| Procedural variation | Insert a particle and reverse seek order. Existing IDs must keep their original trajectories at a fixed seed. | R0.1, R0.5, R0.8 | P01, P02 | Compose | Derive each sample from stable item identity, seed and local time. Insertion cannot consume another item’s random sequence. |
| Retime | Shorten an approach while preserving a terminal hold and other track clocks. | R0.3, R0.4 | P02, P06 | Compose | Remap only the approach from original addresses, reserve the final hold and reject colliding keys. A crop alone loses the arrival. |

## Properties and cues

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Action / Play | Play one gesture twice. Retime the second play and compare its release to the independently moving base. | R0.1, R0.3, R0.4 | P02 | Direct | Schedule distinct plays with their own rate and release. The base keeps advancing. Action rate has its own mapping. |
| Animated type size | Change the parent size during a local override. At release the span inherits the current parent size. | R0.1, R0.4 | P01, P02 | Direct | Key the span size and release to the current inherited value. Recompute layout on that sample. |
| Camera cut | Switch the camera selector and keep both camera paths and subject time running. | R0.1, R0.4 | P02, P13 | Direct | Declare views once. Hold the selector on the scene clock while both paths continue. |
| Clip gain | Move a clip. Determine whether gain follows its placement or the source. | R0.3, R0.4, R0.6 | P06, P11 | Direct | Put static gain on the placement. Animated gain on an intersecting audio path exceeds the current Nothing profile. |
| Easing | Compare a four-frame curve with linear keys sampled at every second frame. Check the first intermediate value. | R0.4, R0.7 | P02, P08 | Compose | Author the intended curve or key an approximation. Check intermediate values and keep the endpoint addresses exact. |
| Focus pull (rack focus) | Move the focus plane with subjects at two depths. A uniform blur can match just one plane. | R0.4, R0.5, R0.6 | P09 | External | Use the scoped spatial optics trial or a depth-aware renderer. A painted band has no subject depths. |
| Gate weave | Move printed marks together while a later overlay stays steady. | R0.4, R0.6 | P01, P02 | Compose | Key a common parent for the printed layers. Place the stable overlay outside that parent. |
| Kinetic typography | Correct a word and delay only its entrance. Compare the shared exit. | R0.1, R0.4 | P01, P02, P14 | Compose | Retain copy and entrance times, reshape changed text and keep a separate group exit. |
| Parallel and sequential animation | Change which action lasts longest. Its successor follows the new finish while a separate exit stays fixed. | R0.4 | P02 | Compose | Sum runs in series, take the maximum of concurrent ends and check the fixed deadline before writing keys. |
| Push-in | Reframe a second subject with center and zoom alone. Then move relative to two depths and compare with cropping a flattened image. | R0.1, R0.4, R0.5 | P02, P09 | Compose | Use center and zoom tracks for a flat view. A physical push through depth needs the spatial camera owner. |
| Relative timing | Move a click and preserve offsets on both sides of the cue. | R0.4 | P02 | Compose | Add signed offsets to the revised anchor and check all resulting addresses before insertion. |
| Saved performance | Delay one copy of an action. Both plays on that copy move while its blink and the other copy keep time. | R0.1, R0.3, R0.4 | P06, P13 | Direct | Supply the delay on that reference’s source clock. It moves every play of the action there. |
| Source text | Switch one leaf on an exact frame and verify surrounding spans and prior copy after a backward seek. | R0.1, R0.4 | P01, P02 | Direct | Hold literal copy on one leaf. Keep adjacent spans and reshape the chosen text at each sample. |
| Stagger | Insert another entrance at fixed spacing and detect a missed exit. | R0.1, R0.4 | P02 | Compose | Enumerate starts from stable order and spacing. Check the last finish before emitting any keys. |
| Visibility interval | Reveal a fading group halfway through. Compare its opacity to the uninterrupted version. | R0.4, R0.6 | P01, P02 | Compose | Hold the outer group’s opacity over the union of open intervals. Keep the independent fade on its child. |

## Geometric relationships

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Draw-on (write-on, for lettering) | Reroute the stroke. The visible end and the following tip must still agree. | R0.2, R0.4 | P02, P03 | Compose | Use one contour and the same progress addresses for stroke trim and the attached tip. Recompute both after rerouting. |
| Follow a path | Lengthen the path. Compare a fixed travel distance with a fixed fraction and check orientation. | R0.2 | P03 | Direct | Use the host’s contour locator and tangent. Recalculate a fraction for a requested fixed distance when length changes. |
| Following a target | Move only the button in a saved scene. Check whether the independently drawn cursor still points to it. | R0.1, R0.2 | P01, P03 | Compose | A group carries translation. Use a bounds locator for resizing. A pivot follower follows the pivot only. |
| Mesh pin | Repaint the triangle under a token. Recover contact while preserving the token’s own motion. | R0.1, R0.2, R0.9 | P01, P03, P12 | Open | Supplied triangle weights can reconstruct contact on known artwork. Repainting can erase the correspondence. Require artist selection before rebinding. |
| Progress meter | Resize the bar. Its follower moves while a stamped pin remains in place. | R0.1, R0.2, R0.4 | P01, P02, P03 | Compose | Animate width and attach the follower to the right edge. Keep the starting pin in the fixed frame. |
| Text on a path | Lengthen the name on a moving arc. Check tangent, spacing and which positions depend on reshaping the text. | R0.2, R0.7 | P01, P03, P14 | Compose | Shape the new label, place safe pieces by measured offsets and follow the tangent. Repeat layout after edits. |
| Vertex progress | Visit a waypoint twice. Reroute the first leg and preserve both arrival cues by visit. | R0.2, R0.4, R0.7 | P02, P03 | Compose | Accumulate the supplied polyline lengths by visit, normalize once and bind distinct cues. A coordinate alone loses the second visit. |

## Spatial inputs and coordinates

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Bevel and emboss, specular highlight, chrome type | Reverse the light. Identify whether the highlight follows the raised edge or stays painted. | R0.5, R0.6 | P01, P10 | External | A painted highlight can be authored directly. A relit edge requires a relief field, lighting and reflection policy in the painter. |
| Bloom | Place a bright point just outside a requested tile. Compare with the full image. | R0.5 | — | External | Filter a bright-pass image with the required neighbourhood and expanded output. The renderer supplies pixels beyond the tile. |
| Chroma bleed and Y/C delay | Delay chroma alone. A luminance edge should keep its registration. | R0.5, R0.6 | — | External | In the signal processor split luma from chroma, delay the latter and recombine on the same scan grid. |
| Chromatic aberration | Shift the optical center. Compare channel separation at the old and new center. | R0.5 | — | External | The optics pass must sample color channels at distinct positions around a declared lens center. |
| Color grade | Warm a plate below an unchanged overlaid route. Check the color space and affected input. | R0.5, R0.6 | P06, P10 | External | Use the native per-channel grade on the plate before placing the clean overlay. Preserve working space and check the translucent edge. |
| CRT scanlines and phosphor mask | Crop the picture. Check mask phase against display coordinates. | R0.5 | P01, P10 | Compose | Lay a repeating mask in fixed display coordinates and crop the result. Reanchoring the pattern to the crop loses phase. |
| Diffusion, halation | Read a highlight across the crop edge and check fringe color as well as spread. | R0.5, R0.6 | — | External | A finishing pass spreads highlights with declared edge sampling and color response. A uniform source blur loses the original sharp core. |
| Displacement map (turbulent displace for a noise-driven warp) | Move the control image without moving the source. Specify displacement units and edge samples. | R0.5, R0.6 | — | External | The renderer reads a separate control field, converts vectors to source units and applies a declared edge rule. |
| Dot crawl (chroma crawl) | Revisit an edge at another signal phase. Known phase can suffice without previous outputs. | R0.4, R0.5 | — | External | A signal model derives phase from position and clock. Reproduce phase on a seek before considering stored history. |
| Dry-brush texture (broken ink) | Transform the stroke. Specify whether holes follow the paper or the mark. | R0.2, R0.5 | P01, P10 | Compose | Apply a local textured brush for mark-relative gaps. A paper-relative texture needs a stationary coverage source. |
| Film grain, grain matching | Revisit a frame in a different tile order. Specify coordinates and seed for repeatability. | R0.4, R0.5, R0.8 | — | External | The producer evaluates a seeded field at full-image coordinates and the chosen frame. Tile traversal cannot define the seed. |
| Halftone screen | Change the screen angle and crop. Check that the dot lattice stays registered. | R0.5 | — | External | The print pass samples tone over registered screen cells. Carry origin, pitch and angle through the crop. |
| Head-switching noise | Request only the top of a frame. The disturbance belongs at the original bottom edge. | R0.5 | — | External | Locate the head switch against the complete scan height. A processing tile has no independent bottom edge. |
| Ordered dither | Split a threshold matrix across tiles and compare phase at the seam. | R0.5 | — | External | Evaluate the threshold matrix modulo its dimensions in global coordinates before partitioning output. |
| Tape dropout | Change the crop. A failed line segment must keep its position in the recorded signal. | R0.4, R0.5 | — | External | Key the failed segment by signal line, horizontal span and time before changing the crop. |
| Time-base error (flagging, horizontal tearing) | Compare line-dependent displacement with a single rigid horizontal translation. | R0.4, R0.5 | — | External | The signal processor offsets sampling separately for each line on its own clock. A layer transform supplies only one offset. |
| Tracking error (mistracking) | Place a noisy band across two tiles. Check that its boundaries agree. | R0.4, R0.5 | — | External | Define the disturbed band once in signal coordinates and evaluate each tile against the same bounds and phase. |

## Scope and combination

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Audio crossfade | Solo each overlapping input and compare their envelopes with the sum. | R0.3, R0.4, R0.6 | P06, P11 | External | Prepare each envelope on aligned source intervals before mixing. The NCF gain curve is expressible but Nothing requires static gain on sound paths. |
| Backdrop refraction | Move a patterned backdrop behind the lens while keeping lettering above it sharp. | R0.5, R0.6 | P10 | Open | A blur has no displaced backdrop lookup. The renderer must define access to earlier painting, distortion coordinates and out-of-range samples. |
| Coalescence | Let two glass panes touch, overlap and separate. Compare a shared rim with two individually shaded outlines. | R0.5, R0.6 | P01, P02, P10 | Compose | Animate the operands of a Boolean union. [Stroke and frost the result once](sdk-harness/foundation.md#when-two-windows-touch). Nothing supports the rim. The previewer refuses it. |
| Drop shadow | Change the source silhouette while leaving the backdrop fixed. Check the expanded shadow extent. | R0.5, R0.6 | P01, P10 | Direct | Filter the owner’s alpha and account for the offset and expanded blur extent before compositing. |
| Frosted glass (backdrop blur) | Move a title across the panel in draw order. Only the earlier contribution is softened. | R0.5, R0.6 | P10 | Direct | Soften earlier painting in the same scope. A local mask suffices for fixed coverage. Isolating the group can make the glass clear. |
| Grain dissolve (noise-driven matte) | Freeze the threshold field and swap the two inputs. Check which side survives. | R0.4, R0.5, R0.6 | P02, P10 | Compose | Supply a stable threshold sequence as mask artwork over the outgoing picture. Swap inputs without reseeding the mask. |
| Group mask | Overlap two opaque drawings under one half-opacity mask. Applying coverage twice gives a different overlap. | R0.6 | P10 | Direct | Apply the opening once to the assembled stack. Two independent half masks change overlap alpha. |
| Knockout | Punch through one group. Check which earlier surfaces the hole exposes. | R0.6 | P10 | Compose | Use inverse group coverage or the native destination-out pass in the intended scope. Preserve earlier surfaces outside it. |
| Light wrap | Change only the plate hue. The inside edge should respond. | R0.5, R0.6 | P10 | External | The compositor samples plate color through an interior edge band. A painted rim cannot respond to a new plate. |
| Masked adjustment layer | Add two layers below and one above. Apply the masked operation once to the lower composite. | R0.5, R0.6 | P10 | External | Assemble the lower group first. The finishing pass blends its adjusted result once through the mask, then adds titles. |
| Multiply | Apply white and black ink separately, then change group isolation. | R0.6 | P10 | Direct | Select multiply on the intended owner. Verify which destination it sees when a parent isolates. |
| Picture-in-picture (PiP, inset) | Move the inset while the underlying picture advances on its own clock. Switch layouts without restarting either source. | R0.3, R0.4, R0.6 | P02, P06, P10 | Compose | Keep both source times running and revise placement transforms or layout windows at the switch. |
| Screen and Add (Linear Dodge) | Use two opaque half-intensity channels. Screen gives 0.75 and addition gives 1 in the same working space. | R0.6 | P10 | Open | Screen is defined. A distinct additive operator needs the painter’s working space, range and clipping rule. Screen cannot substitute. |
| Shared matte source | Slip just one mask. Edit the shared art and verify that both masks change at their own in-points. | R0.1, R0.3, R0.6 | P06, P10 | Direct | Reference one file from two owned masks. Give each placement its own window and clock. |
| Track matte (alpha matte, luma matte) | Keep alpha constant and vary brightness. Compare alpha and luminance mattes. Then slip just the placed layer. | R0.2, R0.3, R0.6 | P06, P10 | Open | Local alpha and luminance masks work. Following an arbitrary placed sibling needs a named read with space, clock, scope and cycle rules. |

## Temporal inputs and state

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| De-hum | Split a steady tone across two processing blocks and inspect the join for a filter restart. | R0.5 | P11 | External | Carry notch-filter state between contiguous blocks or replay from a declared start before comparison. |
| Ducking | Keep the bed identical and change prior dialogue. Check detector release after the speech. | R0.5, R0.6 | P11 | External | Feed the detector the dialogue and preserve its release state independently of the bed. Equal current levels can conceal history. |
| Dynamic range compression | Compare equal instantaneous levels preceded by different peaks. | R0.5 | P11 | External | Replay the level detector from its defined boundary. Mix gain alone has no attack or release memory. |
| HPF (high-pass filter, low cut) | Move a block boundary across an impulse. Look for a lost filter tail. | R0.5 | P11 | External | Carry the processor’s filter state across the split. Check the impulse tail against a single uninterrupted pass. |
| LPF (low-pass filter, high cut) | Change cutoff through an edit. Check the parameter clock and carry state. | R0.4, R0.5 | P11 | External | Schedule cutoff changes on the audio clock and carry state through the boundary under the mixer’s rule. |
| Motion blur (shutter angle) | Compare a moving edge with a held edge at the same central time. Declare shutter bounds. | R0.4, R0.5 | P09 | External | The renderer needs the shutter interval, sample weights and edge policy. A center picture loses motion across exposure. |
| Parametric EQ (equalization) | Seek into a ringing band and compare with continuous evaluation. | R0.5, R0.8 | P11 | External | Reconstruct the processor’s earlier band state before seeking. Compare with uninterrupted output on the same sample grid. |
| Phosphor persistence (CRT afterglow) | Cut to black. A display trace can outlive every contributing source placement. | R0.3, R0.5, R0.8 | P09 | Open | The display owner needs a history across source changes and an explicit reset point. A source-local lookback stops at the cut. |
| Spring animation | Switch the target between frames of a move. Check continuity of velocity as well as position on a cold request. | R0.4, R0.5, R0.8 | P02, P15 | Compose | Carry position and velocity in an analytic producer for a known move. For an existing rig use its own solver and reset rules. |

## Measurement

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Integrated loudness (LUFS) | Change the programme range and compare the integrated reading with a single short window. | R0.5, R0.7 | P11 | External | Supply the complete intended mix and programme interval to a loudness analyser. Preserve its weighting and gate. |
| Motion inspection | Hold the current pose fixed and alter the pre-trim impulse. Read the placed angle directly. | R0.3, R0.5, R0.7, R0.8 | P06, P08, P15 | Direct | Map the placement once and read the solver’s local turn with its effective inputs. The authored angle and a hidden layer’s pixels cannot supply it. |
| Text measurement | Append spaces to a start-anchored line. The advance changes even if the ink stays still. | R0.7 | P14 | Direct | Shape against the selected entry and report local advance. The native reader also has cluster starts. Preserve trailing space. |
| Text selectors | Replace letters with a single shaped cluster. Check which boundaries can be split and whether intervening spaces retain their advance. | R0.1, R0.4, R0.7 | P01, P14 | Compose | Use measured safe boundaries to group the copy. Reshape after a rename and refuse an unsafe split. |
| True peak (dBTP) | Test a reconstructed peak between stored samples. A largest-sample meter answers another question. | R0.5, R0.7 | P11 | External | Supply programme samples to a true-peak analyser with an explicit reconstruction rule. Device peaks already discarded the waveform. |

## Requests and completion

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Cover frame | Ask for a late cover before playback. Count actual callback invocations separately. | R0.4, R0.8 | P05 | Direct | Request the late local frame directly. The producer decides whether it must evaluate a lead-in. |
| Range render | Cancel one request from a range. Account for each admitted result and its revision. | R0.4, R0.7, R0.8 | P09 | Compose | Submit the required samples against one capture and account for each admitted request. A synchronous PNG tuple has no cancellation ledger. |

## Keyed inputs and deliveries

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Bake a drawing sequence | Stage the cover first. Preserve frame identity when arranging the completed set. | R0.4, R0.8, R0.9 | P04, P05 | Compose | Request the ordered local indices and retain the returned stills by frame and revision. Select the cover from those exact results. |
| Batch delivery | Correct one recipient by ID without replacing the rest of the batch. | R0.1, R0.8, R0.9 | — | External | The producer stages and verifies each recipient’s identified output before replacing only that member. A count cannot prove delivery. |
| Plate replacement | Withdraw an input picture. Verify both cuts of the previously accepted take. | R0.3, R0.8, R0.9 | P06, P07 | Compose | Stage complete named takes separately, recheck both trims, then select. A destructive overwrite may strand a cold seek. |
| Project delivery | Move a master and its alternate cuts. Remove a font used only by an alternate and check every intended entry. | R0.1, R0.7, R0.9 | P04, P07 | Compose | Enumerate declared entries and supplied files, hash contents and reopen each at the recipient. Keep creative approval separate. |
| Sequence preflight | Omit a numbered picture that no active trim displays. Validate the whole promised input. | R0.4, R0.9 | — | Compose | Compare expected keys and multiplicities with the whole supply, then verify content digests. A successful cut can omit unused inputs. |
| Stems | Remove one bus. Check common origin, duration and which processing each remaining stem includes. | R0.3, R0.6, R0.9 | P11 | Open | The mixer must expose each bus before summation with routing, processing and common origin defined. The final sum loses muted inputs. |
| Still export | Preserve transparency on a detached image without requiring a film. | R0.4, R0.8, R0.9 | P04, P09 | Direct | Render one frozen standalone drawing on transparency and retain its PNG. A movie timeline adds no information. |
| View quilt | Duplicate a view while dropping another at one moment. A correct tile count can still be wrong. | R0.4, R0.8, R0.9 | — | Compose | Join by moment and view ID against an ordered roster. Reject missing or duplicate cells before packing each moment. |

## Authority and acceptance

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Cancel a replacement | Cancel work after it has started. Preserve the accepted result and handle a late reply. | R0.8, R0.9 | — | External | The operator stops work and discards late completion. Keep the previously selected result available independently of the job. |
| Ripple trim | Shorten a shot. Move only selected downstream tracks and keep the original on conflict. | R0.1, R0.3, R0.9 | P06, P12 | Compose | Rebuild only the chosen followers on a disposable draft. A live ripple owns its own selection, conflict and history semantics. |
| Shared definition edit | Interleave an unrelated edit. Reject a stale patch while preserving the other author’s bytes. | R0.1, R0.9 | P07, P12 | Direct | Target the shared definition on the checked revision. Refuse a stale write and refresh the affected uses. |
| Take approval | Finish an older take after a newer approval. Completion alone cannot change selection. | R0.8, R0.9 | — | External | The operator checks the expected predecessor and retains the selected take. Durable multi-writer acceptance still needs a host contract. |

## Recipes and judgment

| Inventory heading | Change that distinguishes two plausible results | Ring 0 | Ring 1 | Route | Derivation or missing condition |
| --- | --- | --- | --- | --- | --- |
| Lower third | Change speaker copy or safe area. Text, placement and motion compose the result. Styling stays local. | R0.1, R0.4, R0.6 | P01, P02, P14 | Compose | Measure the copy, place and time the label. The production sets safe areas and style. |
| Match cut | Reframe both shots. Geometry can measure similarity and the editor decides whether the cut reads. | R0.3, R0.7 | P06, P09 | External | Compare the two chosen boundary frames. The director judges the visual match even when measured edges agree. |
| Room tone | Try a different recording across the edit. Placement and mixing can preserve timing. A listener decides continuity. | R0.3, R0.6, R0.7 | P06, P11 | External | Place and mix the recorded ambience on the film clock. A listener judges the join. |
