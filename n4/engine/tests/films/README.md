# Films the editor tests open

The [properties](../editor_properties.rs) and [keyframe](../editor_keys.rs) tests copy these compositions to a temporary project and edit through the Rust session. The properties check also installs the font used by its title. Hand-authored reference projects supply the expected state after reopening.

| Film | What the test edits |
| --- | --- |
| [properties](properties), [properties-edited](properties-edited) | Three values on the title. |
| [keys](keys), [keys-edited](keys-edited) | The plate's position keys and the nested mark's held turn and duration. The card begins at film frame 12 and the mark at card frame 4, so its first local frame is film frame 16. |

The [format crate](../../../format/README.md) owns tests of the serialized bytes.
