# How we collect and judge consumer jobs

[Review set 01](README.md) · [Job briefs](jobs.md) · [Source notes](sources.md)

**Keep the job stable while the design changes.** A person should be
able to say why a result is wrong before learning how it was made.
For every legitimate job we want to know whether it is possible, who
does the work and what it costs them. Those are separate questions.

## Start at the handoff

Ask the author to show the last attempt. Find out what they received,
what they delivered, who opened it next and which change hurt. Record
what already worked well. For one-off jobs, stop at delivery. A demand
for further editability would change the problem.

Keep four records separate.

| Record | What belongs there |
| --- | --- |
| Source | Origin and revision, observed behavior or stated need, current workaround, uncertainty, and any limits on reuse |
| Job | Recipient and inputs, outcome, constraints, acceptable losses, a check that can fail, and any consequential revision or failure |
| Attempt | Later, a candidate solution against a named job revision, its dependencies, hidden work and review result |
| Decision | Later, the alternatives considered, evidence for the selected responsibility, remaining costs and reason to revisit |

Write jobs in the consumer's language. Keep a named tool or format when
it is part of the delivery. Keep proposed classes, callbacks and package
boundaries in the attempt. A good test is to replace the proposed SDK
with a different tool and ask whether the brief still makes sense.

## Curate a comparison

1. **Collect.** Use requests, existing films, production scripts, failed
   handoffs, outside workflows and invented challenges. Link the specific
   source. Distinguish what someone asked for, what we observed, and what
   we invented to test the limits. Use cleared reproductions or descriptions
   when source material cannot travel.
2. **Separate the goal from the workaround.** A clumsy script can reveal
   an important need. A polished demo can skip the consequential edit.
   Preserve failed attempts and the legitimate goal behind a harmful
   shortcut. State what must remain intact when a request is refused.
3. **Group by outcome.** Attach multiple sources to a single job when
   inputs and success conditions agree. Keep a scale change or malformed
   input as a variation. Split the job when one changed requirement would
   turn an acceptable result into a failure. Track independent consumers
   separately from variations of one request.
4. **Review as the recipient.** Ask what an apparently successful picture
   could conceal. Identify a concrete edit, value, delivery or refusal that
   would expose the loss. Check expected values independently when possible.
   Distinguish an internal critique from an interview with a consumer.
5. **Select and freeze.** Retain ordinary tasks, difficult transfers,
   negative cases and a complete production. Document omitted leads and
   what new evidence would warrant a job. Stop adding examples that expose
   the same choice. Record the selected IDs and revisions before sketching.

Use stable IDs. Add evidence to the source record without rewriting an old
claim. A change to required outcomes, inputs or acceptable loss earns a new
job revision. Preserve the old wording with its comparison. When merging
jobs, leave the previous ID pointing to the successor. The curator of the
current comparison maintains the index. There is no automatic promotion
from a design job to a public example.

## Compare fairly

Give competing approaches the same material and conditions. Where possible,
include the existing tool or ordinary Python as a baseline. Keep the first
attempt intact before revealing reserved jobs. Have a reviewer try those
jobs with the same proposed facilities and record gaps **before** adapting
the design. Once opened, they become regular evidence for future rounds.

For each attempt record **met**, **partial**, **blocked** or **unknown**
against each required outcome, alongside the kind of evidence. A sketch can
explain a path. A measured claim needs a run. A correct refusal protects
the old result and helps the author resume. It cannot earn credit for a
successful delivery.

| Question | What to inspect |
| --- | --- |
| Can the person finish? | Follow every step through the documented capabilities available to that person. Inspect any helper that hides the difficult operation. |
| What does the first result cost? | Installation, project setup, required concepts, author code, helper code, manual interventions and external work |
| What does the next change cost? | What must be repeated, who can make the edit, what survives, how a failure is found and how to recover |
| Where does complexity belong? | Separate the work inherent in the subject from work imposed by the integration. Record effort shifted to a colleague or a different tool. |
| How strong is the evidence? | Distinguish a proposed path, a reproduced result on pinned inputs and an independent consumer completing the job. |

Do not average away a failed delivery. Record a missing capability as a
gap even when the job is rare. Keep inconvenience visible even when the
job succeeds. Compare ways to remove friction only after verifying that
they preserve the required outcome.

## Decide responsibility later

For each proposed convenience, remove it and trace what the consumer
would have to do. Can a recipe, an independent library or an outside
producer finish through public operations? Which guarantee depends on
information only the editor or evaluator controls? Where do unrelated
consumers repeat the same difficult work?

Use those answers to argue for the smallest sufficient public commitment.
Record the strongest alternative and a case that could change the decision.
During dogfooding, record private access, manual repairs and unsuccessful
routes alongside successful ones. Link executable evidence to the
[owning layer](../topology.md). Preserve the original job even when the
public tutorial eventually shows only the cleanest path.
