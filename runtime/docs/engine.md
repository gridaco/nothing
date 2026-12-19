# Nothing engine and runtime principles

Nothing should let a creator manipulate an expensive scene and trust the result
when they stop. Design the cost of an operation alongside its meaning. These
principles apply to the editor, evaluators, renderers, media workers and
hosts, including features that have no pixels of their own.

The [specifications](../spec/README.md) define observable behavior.
[Component ownership](../wg/topology.md) identifies where to implement it.
[Performance engineering](performance.md) defines how to qualify a change.
Keep device thresholds, algorithms and measured results with their owners.

## One meaning across consumers

The document describes the work. Evaluation resolves an accepted set of
inputs at a specific time into the work a consumer needs. Execution chooses
how to do it. Presentation decides which eligible result to show. Keep
these responsibilities recognizable even when one implementation combines
several stages.

- The format owns clocks and authored values. A direct source sample and
  the same source under a timed placement can mean different pictures.
- The editor owns the transaction, target identity and history. A host
  conveys input and presents results. A new host should be able to exercise
  the same edit through the native session.
- The engine owns source selection, sampling and composition. An adapter
  supplies capabilities such as decoding or path tracing. A faster backend
  inherits the same meaning for the operation it accepts.

A viewer and an exporter may request different sizes, delivery guarantees
or fidelity. Keep one interpretation of the scene across those requests.
An explicit difference between Draft and Final belongs in the consumer
contract. A hardware choice alone grants no change in accuracy.

## Keep states distinguishable

| State | Identity and lifetime |
| --- | --- |
| Accepted | The session revision and its resolved inputs. Ordinary playback, inspection and export keep seeing the accepted document during an edit. |
| Tentative | A gesture or editing session against that revision, with ordered changes. A preview may disappear without changing the document. |
| Evaluated | Results for particular inputs, time, pose and sampling. Reuse only while the dependencies of that result remain valid. |
| Presented | The picture, controls or feedback actually shown. Each result must still belong to the current consumer when it arrives. |

A revision number alone cannot distinguish sessions. A matching frame
number alone cannot distinguish a resize, reload or second gesture. Use
the identities required at the relevant boundary. Carry the diagnostics
and actual fidelity that go with a reused result.

## Do work at the frequency of its inputs

Ask what changed since the previous operation. Recompute the consequences
of that change. For example, moving a camera can change visibility and
sampling density while leaving imported geometry intact. Editing one
layer can affect a later backdrop filter. A marker edit can leave all
movie pixels intact.

Name the lifetime of expensive work, from device and asset preparation
through revision, gesture, frame, event, draw and sample. A pointer move
should not reopen a project to rediscover an unchanged fact. Reuse the
representation whose dependencies remain stable. Bound scratch storage
even when retaining nothing.

Give each resource an owner, a limit and a release condition. Include
pending work, completed results waiting for collection and resources
still in use on a device. Define what happens on pressure, cancellation,
failed preparation and device loss. A queue that grows with interaction
duration eventually becomes visible latency.

## Give feedback and completion their own deadlines

A control can follow a tentative pose while a slower picture is pending.
Keep the HUD, inspector and picture tied to the same edit. Respect ordered
inputs when the path matters. Rotation can require intermediate samples
even when the renderer may skip intermediate pictures.

The consumer owns the allowed trade-offs. A latest-only stream can still
owe exact pixels for every picture it delivers. A cheaper preview needs
explicit rules for when it may appear, what can vary, and how the consumer
returns to the requested result. Protect concurrent consumers, including
export and the audio clock.

Check entry, movement, reversal, interruption, commit, failure and
restoration as applicable. A changed drag should commit its terminal
sample once. A cancelled drag should leave no draft in accepted history
or picture storage.

## Review a capability as it grows

For a new capability or a significant change, answer these questions in
the owning design, tests or review. Keep the answers proportional to the
change.

1. Who owns the state, and what is the authoritative result?
2. Which operation repeats most often? Which inputs change at that rate?
3. What work can be skipped, shared, deferred or superseded? What must
   stay ordered?
4. Which feedback has a deadline? What must be exact at each transition?
5. What bounds memory, queued work and recovery time?
6. Which small test proves the behavior, and which [workload](performance/workloads.md)
   exposes the cost?

Prefer a mechanism that survives a different document syntax, host or
backend. A backend-specific kernel can meet that test when the operation
has clear inputs, an eligibility rule and a correct fallback. Revisit the
mechanism when those assumptions change.

Keep local guidance such as [HUD interaction](../engine/hud/README.md)
and [spatial rendering](../engine/spatial/README.md) with the component.
Use [working-group decisions](../wg/README.md) for changes to ownership
or public behavior. Update these principles only when a shared rule
changes.
