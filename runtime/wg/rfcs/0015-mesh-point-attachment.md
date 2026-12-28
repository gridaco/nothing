# RFC 0015 — Mesh-point attachment and rebinding in the Nothing authoring SDK

**Deferred · 15 December 2026.** [Original discussion #200](https://github.com/gridaco/nothing/issues/200) · [SDK follow-up #201](https://github.com/gridaco/nothing/issues/201) · [Authoring backlog](../todos/editor.md#mesh-point-attachment)

## Decision

The [authoring experiment](../../../sdk/python/experiments/attachment/README.md)
is complete. Keep the prototype internal. Use a shared group or warp when
the drawings always move together. When an artist can reshape either
painting independently, offer an explicit rebind in a future SDK. Ordinary
Level 1 readers already play the result. No format or runtime change is needed.

In the folding map trial, shared motion left the ticket's eyelet 55.57
local units from the harbor. Following the harbor alone left 14.42 units.
Accounting for both image points closed the gap. After two edits the
triangle and map matched independent reference renders in each reader.
An independent receiving agent also changed both paintings and the timing.
Rebinding preserved those edits, the comment and the formatting.

## When to resume

[libnothing 0.0.1a1](https://pypi.org/project/libnothing/0.0.1a1/) packages
the existing Python module. [Issue #199](https://github.com/gridaco/nothing/issues/199)
tracks release automation. As with [grid editing](../../../ncf/rfcs/parameter-grids/README.md#when-to-resume),
resume when an author using a clean installation and a compatible CLI can
use the documented SDK to inspect a scene, preview a coordinated edit,
validate it in its project and save it atomically with stale-write protection.

Start [#201](https://github.com/gridaco/nothing/issues/201) by replaying
the [source-only handoff](../../../sdk/python/experiments/attachment/handoff.py)
through that interface. Keep the [refusal cases](../../../sdk/python/experiments/attachment/test_attachment.py)
and the [independent contact checks](../../../sdk/python/experiments/attachment/contact.py).
Review the metadata and API names before making compatibility promises.

## The second edit

An artist hangs a token from a painted zipper. A second artist opens the scene and changes the shape of the collar in one pose. The zipper moves with the fabric. The token and its shadow stay behind. Both drawings still validate.

The proposed SDK operation remembers which two painted points should meet. On request it calculates new translations for a group containing the token and shadow. The saved scene plays with ordinary Level 1 readers. A reader that ignores the author metadata shows the last saved correction. The relationship updates when a capable authoring tool recalculates it.

## First trial

The prototype supports translation between two painted meshes in a shared coordinate space with a fixed rest fit and additive point targets. The author chooses both points in the original images. The prototype records both mesh identities, both texture points, the generated group and enough information to detect a conflicting edit to its output in [namespaced author metadata](../../../ncf/spec/README.md).

1. Find the triangle containing each point in the original texture. Calculate the three weights of the point within that triangle. See [mesh evaluation](../../../ncf/spec/painted-meshes.md#evaluating-the-mesh).
2. Evaluate the fitted points and each control's displacement at both points. For every control, subtract the follower's own displacement from the host's. Apply the correction once in their common space. A common parent translation already affects both points.
3. Write the correction as [ordinary morph targets](../../../ncf/spec/shape-keys.md#evaluating) on an SDK-owned group that preserves [paint order](../../../ncf/spec/draw-order.md#scopes-and-members). Keep intentional offsets and independent animation on their existing owners. Replacing the correction must never accumulate the previous result.
4. Inspect the proposed patch separately from saving it. Check the source revision and validate the full candidate before an atomic write. A second application to unchanged inputs writes nothing.

Keep the geometry calculation independent of file I/O. The SDK owns source edits and diagnostics. Selection and preview belong to the caller.

## A test with one triangle

Place a copy of [half.png](../../../ncf/conformance/painted-meshes/half.png) beside a test scene. Start with an undeformed host and a follower whose point (1, 1) already sits at (3, 6) after placement. Bind, save and reopen. Change the host's lean target from `0,0 12,0 0,12` to `0,0 12,0 -3,8`. The point has weights ¼, ¼ and ½. Before rebinding, the error at full lean is 2.5 units. After rebinding, the scene should behave like this independently authored reference.

```xml
<scene width="24" height="24" frame-rate="24">
  <group translate-x="6" translate-y="5">
    <morph id="lean" min="0" max="1">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="10" value="1"/>
      </animate>
    </morph>
    <mesh id="fabric" href="half.png" points="0,0 12,0 0,12" triangles="0 1 2">
      <morph-target morph="lean" points="0,0 12,0 -3,8"/>
    </mesh>
    <group id="pin">
      <morph-target morph="lean" translate-x="-1.5" translate-y="-2"/>
      <mesh id="charm" href="half.png" x="2" y="5" points="0,0 3,0 0,3" triangles="0 1 2"/>
    </group>
  </group>
</scene>
```

| Frame | Lean | Point in the common group's coordinates | Added translation |
| --- | --- | --- | --- |
| 0 | 0 | (3, 6) | (0, 0) |
| 5 | 0.5 | (2.25, 5) | (−0.75, −1) |
| 10 | 1 | (1.5, 4) | (−1.5, −2) |

## Checks to repeat on the supported SDK

- Hand off only the scene and media. In a fresh process, make a second host edit and an independent follower edit. Rebind, reopen, then rebind again. Verify contact, source preservation and a byte-identical no-op. Include a moving follower pin so a host-only calculation fails.
- Compare each reader with its own reference. Test a second case such as a label attached to a folding map. Include intermediate weights, combined controls and backward seeks.
- Refuse missing or ambiguous registrations, out-of-mesh points, degenerate triangles, unsupported spaces, stale source revisions and conflicting edits to generated values. Leave the file untouched and identify the affected owner. Test when a topology change requires explicit reselection.
- Compare an explicit rebind with ordinary shared controls. Record what each author must supply and whether the extra operation pays for itself.

## Scope and alternatives

A shared group or warp is enough when the artist always moves both drawings together. Existing [shape attachments](../../../ncf/spec/attached-drawables.md) and [follow constraints](../../../ncf/spec/performances.md) address other kinds of hosts. The proposed trial handles a subsequent edit to a point inside a painted triangle.

Independent nonlinear warps, skinning, live orientation and arbitrary topology changes are outside the first trial. Reconsider a runtime primitive only with a specific case that existing controls and a source-preserving authoring operation cannot represent reliably. The [parameter grid study](../../../ncf/rfcs/parameter-grids/README.md) provides a related handoff test.
