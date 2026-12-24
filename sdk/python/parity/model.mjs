// Reuse the format's reference resolver. This adapter runs only in a checkout.
import { readFileSync } from 'node:fs';
import { compareVocabulary, resolveModel, vocabulary } from '../../../ncf/tools/reference/generate.mjs';

const source = readFileSync(new URL('../../../ncf/spec/scene.webidl', import.meta.url), 'utf8');
const { elements } = resolveModel(source);
compareVocabulary(elements, vocabulary);
const includeTrials = process.argv.includes('--include-trials');
// Provisional syntax counts, because the SDK writes it. Trials don't.
const skip = item => !includeTrials && item.status === 'Trial';

// Resolve inheritance and overrides first. Keep shared slots together (e.g. follow OR aim).
const owners = {};
for (const owner of elements.values()) {
  if (skip(owner)) continue;
  const fields = {};
  for (const field of [...owner.attributes.values(), ...owner.targets.values()]) {
    if (skip(field)) continue;
    const { attribute, type, required, unit, grammar, defaultValue, values, keys } = field;
    fields[attribute] = {
      type, required, unit, grammar, defaultValue, values, keys,
      targetOnly: owner.targets.has(attribute),
    };
  }
  const slots = [];
  for (const slot of owner.slots) {
    if (skip(slot)) continue;
    const children = slot.xmlChildren.filter(name =>
      !skip(elements.get(name)) && (includeTrials || !elements.get(name).trialParents.includes(owner.xml)));
    if (children.length) {
      slots.push({ children, occurs: slot.occurs });
    }
  }
  owners[owner.xml] = { fields, slots };
}
console.log(JSON.stringify(owners));
